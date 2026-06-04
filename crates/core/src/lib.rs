//! StorageJanitor core engine — pure logic, no Tauri dependency.
//!
//! Everything safety-critical (classification, the deletion guards, the audit
//! log) lives here so it can be unit-tested headless with `cargo test`.

pub mod aggregator;
pub mod audit;
pub mod classifier;
pub mod clean;
pub mod fastwalk;
pub mod rules;
pub mod scanner;
pub mod tier;
