use std::sync::Arc;
use clap::Parser;
use arachnide_core::config::Config;
use arachnide_core::event;
use arachnide_core::crawler;

#[derive(Parser, Debug)]
#[command(name = "arachnide", version = "1.0", about = "Fast async web crawler")]
struct Args {
    #[arg(long)]
    url: String,
    #[arg(long, default_value_t = 2)]
    depth: usize,
    #[arg(long, default_value_t = 10)]
    concurrency: usize,
    #[arg(long)]
    output: Option<String>,
    #[arg(long, default_value_t = false)]
    insecure: bool,
}

#[tokio::main]
async fn main() {
    let args = Args::parse();

    let config = Arc::new(Config {
        start_url: args.url,
        depth: args.depth,
        concurrency: args.concurrency,
        output_dir: args.output,
        insecure: args.insecure,
    });

    let (tx, mut rx) = event::create_channel();

    let config_clone = Arc::clone(&config);
    tokio::spawn(async move {
        crawler::run(config_clone, tx).await;
    });

    while let Some(event) = rx.recv().await {
        // Summarise links: total count + first 10 only to reduce output noise
        let link_count = event.links.len();
        let sample_links: Vec<&String> = event.links.iter().take(10).collect();

        let summary = serde_json::json!({
            "url":          event.url,
            "status":       event.status,
            "depth":        event.depth,
            "content_type": event.content_type,
            "link_count":   link_count,
            "sample_links": sample_links,
        });

        match serde_json::to_string(&summary) {
            Ok(line) => println!("{}", line),
            Err(e)   => eprintln!("[cli] Serialization error: {}", e),
        }
    }
}