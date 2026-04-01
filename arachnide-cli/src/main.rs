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
        let mut sorted = event.links.clone();
        sorted.sort();

        let mut categories: Vec<&String> = Vec::new();
        let mut pages:      Vec<&String> = Vec::new();
        let mut other:      Vec<&String> = Vec::new();

        for link in &sorted {
            match classify(link) {
                "category" => categories.push(link),
                "page"     => pages.push(link),
                _          => other.push(link),
            }
        }

        let content_type = event.content_type
            .as_deref()
            .unwrap_or("unknown");

        // Header line — mirrors nmap's single-line host summary
        println!(
            "[+] URL: {}  Status: {}  Depth: {}  Content-Type: {}",
            event.url, event.status, event.depth, content_type
        );

        // Summary block
        println!();
        println!("    Summary:");
        println!("        Total Links : {}", event.links.len());
        println!("        Categories  : {}", categories.len());
        println!("        Pages       : {}", pages.len());
        println!("        Other       : {}", other.len());

        // Categories block — capped at 5
        if !categories.is_empty() {
            println!();
            println!("    Categories:");
            for link in categories.iter().take(5) {
                println!("        - {}", link);
            }
        }

        // Pages block — capped at 5
        if !pages.is_empty() {
            println!();
            println!("    Pages:");
            for link in pages.iter().take(5) {
                println!("        - {}", link);
            }
        }

        // Blank line between events for visual separation
        println!();
    }
}