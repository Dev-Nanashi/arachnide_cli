// arachnide-cli: Thin binary entry point.
// Parses CLI flags, builds Config, launches the crawler, and prints events
// as newline-delimited JSON to stdout. Contains zero crawl logic.

use std::sync::Arc;
use clap::Parser;
use arachnide_core::config::Config;
use arachnide_core::event;
use arachnide_core::crawler;

/// CLI argument definition — exactly the flags specified in requirements.
#[derive(Parser, Debug)]
#[command(name = "arachnide", version = "1.0", about = "Fast async web crawler")]
struct Args {
    /// Target URL to start crawling from
    #[arg(long)]
    url: String,

    /// Maximum BFS crawl depth (0 = seed URL only)
    #[arg(long, default_value_t = 2)]
    depth: usize,

    /// Maximum concurrent HTTP requests
    #[arg(long, default_value_t = 10)]
    concurrency: usize,

    /// Directory to save HTML responses (optional)
    #[arg(long)]
    output: Option<String>,

    /// Disable TLS certificate verification (for self-signed certs / HTB)
    #[arg(long, default_value_t = false)]
    insecure: bool,
}

#[tokio::main]
async fn main() {
    let args = Args::parse();

    // Build the shared config from parsed CLI flags
    let config = Arc::new(Config {
        start_url: args.url,
        depth: args.depth,
        concurrency: args.concurrency,
        output_dir: args.output,
        insecure: args.insecure,
    });

    // Create the event channel — crawler writes, we read
    let (tx, mut rx) = event::create_channel();

    // Launch the crawler as a background task
    let config_clone = Arc::clone(&config);
    tokio::spawn(async move {
        crawler::run(config_clone, tx).await;
    });

    // Consume events and print each as a single JSON line (streaming NDJSON)
    while let Some(event) = rx.recv().await {
        match serde_json::to_string(&event) {
            Ok(line) => println!("{}", line),
            Err(e) => eprintln!("[cli] Serialization error: {}", e),
        }
    }
}