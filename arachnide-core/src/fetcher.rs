// fetcher: Responsible for all HTTP I/O.
// Wraps reqwest with timeout handling, one retry, and TLS toggle.
// Returns raw response bytes + metadata; does not interpret HTML.

use reqwest::{Client, ClientBuilder, Response};
use std::time::Duration;

/// Reusable async HTTP client configured at startup.
/// Clone is cheap (Arc-backed internally by reqwest).
#[derive(Clone)]
pub struct Fetcher {
    client: Client,
}

/// Result of a single HTTP fetch attempt.
pub struct FetchResult {
    /// The original URL that was requested
    pub url: String,
    /// The final URL after all redirects (may differ from `url`)
    pub final_url: String,
    pub status: u16,
    pub content_type: Option<String>,
    pub body: String,
}

impl Fetcher {
    /// Builds the HTTP client.
    /// `insecure = true` disables TLS verification — needed for HTB machines.
    pub fn new(insecure: bool) -> Self {
        let client = ClientBuilder::new()
            .timeout(Duration::from_secs(10))
            .danger_accept_invalid_certs(insecure)
            .user_agent("Arachnide/1.0")
            .build()
            .expect("Failed to build HTTP client");

        Fetcher { client }
    }

    /// Fetches a URL, retrying once on transient failure.
    /// Returns None if both attempts fail (network error, timeout, etc.).
    pub async fn fetch(&self, url: &str) -> Option<FetchResult> {
        // First attempt
        if let Some(result) = self.attempt(url).await {
            return Some(result);
        }
        // Single retry
        self.attempt(url).await
    }

    /// Performs one HTTP GET and maps the response to FetchResult.
    async fn attempt(&self, url: &str) -> Option<FetchResult> {
        let response: Response = self.client.get(url).send().await.ok()?;
        let status = response.status().as_u16();

        // Capture the final URL *before* consuming the response body.
        // reqwest follows redirects internally; response.url() is the last hop.
        let final_url = response.url().to_string();

        let content_type = response
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string());

        // Only decode body as text; binary responses yield empty string
        let body = response.text().await.unwrap_or_default();

        Some(FetchResult {
            url: url.to_string(),
            final_url,
            status,
            content_type,
            body,
        })
    }
}