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

/// Classifies a single link into "category", "page", or "other".
fn classify(link: &str) -> &'static str {
    if link.contains("/category/") {
        "category"
    } else if link.contains("/catalogue/") {
        "page"
    } else {
        "other"
    }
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
        // Sort a local copy lexicographically before bucketing
        let mut sorted = event.links.clone();
        sorted.sort();

        let mut categories: Vec<&String> = Vec::new();
        let mut pages: Vec<&String> = Vec::new();
        let mut other: Vec<&String> = Vec::new();

        for link in &sorted {
            match classify(link) {
                "category" => categories.push(link),
                "page"     => pages.push(link),
                _          => other.push(link),
            }
        }

        let total_links     = event.links.len();
        let category_count  = categories.len();
        let page_count      = pages.len();
        let other_count     = other.len();

        // Take first 5 from each bucket as the recon sample
        let sample_categories: Vec<&&String> = categories.iter().take(5).collect();
        let sample_pages:      Vec<&&String> = pages.iter().take(5).collect();

        let output = serde_json::json!({
            "url":          event.url,
            "status":       event.status,
            "depth":        event.depth,
            "content_type": event.content_type,
            "summary": {
                "total_links": total_links,
                "categories":  category_count,
                "pages":       page_count,
                "other":       other_count,
            },
            "sample_categories": sample_categories,
            "sample_pages":      sample_pages,
        });

        match serde_json::to_string(&output) {
            Ok(line) => println!("{}", line),
            Err(e)   => eprintln!("[cli] Serialization error: {}", e),
        }
    }
}