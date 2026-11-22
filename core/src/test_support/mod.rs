//! In-memory fake and the shared contract suite. Behind the `test-support`
//! feature so the app crate can run the suite against its sqlx adapter.

pub mod contract;
pub mod export_contract;
mod memory;

pub use memory::MemoryPersistence;
