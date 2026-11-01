//! StorageJanitor core engine — pure logic, no Tauri dependency.
//!
//! Everything safety-critical (classification, the deletion guards, the audit
//! log) lives here so it can be unit-tested headless with `cargo test`.

pub mod access;
pub mod apps;
pub mod audit;
pub mod clean;
pub mod fastwalk;
pub mod findings;
pub mod fixes;
pub mod growth;
pub mod inventory;
pub mod license;
pub mod lowdisk;
pub mod memwatch;
pub mod running;
pub mod tier;
pub mod tree;
pub mod volume;
