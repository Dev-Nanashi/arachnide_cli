// storage: Optionally saves raw HTML responses to disk.
// File layout mirrors URL path structure for easy navigation.
// Called only when --output is provided.

use std::path::{Path, PathBuf};
use tokio::fs;
use url::Url;

/// Derives a filesystem path for a URL under the output directory.
/// Example: http://target.htb/admin/login -> <output>/target.htb/admin/login.html
fn url_to_path(output_dir: &str, url: &str) -> PathBuf {
    let base = Path::new(output_dir);

    let parsed = match Url::parse(url) {
        Ok(u) => u,
        Err(_) => return base.join("unknown.html"),
    };

    let host = parsed.host_str().unwrap_or("unknown");
    let path_part = parsed.path().trim_start_matches('/');
    let file_name = if path_part.is_empty() {
        "index.html".to_string()
    } else {
        // Replace path separators so each segment becomes a subdirectory
        format!("{}.html", path_part.replace('/', "_"))
    };

    base.join(host).join(file_name)
}

/// Writes the HTML body to disk under the output directory.
/// Creates parent directories automatically.
/// Silently skips on I/O errors to avoid crashing the crawler.
pub async fn save(output_dir: &str, url: &str, body: &str) {
    let path = url_to_path(output_dir, url);

    if let Some(parent) = path.parent() {
        if let Err(e) = fs::create_dir_all(parent).await {
            eprintln!("[storage] Failed to create dir {:?}: {}", parent, e);
            return;
        }
    }

    if let Err(e) = fs::write(&path, body).await {
        eprintln!("[storage] Failed to write {:?}: {}", path, e);
    }
}