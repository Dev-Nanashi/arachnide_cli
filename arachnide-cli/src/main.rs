use std::collections::HashMap;
use std::sync::Arc;
use clap::Parser;
use url::Url;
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
    /// Follow links to external domains (disables same-host scoping).
    /// WARNING: can expand exponentially at higher depths.
    #[arg(long, default_value_t = false)]
    no_scope: bool,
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
        no_scope: args.no_scope,
    });

    // Derive seed host once for external-link detection in the output layer.
    // Even when --no-scope is off, we still want to label which links are external.
    let seed_host: Option<String> = Url::parse(&args.url)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.to_string()));

    // ── Banner ────────────────────────────────────────────────────────────
    println!();
    println!("  ╔══════════════════════════════════════╗");
    println!("  ║         ARACHNIDE  v1.0              ║");
    println!("  ╚══════════════════════════════════════╝");
    println!();
    println!("  Target    : {}", args.url);
    println!("  Max Depth : {}", args.depth);
    println!("  Workers   : {}", args.concurrency);
    println!("  Scope     : {}",
        if args.no_scope { "off (following all domains — watch your depth!)" }
        else             { "same-host only" }
    );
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
            let at_limit = max_depth == 0;
            for ev in &at_depth {
                print_entry(ev, seed_host.as_deref(), at_limit);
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
                    let at_limit = ev.depth >= max_depth;
                    print_entry_tree(ev, i == last, seed_host.as_deref(), at_limit);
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

/// Splits links into (same_host, external) by hostname — always, regardless of
/// --no-scope.  Scoping controls what the *crawler* follows; the *display*
/// always shows every ref so the user can see external hints (GitHub, etc.).
fn split_links<'a>(
    links: &'a [String],
    seed_host: Option<&str>,
) -> (Vec<&'a String>, Vec<&'a String>) {
    let Some(host) = seed_host else {
        return (links.iter().collect(), vec![]);
    };
    let mut same: Vec<&String> = Vec::new();
    let mut ext: Vec<&String>  = Vec::new();
    for link in links {
        let link_host = Url::parse(link)
            .ok()
            .and_then(|u| u.host_str().map(|h| h.to_string()));
        if link_host.as_deref() == Some(host) {
            same.push(link);
        } else {
            ext.push(link);
        }
    }
    (same, ext)
}

/// Print the seed URL (depth 0).
/// `at_limit` is true when --depth 0, meaning none of the found links will
/// become tree children — so we list them directly here.
fn print_entry(ev: &CrawlEvent, seed_host: Option<&str>, at_limit: bool) {
    let ct = ev.content_type.as_deref().unwrap_or("-");
    println!("  │  [{}] {}", status_str(ev.status), ev.url);

    let (same, ext) = split_links(&ev.links, seed_host);
    println!(
        "  │       type: {}  ·  {} link{} found ({} same-host, {} external)",
        ct,
        ev.links.len(),
        if ev.links.len() == 1 { "" } else { "s" },
        same.len(),
        ext.len(),
    );

    // Same-host links won't appear as tree children when at the depth limit —
    // show them here so they're never invisible.
    if at_limit && !same.is_empty() {
        println!("  │       ↳ discovered (depth limit — not crawled):");
        for link in &same {
            println!("  │           {}", link);
        }
    }

    // External refs are always shown — a GitHub URL or pastebin on a CTF
    // target could be the most important thing on the page.
    if !ext.is_empty() {
        println!("  │       ↳ external refs (not crawled):");
        for link in &ext {
            println!("  │           {}", link);
        }
    }
}

/// Print a child URL with tree branch connectors.
/// `at_limit` is true when this node is at max depth — its links won't become
/// tree children, so we list them here.
fn print_entry_tree(ev: &CrawlEvent, is_last: bool, seed_host: Option<&str>, at_limit: bool) {
    let connector    = if is_last { "  │  └──" } else { "  │  ├──" };
    let continuation = if is_last { "  │     " } else { "  │  │  " };
    let ct = ev.content_type.as_deref().unwrap_or("-");

    println!(
        "{} [{}] {}  ({})",
        connector, status_str(ev.status), ev.url, ct
    );

    if ev.links.is_empty() {
        return;
    }

    let (same, ext) = split_links(&ev.links, seed_host);

    if at_limit && !same.is_empty() {
        println!("{}  ↳ discovered (depth limit — not crawled):", continuation);
        for link in &same {
            println!("{}      {}", continuation, link);
        }
    }

    if !ext.is_empty() {
        println!("{}  ↳ external refs:", continuation);
        for link in &ext {
            println!("{}      {}", continuation, link);
        }
    }
}

/// Annotate the HTTP status number.
fn status_str(status: u16) -> String {
    match status {
        0           => "ERR".to_string(),
        200..=299   => format!("{}", status),
        300..=399   => format!("{}→", status),
        400..=499   => format!("{}!", status),
        500..=599   => format!("{}!!", status),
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