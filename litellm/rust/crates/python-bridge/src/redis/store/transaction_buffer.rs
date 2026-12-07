//! The shared transaction-list producer on a Python RedisCache's client.

use super::{kind_error, redis_async};
use crate::redis::client::PyRedisClient;
use litellm_redis_store::transaction_buffer::{GatewayCount, RequestErrorCount, TransactionBuffer};
use litellm_redis_store::transaction_buffer::{LegacyQueue, LegacySpendBatch};
use pyo3::{exceptions::PyValueError, prelude::*};

#[pyclass(frozen, name = "LegacySpendBatch")]
pub(crate) struct PyLegacySpendBatch(std::sync::Arc<LegacySpendBatch>);

#[pymethods]
impl PyLegacySpendBatch {
    #[new]
    fn new(entries: Vec<(String, String)>) -> PyResult<Self> {
        let entries: Vec<(LegacyQueue, String)> = entries
            .into_iter()
            .map(|(key, payload)| {
                let queue = key
                    .parse()
                    .map_err(|_| PyValueError::new_err("unknown legacy spend queue"))?;
                Ok((queue, payload))
            })
            .collect::<PyResult<_>>()?;
        Ok(Self(std::sync::Arc::new(LegacySpendBatch::fresh(entries))))
    }
}

#[pyclass(frozen, name = "TransactionBuffer")]
pub(crate) struct PyTransactionBuffer(TransactionBuffer);

#[pymethods]
impl PyTransactionBuffer {
    #[new]
    fn new(client: PyRef<'_, PyRedisClient>) -> Self {
        Self(TransactionBuffer::new(client.client.clone()))
    }

    fn publish_legacy<'py>(
        &self,
        py: Python<'py>,
        batch: PyRef<'_, PyLegacySpendBatch>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let store = self.0.clone();
        let batch = batch.0.clone();
        redis_async(py, "async_rpush_pipeline", kind_error, async move {
            store.publish_legacy(&batch).await
        })
    }

    fn gateway_counts<'py>(
        &self,
        py: Python<'py>,
        rows: Vec<GatewayCount>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let store = self.0.clone();
        redis_async(py, "async_rpush", kind_error, async move {
            store.gateway_counts(&rows).await
        })
    }
    fn request_errors<'py>(
        &self,
        py: Python<'py>,
        rows: Vec<RequestErrorCount>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let store = self.0.clone();
        redis_async(py, "async_rpush", kind_error, async move {
            store.request_errors(&rows).await
        })
    }
    fn park<'py>(
        &self,
        py: Python<'py>,
        rows: Vec<String>,
        cap: usize,
    ) -> PyResult<Bound<'py, PyAny>> {
        let store = self.0.clone();
        redis_async(py, "async_rpush_and_trim", kind_error, async move {
            store.park(&rows, cap).await
        })
    }
}
