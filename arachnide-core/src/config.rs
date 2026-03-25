// config: Central configuration struct passed through the entire pipeline.
// All tunable parameters live here — no hidden globals elsewhere.

/// Holds all runtime settings derived from CLI flags.
/// Passed by Arc to shared async tasks.
#[derive(Debug, Clone)]
pub struct Config {
    /// Seed URL to begin crawling from
    pub start_url: String,

    /// Maximum BFS depth to crawl (0 = seed only)
    pub depth: usize,

    /// Max concurrent in-flight HTTP requests
    pub concurrency: usize,

    /// Optional directory to save HTML responses
    pub output_dir: Option<String>,

    /// When true, TLS certificate errors are ignored (for HTB / self-signed certs)
    pub insecure: bool,
}