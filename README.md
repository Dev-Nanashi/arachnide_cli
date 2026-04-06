# Arachnide

A lightweight, async CLI web crawler written in Rust. Designed for BFS-based
link discovery on static websites and CTF machines.

---

## Features

- BFS traversal with configurable depth limit
- Same-host scoping — only follows links on the seed domain by default
- Post-redirect URL tracking — redirect chains never re-crawl the same page
- External link reporting — off-domain refs (GitHub, pastebins, hints) are
  always shown even when not crawled
- Discovered-link listing at depth limit — links on the deepest pages are
  always shown so nothing is invisible
- Async HTTP via Tokio + Reqwest with timeout and single retry
- HTML link extraction (`<a>`, `<link>`)
- Relative URL normalization against the base URL
- Static asset filtering (`.jpg`, `.png`, `.css`, `.js`, `.svg`, etc.)
- Per-page link deduplication
- Depth-grouped tree output showing parent→child URL relationships
- Optional HTML response saving to disk (`--output`)
- TLS certificate verification toggle for self-signed certs (`--insecure`)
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
arachnide-cli --url <URL> [OPTIONS]
```

### Flags

| Flag            | Default | Description                                                                                         |
|-----------------|---------|-----------------------------------------------------------------------------------------------------|
| `--url`         | —       | Target URL to begin crawling from (**required**)                                                    |
| `--depth`       | `2`     | Maximum BFS traversal depth (0 = seed URL only, see below)                                          |
| `--concurrency` | `10`    | Max concurrent in-flight HTTP requests                                                              |
| `--output`      | —       | Directory to save raw HTML responses to disk (optional)                                             |
| `--insecure`    | `false` | Disable TLS certificate verification (useful for HTB / self-signed certs)                          |
| `--no-scope`    | `false` | Follow links to **all** domains. Use carefully — depth ≥ 2 without scoping can reach millions of URLs |

### How Depth Works

Depth controls how many "hops" away from the seed URL are fetched:

```
--depth 0  →  seed URL only                           (1 request)
--depth 1  →  seed + every link found on seed page    (~10–100 requests)
--depth 2  →  depth 1 + every link on those pages     (~100–10,000 requests)
--depth 3  →  depth 2 + every link on those pages     (can be 100,000+)
```

For CTF machines `--depth 2` is almost always sufficient to surface hidden
paths and admin panels. The default same-host scoping keeps your depth budget
focused on the target rather than wasting it on external CDNs or social links.

Links discovered on the deepest level (depth limit) are always printed in the
output under `↳ discovered (depth limit — not crawled)` so you can see what
would have been crawled next without re-running with a higher depth.

### Examples

Basic crawl at default depth:
```bash
arachnide-cli --url http://target.htb --depth 2
```

Crawl with TLS disabled and save HTML to disk:
```bash
arachnide-cli \
  --url https://10.10.10.10 \
  --depth 2 \
  --concurrency 5 \
  --insecure \
  --output ./crawl_output
```

Quick recon at depth 0 to see what links exist on the landing page
without crawling any of them:
```bash
arachnide-cli --url http://target.htb --depth 0
```

Follow all domains (use with a low depth):
```bash
arachnide-cli --url http://target.htb --depth 1 --no-scope
```

---

## Example Output

The following is a fictional demo against `http://demo.htb` at `--depth 2`.

