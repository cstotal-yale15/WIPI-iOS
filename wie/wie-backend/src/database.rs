use alloc::{boxed::Box, vec::Vec};

pub type RecordId = u32;

#[async_trait::async_trait]
pub trait Database: Send {
    async fn next_id(&self) -> RecordId;
    async fn add(&mut self, data: &[u8]) -> RecordId;
    async fn get(&self, id: RecordId) -> Option<Vec<u8>>;
    async fn set(&mut self, id: RecordId, data: &[u8]) -> bool;
    async fn delete(&mut self, id: RecordId) -> bool;

    async fn get_record_ids(&self) -> Vec<RecordId>;
}

#[async_trait::async_trait]
pub trait DatabaseRepository {
    /// Create an empty store if it does not already exist.
    async fn create(&self, name: &str, app_id: &str);
    /// Access records without creating the store.
    async fn open(&self, name: &str, app_id: &str) -> Box<dyn Database>;
    async fn exists(&self, name: &str, app_id: &str) -> bool;
    async fn delete(&self, name: &str, app_id: &str) -> bool;
    /// Returns the bytes occupied by all databases owned by `app_id`; 0 where the platform does not track it.
    fn usage(&self, _app_id: &str) -> u64 {
        0
    }
}
