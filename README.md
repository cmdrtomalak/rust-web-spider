# Deep Crawler

A robust, idiomatic Rust web crawler designed to explore the deep web beyond standard search indexes. It allows for manual review of "hits" and supports post-crawl filtering.

## Features

*   **Deep Discovery:** Recursively follows HTTP/HTTPS links to discover content across domains.
*   **Interactive TUI:** A terminal user interface to configure, launch, and monitor the crawler in real-time.
    *   **Session Management:** Save and load sessions to resume work.
    *   **Post-Crawl Filtering:** Filter results by keyword after the crawl.
    *   **Quick Actions:** Open URLs in text-based (`links`) (in a new window) or GUI browsers directly from the interface.
    *   **Summaries:** Generates titles and text snippets for hits.
*   **Compliance Modes:**
    *   `--mode polite` (Default): Respects `robots.txt` and `ai.txt` rules (combines them).
    *   `--mode aggressive`: Ignores all restrictions (The "Neo" mode).
*   **Ad Blocking:** Automatically filters out links to known ad domains listed in `ads.txt`.
*   **Multi-threaded:** Intelligently distributes work across multiple worker threads (4x CPU cores) for maximum efficiency.
*   **Politeness:** Includes a built-in delay to avoid overwhelming servers, with per-domain rate limiting.
*   **Clean Architecture:** Modularized codebase with clear separation of concerns (CLI, TUI, Crawler, Robots, Storage).
*   **Async/Await:** Built with Tokio for efficient non-blocking I/O.
*   **Anti-Blocking:** Uses realistic browser headers and cookies. Includes aggregation for blocked pages in output files.

## Installation

Ensure you have Rust and Cargo installed.

```bash
# Build the project
cargo build --release
```

## Usage

### Interactive Mode (TUI)
Launch the interactive terminal interface to configure and monitor the crawler. This is the default behavior.

*   **Navigation:** Use `Tab` to move forward, `Shift+Tab` to move backward.
*   **Start URLs:** Enter one URL per line or separate them with semicolons.
*   **Saving:** Press `Ctrl+s` to save the current session (hits, visited URLs, config) to a JSON file in the `out/` directory. Respects active filters.
*   **Refine:** Press `r` to go back to configuration while keeping current results (append mode).
*   **Filter:** Press `f` to filter the displayed hits by keyword.
*   **Open (Text):** Press `o` to open the selected URL in the `links` text browser (spawns new terminal window).
*   **Open (GUI):** Press `b` to open the selected URL in your default web browser.
*   **Reset:** Press `Esc` to stop the crawler and clear all results (start fresh).
*   **Quit:** Press `Q` (or `q`) to quit the application.

```bash
cargo run
# OR with pre-filled values
cargo run -- "https://example.com;https://rust-lang.org"
```

### CLI Mode (Headless)
Run the crawler in headless mode using the `--cli` flag. Results are automatically saved to `out/` upon completion.

```bash
cargo run -- --cli <START_URL> [-d MAX_DEPTH]

# Example:
cargo run -- --cli https://example.com -d 2
```

### Multiple Start URLs
You can provide a list of start URLs via a file (one URL per line).

```bash
cargo run -- --cli --input-file urls.txt -d 2
```

### Loading a Session
You can load a previously saved session to review hits or refine the search.

```bash
cargo run -- --load out/2025-11-30-session.json
```

### Search Mode

Search functionality has been moved to the TUI as a post-crawl filter. The crawler now collects all accessible pages, and you can filter the results list using the `f` key in the TUI.

### Compliance Modes

**Polite Mode (Default)**
Respects `robots.txt` and `ai.txt`.

```bash
cargo run -- https://example.com 2 --mode polite
```

**Aggressive Mode**
Ignores `robots.txt` and `ai.txt`.

```bash
cargo run -- https://example.com 2 --mode aggressive
```

## Options

*   `<START_URL>`: The URL to start crawling from (Required for CLI mode unless `--input-file` is used).
*   `-f, --input-file <FILE>`: Path to a file containing a list of start URLs (one per line).
*   `--load <FILE>`: Load a previous session JSON file.
*   `-d, --max-depth <DEPTH>`: Maximum recursion depth (default: 2).
*   `--cli`: Run in headless CLI mode.
*   `-m, --mode <MODE>`: `polite` or `aggressive` (default: `polite`).

## Development Status

*   **Last Updated:** 2025-11-30T23:59:30.198Z
*   **Current Version:** 0.1.0

### Known Limitations
*   **JavaScript Challenges:** Sites using advanced anti-bot protections (e.g., Cloudflare, PerimeterX) that require JavaScript execution will block the crawler. The crawler currently uses a static HTTP client (`reqwest`).
*   **Workaround:** Blocked pages are aggregated in the output JSON to provide visibility without cluttering the results.
*   **Future Work:** Integration with a headless browser (e.g., `headless_chrome`) is recommended to bypass these challenges.
