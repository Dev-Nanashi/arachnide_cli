use std::collections::HashMap;
use std::sync::Arc;
use clap::Parser;
use arachnide_core::config::Config;
use arachnide_core::event::{self, CrawlEvent};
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

    if args.concurrency == 0 {
        eprintln!("[!] --concurrency must be at least 1");
        std::process::exit(1);
    }

    let config = Arc::new(Config {
        start_url: args.url.clone(),
        depth: args.depth,
        concurrency: args.concurrency,
        output_dir: args.output,
        insecure: args.insecure,
    });

    // ── Banner ────────────────────────────────────────────────────────────
    println!();
    println!("  ╔══════════════════════════════════════╗");
    println!("  ║         ARACHNIDE  v1.0              ║");
    println!("  ╚══════════════════════════════════════╝");
    println!();
    println!("  Target    : {}", args.url);
    println!("  Max Depth : {}", args.depth);
    println!("  Workers   : {}", args.concurrency);
    println!();

    // ── Crawl ─────────────────────────────────────────────────────────────
    let (tx, mut rx) = event::create_channel();

    let config_clone = Arc::clone(&config);
    let crawler_handle = tokio::spawn(async move {
        crawler::run(config_clone, tx).await;
    });

    // Collect all events first so we can group and draw the tree once crawling
    // is complete. Dots on stderr give live feedback while we wait.
    let mut all_events: Vec<CrawlEvent> = Vec::new();
    eprint!("  Crawling");
    while let Some(ev) = rx.recv().await {
        eprint!(".");
        all_events.push(ev);
    }
    eprintln!();  // newline after dots

    // Check for crawler panics (previously these were silently swallowed).
    if let Err(e) = crawler_handle.await {
        eprintln!("  [!] Crawler panicked: {:?}", e);
        std::process::exit(1);
    }

    if all_events.is_empty() {
        println!("  No URLs were crawled. Check the seed URL and connectivity.");
        return;
    }

    // ── Tree output ───────────────────────────────────────────────────────
    println!();

    let max_depth = all_events.iter().map(|e| e.depth).max().unwrap_or(0);

    for d in 0..=max_depth {
        let at_depth: Vec<&CrawlEvent> = all_events.iter().filter(|e| e.depth == d).collect();
        if at_depth.is_empty() {
            continue;
        }

        if d == 0 {
            // Depth 0 is the seed — always exactly one URL, no parent.
            println!("  ┌─[ DEPTH 0 ]────────────────────────────────────────────────");
            for ev in &at_depth {
                print_entry(ev, false);
            }
        } else {
            // For depth > 0, group by parent URL so it's clear which page
            // each batch of links was discovered on.

            // Collect unique parents in the order they first appear (BFS order).
            let mut seen_parents: Vec<&str> = Vec::new();
            let mut by_parent: HashMap<&str, Vec<&CrawlEvent>> = HashMap::new();
            for ev in &at_depth {
                let parent = ev.parent_url.as_deref().unwrap_or("(unknown)");
                if !by_parent.contains_key(parent) {
                    seen_parents.push(parent);
                }
                by_parent.entry(parent).or_default().push(ev);
            }

            for parent in &seen_parents {
                let children = &by_parent[parent];
                println!(
                    "  ├─[ DEPTH {} ]── from: {}",
                    d,
                    trunc(parent, 58 - d.to_string().len())
                );
                let last = children.len().saturating_sub(1);
                for (i, ev) in children.iter().enumerate() {
                    print_entry_tree(ev, i == last);
                }
                println!("  │");
            }
        }

        println!("  │");
    }

    // ── Summary ───────────────────────────────────────────────────────────
    println!("  └────────────────────────────────────────────────────────────");
    print!("    {} URL{} crawled", all_events.len(), if all_events.len() == 1 { "" } else { "s" });
    for d in 0..=max_depth {
        let count = all_events.iter().filter(|e| e.depth == d).count();
        print!("  ·  depth {}: {}", d, count);
    }
    println!();
    println!();
}

// ── Helpers ───────────────────────────────────────────────────────────────

/// Print the seed URL (depth 0) — no tree connectors.
fn print_entry(ev: &CrawlEvent, _last: bool) {
    let ct = ev.content_type.as_deref().unwrap_or("-");
    println!(
        "  │  [{}] {}",
        status_str(ev.status), ev.url
    );
    println!(
        "  │       type: {}  ·  {} link{} found",
        ct,
        ev.links.len(),
        if ev.links.len() == 1 { "" } else { "s" }
    );
}

/// Print a child URL with tree branch connectors.
fn print_entry_tree(ev: &CrawlEvent, is_last: bool) {
    let connector = if is_last { "  │  └──" } else { "  │  ├──" };
    let ct = ev.content_type.as_deref().unwrap_or("-");
    println!(
        "{} [{}] {}  ({})",
        connector,
        status_str(ev.status),
        ev.url,
        ct
    );
}

/// Colour-code the HTTP status number.
fn status_str(status: u16) -> String {
    match status {
        0           => "ERR".to_string(),
        200..=299   => format!("{}", status),   // success — plain
        300..=399   => format!("{}→", status),  // redirect
        400..=499   => format!("{}!", status),  // client error
        500..=599   => format!("{}!!", status), // server error
        _           => format!("{}", status),
    }
}

/// Truncate a string to at most `max` characters, adding "…" if cut.
fn trunc(s: &str, max: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max {
        s.to_string()
    } else {
        let cut: String = chars[..max.saturating_sub(1)].iter().collect();
        format!("{}…", cut)
    }
}