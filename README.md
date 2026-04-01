# Arachnide

A lightweight, async CLI web crawler written in Rust. Designed for BFS-based
link discovery on simple/static websites and CTF machines (e.g. HackTheBox).

---

## Features

- BFS traversal with configurable depth limit
- Async HTTP via Tokio + Reqwest with timeout and single retry
- HTML link extraction (`<a>`, `<link>`, `<script>`, `<img>`)
- Relative URL normalization against base
- Static asset filtering (`.jpg`, `.png`, `.css`, `.js`, etc.)
- Per-page link deduplication
- Basic link categorization (`/category/`, `/catalogue/`)
- Human-readable, nmap-style CLI output
- Optional HTML response saving to disk
- TLS certificate verification toggle (for self-signed certs)
- Bounded concurrency via Tokio semaphore

---

## Installation

**Requirements:** Rust toolchain (`rustup` recommended), Cargo
```bash
git clone https://github.com/youruser/arachnide.git
cd arachnide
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

| Flag              | Default | Description                                          |
|-------------------|---------|------------------------------------------------------|
| `--url`           | —       | Target URL to begin crawling from (required)         |
| `--depth`         | `2`     | Maximum BFS traversal depth (0 = seed URL only)      |
| `--concurrency`   | `10`    | Max concurrent in-flight HTTP requests               |
| `--output`        | —       | Directory to save raw HTML responses (optional)      |
| `--insecure`      | `false` | Disable TLS certificate verification                 |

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
[+] URL: http://books.toscrape.com  Status: 200  Depth: 0  Content-Type: text/html

    Summary:
        Total Links : 73
        Categories  : 51
        Pages       : 21
        Other       : 1

    Categories:
        - http://books.toscrape.com/category/books/add-a-comment_18/
        - http://books.toscrape.com/category/books/art_25/
        - http://books.toscrape.com/category/books/biography_10/
        - http://books.toscrape.com/category/books/business_35/
        - http://books.toscrape.com/category/books/childrens_11/

    Pages:
        - http://books.toscrape.com/catalogue/a-light-in-the-attic_1000/
        - http://books.toscrape.com/catalogue/its-only-the-himalayas_981/
        - http://books.toscrape.com/catalogue/libertarianism-for-beginners_982/
        - http://books.toscrape.com/catalogue/mesaerion-the-best-science-fiction_983/
        - http://books.toscrape.com/catalogue/olio_984/

[+] URL: http://books.toscrape.com/category/books/  Status: 200  Depth: 1  Content-Type: text/html

    Summary:
        Total Links : 61
        Categories  : 51
        Pages       : 9
        Other       : 1
    ...
```

---

## Architecture Overview

Arachnide is split into two crates:

- **`arachnide-core`** — library crate containing all crawl logic
- **`arachnide-cli`** — thin binary that wires config, drives the crawler,
  and formats output

### Core Modules

| Module        | Responsibility                                                        |
|---------------|-----------------------------------------------------------------------|
| `config`      | Central `Config` struct; single source of truth for runtime settings  |
| `fetcher`     | Async HTTP client (reqwest); handles timeout, retry, TLS toggle       |
| `parser`      | HTML link extraction via `scraper`; deduplication and asset filtering |
| `scheduler`   | Tokio `Semaphore` wrapper; enforces `--concurrency` limit             |
| `crawler`     | BFS engine; `VecDeque` frontier, `DashSet` visited tracking           |
| `event`       | `CrawlEvent` struct + unbounded mpsc channel for streaming results    |
| `storage`     | Optional async file writer; mirrors URL path under output directory   |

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
- **Single-host only by design.** No explicit cross-domain filtering is
  enforced; BFS will follow off-site links if present in the HTML.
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