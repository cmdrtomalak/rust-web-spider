# Implementation Plan

## Goal
Create a robust web crawler to find information on the deep web for manual review.

## Progress
- [x] **Project Initialization**: Created a new Rust project `deep_crawler`.
- [x] **Dependency Management**: Added `reqwest`, `scraper`, `tokio`, `url`, and `anyhow`.
- [x] **Core Logic Implementation**:
    - Implemented `Crawler` struct with `Client`, `visited` set, and `queue`.
    - Implemented BFS traversal using `VecDeque`.
    - Added link extraction logic using CSS selectors.
    - Added politeness delay (500ms).
- [x] **CLI Interface**: Added basic command-line argument parsing for start URL and depth.
- [x] **Verification**: Verified functionality by crawling `https://example.com`.
- [x] **Robots.txt & AI Compliance**:
    - Added `texting_robots` crate for parsing.
    - Implemented `RobotsChecker` to fetch and check `robots.txt` and `ai.txt`.
    - Added `--mode` flag (`polite` vs `aggressive`) using `clap`.
- [x] **Search Functionality**:
    - Removed `--query` argument and "rabbit hole" logic to broaden crawl scope.
    - Implemented post-crawl filtering in TUI (`f` key).
    - Added summary generation (Title + Snippet).
- [x] **Ad Blocking**:
    - Fetched common ad domain list to `ads.txt`.
    - Implemented filtering in `Crawler` to skip links matching ad domains.
- [x] **Interactive TUI**:
    - Implemented a Ratatui-based interface.
    - Added configuration screen for URL, depth, query, and mode.
    - Added real-time monitoring of logs and hits.
    - Added scrolling support for results.
- [x] **Multiple Start URLs**:
    - Added `--input-file` argument to load URLs from a file.
    - Updated `Crawler` to accept a vector of start URLs.
    - Enforced a limit of 100 start URLs.
    - Updated TUI to handle multiple start URLs.
    - Changed `max_depth` to a named flag `-d` for better CLI ergonomics.
    - Added support for semicolon-separated URLs in CLI and TUI.
- [x] **TUI Improvements**:
    - Added Shift+Tab navigation for backward focus movement.
    - Improved URL input handling to support multiple lines and semicolons.
    - Added `Ctrl+s` shortcut to save results to JSON.
    - Added `o` shortcut to open URL in `links` (text browser).
    - Added `b` shortcut to open URL in default GUI browser.
    - Fixed navigation in filtered results list.
- [x] **Data Persistence**:
    - Implemented `storage` module to save hits to JSON files.
    - Added automatic saving in CLI mode.
    - Added manual saving in TUI mode.
    - Filename format: `out/YYYY-mm-dd:HH-MM-sSS-<first url>`.
    - Implemented aggregation for blocked/challenge pages to reduce log noise.
- [x] **Multi-threading**:
    - Replaced `VecDeque` with `async_channel` for concurrent work distribution.
    - Used `DashMap` and `DashSet` for thread-safe state management.
    - Implemented a worker pool strategy (workers = 4 * CPU cores).
    - Added per-domain rate limiting to maintain politeness while parallelizing.
    - Implemented atomic task counting for robust termination detection.
- [x] **Anti-Blocking Measures**:
    - Enabled `reqwest` cookies support.
    - Updated HTTP headers to mimic a real browser (User-Agent, Sec-Ch-Ua, etc.).
- [x] **Code Cleanup & Documentation**:
    - Modularized code into `cli`, `crawler`, `robots`, `tui`, `storage`.
    - Added Rustdoc comments to all public APIs.
    - Removed unused code and imports.
    - Ensured idiomatic Rust practices (Arc, DashMap, Error Handling).
- [x] **Session Management**:
    - Implemented `Session` struct to store hits, visited URLs, and configuration.
    - Added `--load` CLI argument to resume/refine previous sessions.
    - Updated TUI `Ctrl+s` to save full session state.
    - Updated TUI to respect filtered results when saving.
- [x] **TUI UX Improvements**:
    - Updated `o` key to spawn a new terminal window for `links` (supports Terminal.app, iTerm2, Ghostty).
    - Fixed issue where `links` would mess up the TUI layout.

## Next Steps (for the next developer)
- [ ] **Headless Browser Integration**: Integrate `headless_chrome` or `fantoccini` to bypass JavaScript challenges (Cloudflare, PerimeterX) that static HTTP clients cannot handle.
- [ ] **User Agent Rotation**: Rotate user agents to avoid blocking.
- [ ] **Error Handling**: Improve error handling for specific HTTP status codes (e.g., 429 Too Many Requests).