```
  ╔══════════════════════════════════════╗
  ║         ARACHNIDE  v1.0              ║
  ╚══════════════════════════════════════╝

  Target    : http://demo.htb
  Max Depth : 2
  Workers   : 10
  Scope     : same-host only

  Crawling.........

  ┌─[ DEPTH 0 ]────────────────────────────────────────────────
  │  [200] http://demo.htb/
  │       type: text/html  ·  8 links found (6 same-host, 2 external)
  │       ↳ external refs (not crawled):
  │           https://github.com/demo-org/demo-app
  │           https://fonts.googleapis.com/css?family=Inter
  │
  ├─[ DEPTH 1 ]── from: http://demo.htb/
  │  ├── [200] http://demo.htb/about.html  (text/html)
  │  ├── [200] http://demo.htb/login.php  (text/html)
  │  ├── [301→] http://demo.htb/admin  (text/html)
  │  ├── [200] http://demo.htb/api/v1/  (application/json)
  │  ├── [404!] http://demo.htb/old-portal  (text/html)
  │  └── [200] http://demo.htb/static/docs.html  (text/html)
  │
  ├─[ DEPTH 2 ]── from: http://demo.htb/login.php
  │  ├── [200] http://demo.htb/login.php?err=1  (text/html)
  │  └── [200] http://demo.htb/forgot-password.php  (text/html)
  │
  ├─[ DEPTH 2 ]── from: http://demo.htb/admin
  │  ├── [200] http://demo.htb/admin/dashboard  (text/html)
  │  ├── [200] http://demo.htb/admin/users  (text/html)
  │  └── [200] http://demo.htb/admin/settings  (text/html)
  │       ↳ external refs:
  │           https://pastebin.com/xK3mN9aB
  │
  ├─[ DEPTH 2 ]── from: http://demo.htb/static/docs.html
  │  └── [200] http://demo.htb/static/api-reference.html  (text/html)
  │        ↳ discovered (depth limit — not crawled):
  │            http://demo.htb/static/api-reference.html#auth
  │            http://demo.htb/static/api-reference.html#endpoints
  │
  └────────────────────────────────────────────────────────────
    12 URLs crawled  ·  depth 0: 1  ·  depth 1: 6  ·  depth 2: 5
```

### Reading the Output

| Symbol / Label | Meaning |
|---|---|
| `[200]` | HTTP 2xx — success |
| `[301→]` | HTTP 3xx — redirect (followed automatically) |
| `[404!]` | HTTP 4xx — client error (still reported) |
| `[500!!]` | HTTP 5xx — server error |
| `[ERR]` | Network failure (timeout, DNS, etc.) |
| `↳ external refs` | Links to other domains — shown but never crawled |
| `↳ discovered (depth limit)` | Same-host links on the deepest page — shown but not crawled further |

---

## Architecture Overview

Arachnide is split into two crates:

- **`arachnide-core`** — library crate containing all crawl logic
- **`arachnide-cli`** — thin binary that wires config, drives the crawler,
  and formats output

### Core Modules

| Module      | Responsibility                                                                           |
|-------------|------------------------------------------------------------------------------------------|
| `config`    | Central `Config` struct; single source of truth for all runtime settings                 |
| `fetcher`   | Async HTTP client (reqwest); captures post-redirect final URL, handles timeout/retry/TLS |
| `parser`    | HTML link extraction via `scraper`; deduplication and static asset filtering             |
| `scheduler` | Tokio `Semaphore` wrapper; bounds concurrency to HTTP requests only                      |
| `crawler`   | BFS engine; level-by-level frontier, `HashSet` visited tracking, same-host scoping       |
| `event`     | `CrawlEvent` struct (includes `parent_url`) + mpsc channel for streaming results         |
| `storage`   | Optional async file writer; mirrors URL path structure under the output directory        |

### Data Flow

```
CLI args
  └─► Config (Arc)
        └─► crawler::run()
              ├─► scheduler (semaphore — HTTP requests only)
              ├─► fetcher::fetch() ──► HTTP response + final URL
              ├─► parser::extract_links() ──► Vec<String> (all links)
              ├─► storage::save() (optional)
              └─► EventSender ──► collected by CLI ──► tree printed to stdout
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
  hostname are followed. Use `--no-scope` to override, but depth ≥ 2
  without scoping can expand to an unmanageable number of URLs.
- **Not suited for large-scale crawling.** The in-memory visited set and
  single-process model will not scale to millions of URLs.
- **One retry only.** Transient network failures beyond a single retry are
  silently dropped.

---

## Future Improvements

- JavaScript rendering via headless browser integration (e.g. `chromiumoxide`)
- Query parameter normalization and canonical URL deduplication
- Regex-based URL include/exclude filters
- Structured JSON output mode alongside the human-readable tree view
- robots.txt and crawl-delay respect
- Rate limiting per host

---

## Disclaimer

This tool is intended for use on systems you own or have explicit permission
to test. Use on unauthorized targets may violate applicable laws. The authors
assume no liability for misuse.