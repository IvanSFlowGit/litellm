//! Producers for the transaction lists drained by the Python companion.

mod keys;
mod types;

use crate::Error;
pub use keys::LegacyQueue;
use litellm_redis_client::{RedisClient, commands};
pub use types::{GatewayCount, RequestErrorCount};

pub const MAX_PARKED_ROWS: usize = 100_000;

const PUSH: &str = r#"
if #KEYS == 2 and redis.call('EXISTS', KEYS[2]) == 1 then return redis.call('LLEN', KEYS[1]) end
local size = redis.call('LLEN', KEYS[1])
for i = 2, #ARGV, 1024 do
    size = redis.call('RPUSH', KEYS[1], unpack(ARGV, i, math.min(i + 1023, #ARGV)))
end
if ARGV[1] ~= '' then redis.call('LTRIM', KEYS[1], -tonumber(ARGV[1]), -1) end
if #KEYS == 2 then redis.call('SET', KEYS[2], '1', 'EX', 86400) end
return size
"#;

/// What one delivery appends to each legacy queue. Retrying this batch reuses its receipts, so a
/// queue that already took its values takes none again.
pub struct LegacySpendBatch {
    delivery: String,
    entries: Vec<(LegacyQueue, Vec<String>)>,
}

impl LegacySpendBatch {
    /// A batch under a receipt of its own. Each queue takes its `values` in the order given, and
    /// the queues are written in the order they first appear.
    pub fn fresh(values: impl IntoIterator<Item = (LegacyQueue, String)>) -> Self {
        let mut entries: Vec<(LegacyQueue, Vec<String>)> = Vec::new();
        for (queue, value) in values {
            match entries.iter_mut().find(|(held, _)| *held == queue) {
                Some((_, held)) => held.push(value),
                None => entries.push((queue, vec![value])),
            }
        }
        Self {
            delivery: uuid::Uuid::new_v4().to_string(),
            entries,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// A producer uses the same client, namespace, and circuit breaker as coordination.
#[derive(Clone)]
pub struct TransactionBuffer(RedisClient);

impl TransactionBuffer {
    pub fn new(client: RedisClient) -> Self {
        Self(client)
    }

    pub async fn park(&self, rows: &[String], cap: usize) -> Result<usize, Error> {
        self.push(LegacyQueue::SpendLogs.into(), rows, Some(cap))
            .await
    }

    pub async fn gateway_counts(&self, rows: &[GatewayCount]) -> Result<(), Error> {
        self.snapshot("litellm_gateway_requests_buffer_v2", rows)
            .await
    }

    pub async fn request_errors(&self, rows: &[RequestErrorCount]) -> Result<(), Error> {
        self.snapshot("litellm_request_errors_buffer", rows).await
    }

    async fn snapshot<T: serde::Serialize>(
        &self,
        key: &'static str,
        rows: &[T],
    ) -> Result<(), Error> {
        if !rows.is_empty() {
            let entry = serde_json::to_string(rows)
                .map_err(|_| commands::unexpected_reply("invalid transaction snapshot"))?;
            self.push(key, &[entry], None).await?;
        }
        Ok(())
    }

    /// The length of each queue after it took its values, in the batch's queue order.
    pub async fn publish_legacy(&self, batch: &LegacySpendBatch) -> Result<Vec<usize>, Error> {
        let pipeline = litellm_redis_client::RedisBatch::pipelined(self.0.clone());
        let mut replies = Vec::with_capacity(batch.entries.len());
        for (queue, values) in &batch.entries {
            let key = <&str>::from(*queue);
            let marker = self.0.sibling_key(key, &batch.delivery).ok_or_else(|| {
                commands::unexpected_reply("cannot address transaction receipt in the queue slot")
            })?;
            let cap = if matches!(queue, LegacyQueue::SpendLogs) {
                MAX_PARKED_ROWS.to_string()
            } else {
                String::new()
            };
            let args: Vec<_> = std::iter::once(cap.as_str())
                .chain(values.iter().map(String::as_str))
                .collect();
            replies.push(pipeline.add(commands::eval_source(PUSH, &[key, &marker], args)));
        }
        pipeline.flush().await;
        Ok(
            futures_util::future::try_join_all(replies.into_iter().map(|reply| reply.resolve()))
                .await?,
        )
    }

    async fn push(
        &self,
        key: &'static str,
        rows: &[String],
        cap: Option<usize>,
    ) -> Result<usize, Error> {
        if rows.is_empty() {
            return Ok(0);
        }

        let limit = cap.map(|value| value.to_string()).unwrap_or_default();
        let args: Vec<_> = std::iter::once(limit.as_str())
            .chain(rows.iter().map(String::as_str))
            .collect();
        Ok(self
            .0
            .send(commands::eval_source(PUSH, &[key], args))
            .await?)
    }
}
