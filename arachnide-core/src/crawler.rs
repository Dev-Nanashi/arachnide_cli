// crawler: BFS traversal engine — the core of Arachnide.
// Processes URLs level-by-level (one full BFS depth at a time).
// Each level's tasks are all awaited before the next level is enqueued,
// which guarantees discovered links are never lost to a race condition.
//
// Domain scoping: only URLs on the same host as the seed are followed.
// This keeps depth meaningful — without it, google.com → youtube.com
// would expand to the entire internet at depth 2.

use std::collections::HashSet;
use std::sync::Arc;

use url::Url;

use crate::config::Config;
use crate::event::{CrawlEvent, EventSender};
use crate::fetcher::Fetcher;
use crate::parser::extract_links;
use crate::scheduler::Scheduler;
use crate::storage;

/// Entry point for a full crawl session.
/// Drives BFS from `config.start_url` up to `config.depth` levels deep.
/// Only follows links whose host matches the seed URL host.
/// Emits one `CrawlEvent` per fetched URL over `tx`.
pub async fn run(config: Arc<Config>, tx: EventSender) {
    let fetcher = Fetcher::new(config.insecure);
    let scheduler = Scheduler::new(config.concurrency);

    // Derive the seed host for domain scoping.
    let seed_host: Option<String> = Url::parse(&config.start_url)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.to_string()));

    // Track globally visited URLs to avoid re-crawling.
    // INVARIANT: only the main task mutates `visited`; no spawned task touches it.
    // Both the requested URL and the post-redirect final URL are inserted so
    // redirect chains never cause the same page to be crawled twice.
    let mut visited: HashSet<String> = HashSet::new();

    // Frontier: (url, depth, parent_url)
    // parent_url is None for the seed, Some(final_url) for every discovered link.
    let mut frontier: Vec<(String, usize, Option<String>)> =
        vec![(config.start_url.clone(), 0, None)];
    visited.insert(config.start_url.clone());

    while !frontier.is_empty() {
        let mut next_frontier: Vec<(String, usize, Option<String>)> = Vec::new();
        let mut handles = Vec::with_capacity(frontier.len());

        for (url, depth, parent_url) in frontier.drain(..) {
            let config_clone   = Arc::clone(&config);
            let fetcher_clone  = fetcher.clone();
            let sched_clone    = scheduler.clone();
            let tx_clone       = tx.clone();
            let url_clone      = url.clone();

            let handle = tokio::spawn(async move {
                // Scope the permit to only the HTTP request so the concurrency
                // slot is freed as soon as the response arrives, before CPU/disk work.
                let result = {
                    let _permit = sched_clone.acquire().await;
                    fetcher_clone.fetch(&url_clone).await
                };

                let (status, content_type, body, links, final_url) = match result {
                    Some(r) => {
                        // Use the post-redirect URL as the base for link resolution.
                        let links = extract_links(&r.body, &r.final_url);
                        (r.status, r.content_type, r.body, links, r.final_url)
                    }
                    None => (0u16, None, String::new(), vec![], url_clone.clone()),
                };

                // Optionally persist the HTML body to disk
                if let Some(ref out_dir) = config_clone.output_dir {
                    if !body.is_empty() {
                        storage::save(out_dir, &final_url, &body).await;
                    }
                }

                let event = CrawlEvent {
                    url: url_clone,
                    status,
                    depth,
                    parent_url,          // who linked to this page
                    content_type,
                    links: links.clone(),
                };

                let _ = tx_clone.send(event);

                // Return discovered links, depth, and final URL.
                // The final URL becomes the parent for depth+1 children.
                (links, depth, final_url)
            });

            handles.push(handle);
        }

        // Await every task in this level before moving to the next.
        for handle in handles {
            if let Ok((links, link_depth, final_url)) = handle.await {
                // Mark post-redirect URL visited to break redirect loops.
                visited.insert(final_url.clone());

                if link_depth < config.depth {
                    for link in links {
                        // Domain scope: skip links outside the seed host unless
                        // --no-scope was passed, in which case follow everything.
                        if !config.no_scope {
                            let same_host = seed_host.as_deref().map_or(true, |seed| {
                                Url::parse(&link)
                                    .ok()
                                    .and_then(|u| u.host_str().map(|h| h.to_string()))
                                    .as_deref()
                                    == Some(seed)
                            });
                            if !same_host {
                                continue;
                            }
                        }

                        if visited.insert(link.clone()) {
                            // Parent of the next level is the final URL of this page.
                            next_frontier.push((link, link_depth + 1, Some(final_url.clone())));
                        }
                    }
                }
            }
        }

        frontier = next_frontier;
    }
}