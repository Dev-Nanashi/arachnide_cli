// parser: Pure HTML link extraction — no side effects.
// Uses the `scraper` crate to parse DOM and select link-bearing elements.
// Normalizes relative URLs against the page's base URL.

use scraper::{Html, Selector};
use url::Url;

/// Extracts all navigable links from an HTML document.
/// Handles <a href>, <link href>, <script src>, <img src> attributes.
/// Relative URLs are resolved against `base_url`.
/// Returns only valid, absolute URLs.
pub fn extract_links(html: &str, base_url: &str) -> Vec<String> {
    let base = match Url::parse(base_url) {
        Ok(u) => u,
        Err(_) => return vec![],
    };

    let document = Html::parse_document(html);
    let mut links = Vec::new();

    // Each tuple: (CSS selector, attribute holding the URL)
    let targets = [
        ("a[href]", "href"),
        ("link[href]", "href"),
        ("script[src]", "src"),
        ("img[src]", "src"),
    ];

    for (selector_str, attr) in &targets {
        // Selector::parse returns Err only on malformed strings — these are static
        let selector = match Selector::parse(selector_str) {
            Ok(s) => s,
            Err(_) => continue,
        };

        for element in document.select(&selector) {
            if let Some(raw) = element.value().attr(attr) {
                // Resolve relative URLs (e.g. "/admin") against the base
                if let Ok(resolved) = base.join(raw) {
                    // Only keep http/https — discard mailto:, javascript:, etc.
                    if resolved.scheme() == "http" || resolved.scheme() == "https" {
                        links.push(resolved.to_string());
                    }
                }
            }
        }
    }

    links
}