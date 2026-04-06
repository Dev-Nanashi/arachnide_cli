# Arachnide

A lightweight, async CLI web crawler written in Rust. Designed for BFS-based
link discovery on simple/static websites and CTF machines.

---

## Features

- BFS traversal with configurable depth limit
- Same-host scoping — only follows links on the seed domain (prevents crawling the entire internet)
- Post-redirect URL tracking — redirect chains never cause the same page to be re-crawled
- Async HTTP via Tokio + Reqwest with timeout and single retry
- HTML link extraction (`<a>`, `<link>`)
- Relative URL normalization against base
- Static asset filtering (`.jpg`, `.png`, `.css`, `.js`, etc.)
- Per-page link deduplication
- Depth-grouped tree output showing parent→child URL relationships
- Optional HTML response saving to disk
- TLS certificate verification toggle (for self-signed certs)
- Bounded concurrency via Tokio semaphore

---

## Installation

**Requirements:** Rust toolchain (`rustup` recommended), Cargo
```bash
git clone https://github.com/Dev-Nanashi/arachnide_cli.git
cd arachnide_cli
cargo build --release
```

Binary will be available at:
```
./target/release/arachnide-cli
```

---

## Usage
```bash
arachnide-cli [OPTIONS]
```

### Flags

| Flag              | Default | Description                                                        |
|-------------------|---------|---------------------------------------------------------------------------------------------------------------------------------|
| `--url`           | —       | Target URL to begin crawling from (required)                       |
| `--depth`         | `2`     | Maximum BFS traversal depth (0 = seed URL only, see below)         |
| `--concurrency`   | `10`    | Max concurrent in-flight HTTP requests                             |
| `--output`        | —       | Directory to save raw HTML responses (optional)                    |
| `--insecure`      | `false` | Disable TLS certificate verification                               |
| `--no-scope`      | `false` | Follow links to **all** domains, not just the seed host. Use with care — depth ≥2 can expand to millions of URLs. |

### How Depth Works

Depth controls how many "hops" from the seed URL are crawled:

```
--depth 0  →  seed URL only                          (1 request)
--depth 1  →  seed + every link on the seed page     (~10–100 requests)
--depth 2  →  depth 1 + every link on those pages    (~100–10,000 requests)
--depth 3  →  depth 2 + every link on those pages    (can be 100,000+)
```

For CTF machines `--depth 2` is almost always sufficient to surface hidden
paths and admin panels. Combine with same-host scoping (the default) so your
depth budget stays focused on the target, not external CDNs or social links.

### Examples

Basic crawl:
```bash
arachnide-cli --url http://target.htb --depth 3
```

HTB machine with self-signed cert, save output:
```bash
arachnide-cli \
  --url https://10.10.10.10 \
  --depth 2 \
  --concurrency 5 \
  --insecure \
  --output ./crawl_output
```

---

## Example Output
```
  ╔══════════════════════════════════════╗
  ║         ARACHNIDE  v1.0              ║
  ╚══════════════════════════════════════╝

  Target    : http://books.toscrape.com
  Max Depth : 2
  Workers   : 10

  Crawling............

  ┌─[ DEPTH 0 ]────────────────────────────────────────────────
  │  [200] http://books.toscrape.com/
  │       type: text/html  ·  50 links found
  │
  ├─[ DEPTH 1 ]── from: http://books.toscrape.com/
  │  ├── [200] http://books.toscrape.com/catalogue/page-2.html  (text/html)
  │  ├── [200] http://books.toscrape.com/category/books_1/  (text/html)
  │  └── [200] http://books.toscrape.com/catalogue/mystery_3/  (text/html)
  │
  ├─[ DEPTH 2 ]── from: http://books.toscrape.com/catalogue/page-2.html
  │  ├── [200] http://books.toscrape.com/catalogue/a-light-in-the-attic/  (text/html)
  │  └── [200] http://books.toscrape.com/catalogue/tipping-the-velvet/  (text/html)
  │
  ├─[ DEPTH 2 ]── from: http://books.toscrape.com/category/books_1/
  │  ├── [200] http://books.toscrape.com/catalogue/sharp-objects/  (text/html)
  │  └── [404!] http://books.toscrape.com/catalogue/missing/  (-)
  │
  └────────────────────────────────────────────────────────────
    142 URLs crawled  ·  depth 0: 1  ·  depth 1: 12  ·  depth 2: 129
```

**Status suffixes:** plain number = 2xx success · `→` = redirect · `!` = 4xx client error · `!!` = 5xx server error · `ERR` = network failure

---

## Architecture Overview

Arachnide is split into two crates:

- **`arachnide-core`** — library crate containing all crawl logic
- **`arachnide-cli`** — thin binary that wires config, drives the crawler,
  and formats output

### Core Modules

| Module        | Responsibility                                                                          |
|---------------|-----------------------------------------------------------------------------------------|
| `config`      | Central `Config` struct; single source of truth for runtime settings                    |
| `fetcher`     | Async HTTP client (reqwest); exposes post-redirect final URL, handles timeout/retry/TLS |
| `parser`      | HTML link extraction via `scraper`; deduplication and static asset filtering            |
| `scheduler`   | Tokio `Semaphore` wrapper; enforces `--concurrency` limit on HTTP requests only         |
| `crawler`     | BFS engine; level-by-level frontier, `HashSet` visited tracking, same-host scoping      |
| `event`       | `CrawlEvent` struct (includes `parent_url`) + mpsc channel for streaming results        |
| `storage`     | Optional async file writer; mirrors URL path under output directory                     |

### Data Flow
```
CLI args
  └─► Config (Arc)
        └─► crawler::run()
              ├─► scheduler (semaphore)
              ├─► fetcher::fetch() ──► HTTP response
              ├─► parser::extract_links() ──► Vec<String>
              ├─► storage::save() (optional)
              └─► EventSender ──► CLI output loop ──► stdout
```

---

## Limitations

- **No JavaScript execution.** Pages that require JS to render links will
  yield incomplete results.
- **No headless browser.** SPAs and dynamically loaded content are not
  supported.
- **Basic URL normalization.** Fragment stripping and query parameter
  deduplication are not performed; `/?sort=asc` and `/?sort=desc` are
  treated as distinct URLs.
- **Single-host scoped by default.** Only links matching the seed URL's
  hostname are followed. Use `--no-scope` to override, but be aware that
  depth ≥2 without scoping can expand to an unmanageable number of URLs.
- **Not suited for large-scale crawling.** The in-memory visited set and
  single-process model will not scale to millions of URLs.
- **One retry only.** Transient failures beyond a single retry are silently
  dropped.

---

## Future Improvements

- JavaScript rendering via headless browser integration (e.g. `chromiumoxide`)
- Configurable URL scope / domain whitelist enforcement
- Improved deduplication (query parameter normalization, canonical URL handling)
- Richer filtering rules (regex patterns, MIME type allowlist)
- Structured JSON output mode alongside human-readable mode
- Distributed crawling with shared frontier (Redis or similar)
- robots.txt / crawl-delay respect
- Rate limiting per host

---

## Disclaimer

This tool is intended for use on systems you own or have explicit permission
to test. Use on unauthorized targets may violate applicable laws. The authors
assume no liability for misuse.