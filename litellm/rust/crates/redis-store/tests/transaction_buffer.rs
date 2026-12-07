//! Redis compatibility and retry behavior of the legacy spend writer.

mod support;

use std::time::Duration;

use litellm_redis_client::commands;
use litellm_redis_store::transaction_buffer::{LegacyQueue, LegacySpendBatch, TransactionBuffer};
use litellm_redis_testing::{RedisDeployment, Topology};
use rstest::rstest;

#[rstest]
#[tokio::test]
async fn retrying_a_partial_legacy_batch_only_publishes_the_missing_family(
    #[values(Topology::Standalone, Topology::Cluster)] topology: Topology,
) {
    let deployment = RedisDeployment::start(topology).await.unwrap();
    let client = support::connect(&deployment);
    let writer = TransactionBuffer::new(client.clone());
    let balances = r#"{"key_list_transactions":{"test-key":1.25}}"#;
    let daily = r#"{"test-day":{"user_id":"test-user","api_requests":1}}"#;
    let logs = [r#"{"request_id":"first"}"#, r#"{"request_id":"second"}"#];
    let entries = [
        (LegacyQueue::Balances, balances.to_owned()),
        (LegacyQueue::SpendLogs, logs[0].to_owned()),
        (LegacyQueue::DailyUser, daily.to_owned()),
        (LegacyQueue::SpendLogs, logs[1].to_owned()),
    ];
    let first = LegacySpendBatch::fresh(entries.clone());
    let second = LegacySpendBatch::fresh(entries);
    let daily_key = "litellm_daily_spend_update_buffer";
    client
        .send(commands::set(
            daily_key,
            "wrong type",
            Duration::from_secs(90),
        ))
        .await
        .unwrap();
    assert!(writer.publish_legacy(&first).await.is_err());
    client.send(commands::del(&[daily_key])).await.unwrap();
    writer.publish_legacy(&first).await.unwrap();
    writer.publish_legacy(&second).await.unwrap();

    async fn rows(client: &litellm_redis_client::RedisClient, key: &str) -> Vec<String> {
        client
            .send(commands::eval_source(
                "return redis.call('LRANGE',KEYS[1],0,-1)",
                &[key],
                &[] as &[String],
            ))
            .await
            .unwrap()
    }
    assert_eq!(
        rows(&client, "litellm_spend_update_buffer").await,
        [balances, balances]
    );
    assert_eq!(rows(&client, daily_key).await, [daily, daily]);
    assert_eq!(
        rows(&client, "litellm_spend_logs_buffer").await,
        [logs[0], logs[1], logs[0], logs[1]]
    );
}
