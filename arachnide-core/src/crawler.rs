// crawler: BFS traversal engine — the core of Arachnide.
// Uses a VecDeque as the BFS frontier and DashMap for visited deduplication.
// Spawns one Tokio task per URL, bounded by the Scheduler semaphore.

use std::collections::VecDeque;
use std::sync::Arc;
use dashmap::DashSet;

use crate::config::Config;
use crate::event::{CrawlEvent, EventSender};
use crate::fetcher::Fetcher;
use crate::parser::extract_links;
use crate::scheduler::Scheduler;
use crate::storage;

/// Entry point for a full crawl session.
/// Drives BFS from `config.start_url` up to `config.depth` levels deep.
/// Emits one `CrawlEvent` per fetched URL over `tx`.
pub async fn run(config: Arc<Config>, tx: EventSender) {
    let fetcher = Fetcher::new(config.insecure);
    let scheduler = Scheduler::new(config.concurrency);
    let visited: Arc<DashSet<String>> = Arc::new(DashSet::new());

    // BFS frontier: each entry is (url, current_depth)
    let mut queue: VecDeque<(String, usize)> = VecDeque::new();
    queue.push_back((config.start_url.clone(), 0));
    visited.insert(config.start_url.clone());

    // Track spawned tasks so we can await them all before returning
    let mut handles = Vec::new();

    while let Some((url, depth)) = queue.pop_front() {
        // Do not exceed configured depth limit
        if depth > config.depth {
            continue;
        }

        let config_clone = Arc::clone(&config);
        let fetcher_clone = fetcher.clone();
        let scheduler_clone = scheduler.clone();
        let tx_clone = tx.clone();
        let url_clone = url.clone();

        let handle = tokio::spawn(async move {
            // Acquire a concurrency slot before issuing the HTTP request
            let _permit = scheduler_clone.acquire().await;

            let result = fetcher_clone.fetch(&url_clone).await;

            let (status, content_type, body, links) = match result {
                Some(r) => {
                    let links = extract_links(&r.body, &url_clone);
                    (r.status, r.content_type, r.body, links)
                }
                None => (0u16, None, String::new(), vec![]),
            };

            // Optionally persist the HTML body to disk
            if let Some(ref out_dir) = config_clone.output_dir {
                if !body.is_empty() {
                    storage::save(out_dir, &url_clone, &body).await;
                }
            }

            let event = CrawlEvent {
                url: url_clone,
                status,
                depth,
                content_type,
                links: links.clone(),
            };

            // Send event to output consumer; ignore error if receiver dropped
            let _ = tx_clone.send(event);

            // Return discovered links so the BFS loop can enqueue them
            (links, depth)
        });

        handles.push(handle);

        // Eagerly drain completed handles to collect new links for BFS.
        // We poll handles in FIFO order; completed ones yield their links.
        let mut remaining = Vec::new();
        for h in handles.drain(..) {
            if h.is_finished() {
                if let Ok((links, link_depth)) = h.await {
                    if link_depth < config.depth {
                        for link in links {
                            // Insert returns false if already present — skip duplicates
                            if visited.insert(link.clone()) {
                                queue.push_back((link, link_depth + 1));
                            }
                        }
                    }
                }
            } else {
                remaining.push(h);
            }
        }
        handles = remaining;
    }

    // Await any in-flight tasks that finished after the queue drained
    for h in handles {
        if let Ok((links, link_depth)) = h.await {
            if link_depth < config.depth {
                for link in links {
                    // These links are past the queue loop but still valid discoveries
                    let _ = visited.insert(link);
                }
            }
        }
    }
}