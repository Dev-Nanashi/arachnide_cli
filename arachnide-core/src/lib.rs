// arachnide-core: Public API surface for the crawler library.
// Re-exports all modules so the CLI only needs to import from this crate root.

pub mod config;
pub mod crawler;
pub mod event;
pub mod fetcher;
pub mod parser;
pub mod scheduler;
pub mod storage;