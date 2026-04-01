use scraper::{Html, Selector};
use url::Url;
use std::collections::HashSet;

/// Noise extensions filtered out to reduce irrelevant links in crawl output.
const FILTERED_EXTENSIONS: &[&str] = &[".jpg", ".jpeg", ".png", ".gif", ".css", ".js", ".ico", ".svg", ".woff", ".woff2"];

/// Returns true if the URL ends with a filtered extension (case-insensitive).
fn is_noise(url: &str) -> bool {
    let lower = url.to_lowercase();
    // Strip query string before checking extension
    let path = lower.split('?').next().unwrap_or(&lower);
    FILTERED_EXTENSIONS.iter().any(|ext| path.ends_with(ext))
}

/// Extracts unique, navigable links from an HTML document.
/// Filters static assets and deduplicates via HashSet before returning.
pub fn extract_links(html: &str, base_url: &str) -> Vec<String> {
    let base = match Url::parse(base_url) {
        Ok(u) => u,
        Err(_) => return vec![],
    };

    let document = Html::parse_document(html);
    let mut seen: HashSet<String> = HashSet::new();

    let targets = [
        ("a[href]", "href"),
        ("link[href]", "href"),
        ("script[src]", "src"),
        ("img[src]", "src"),
    ];

    for (selector_str, attr) in &targets {
        let selector = match Selector::parse(selector_str) {
            Ok(s) => s,
            Err(_) => continue,
        };

        for element in document.select(&selector) {
            if let Some(raw) = element.value().attr(attr) {
                if let Ok(resolved) = base.join(raw) {
                    if resolved.scheme() == "http" || resolved.scheme() == "https" {
                        let url_str = resolved.to_string();
                        // Skip static noise and insert only unseen URLs
                        if !is_noise(&url_str) {
                            seen.insert(url_str);
                        }
                    }
                }
            }
        }
    }

    seen.into_iter().collect()
}