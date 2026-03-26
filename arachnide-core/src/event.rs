// event: Defines the CrawlEvent enum and the async channel types used to
// stream results from worker tasks back to the main output loop.
// Using an enum keeps the event bus typed and exhaustive.

use serde::Serialize;

/// A single crawl result emitted after a URL is fetched and parsed.
/// Serialized as one JSON line in the output stream.
#[derive(Debug, Serialize)]
pub struct CrawlEvent {
    /// The URL that was fetched
    pub url: String,

    /// HTTP status code returned by the server
    pub status: u16,

    /// BFS depth at which this URL was discovered
    pub depth: usize,

    /// Content-Type header value, if present
    pub content_type: Option<String>,

    /// All links extracted from this page
    pub links: Vec<String>,
}

/// Channel sender type — cloned per worker task
pub type EventSender = tokio::sync::mpsc::UnboundedSender<CrawlEvent>;

/// Channel receiver type — held by the output consumer
pub type EventReceiver = tokio::sync::mpsc::UnboundedReceiver<CrawlEvent>;

/// Creates the unbounded mpsc channel for event streaming.
pub fn create_channel() -> (EventSender, EventReceiver) {
    tokio::sync::mpsc::unbounded_channel()
}