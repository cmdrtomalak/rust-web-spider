# Developer Guide: Deep Crawler

Welcome to the Deep Crawler codebase! This guide is designed to help you understand the architecture, dependencies, and logic of this multi-threaded, TUI-enabled web crawler.

## 1. Project Overview

Deep Crawler is a Rust-based tool designed to explore the "deep web" by recursively following links from a set of starting URLs. It features:
- **Multi-threading**: Utilizes a worker pool to crawl in parallel.
- **Politeness**: Respects `robots.txt` (optional) and enforces per-domain rate limiting.
- **Interactive TUI**: A terminal user interface for real-time monitoring and configuration.
- **Ad Blocking**: Filters out known ad domains.

## 2. Project Structure

The source code is modularized in the `src/` directory:

- **`main.rs`**: The entry point. It handles initial setup, loads the ad blocklist, parses CLI arguments, and decides whether to launch the TUI or run in headless CLI mode.
- **`cli.rs`**: Defines the command-line arguments using the `clap` crate.
- **`crawler.rs`**: Contains the core crawling logic, worker pool implementation, and HTML parsing.
- **`robots.rs`**: Handles fetching and parsing of `robots.txt` and `ai.txt` files to determine if a URL is allowed.
- **`tui.rs`**: Implements the Terminal User Interface using `ratatui`.

## 3. Key Crates & Dependencies

We rely on several robust crates from the Rust ecosystem:

### Core & Async
- **`tokio`**: The asynchronous runtime powering the application. We use it for non-blocking I/O, task spawning, and synchronization.
- **`anyhow`**: Provides flexible error handling and context.

### Networking & Parsing
- **`reqwest`**: A high-level HTTP client used for fetching web pages and robots.txt files.
- **`scraper`**: Used to parse HTML and extract data (titles, body text, links) using CSS selectors.
- **`texting_robots`**: A compliant parser for `robots.txt` files.
- **`url`**: Standard URL parsing and manipulation.

### Concurrency
- **`dashmap`**: Provides high-performance, thread-safe concurrent hashmaps (`DashMap`, `DashSet`). Used to store visited URLs and rate-limiting timestamps without heavy mutex contention.
- **`async-channel`**: A multi-producer, multi-consumer (MPMC) channel used to distribute URLs to worker threads.
- **`num_cpus`**: Detects the number of CPU cores to determine the optimal worker pool size.

### Interface
- **`clap`**: Parses command-line arguments.
- **`ratatui`**: A library for building rich Terminal User Interfaces.
- **`crossterm`**: Handles low-level terminal manipulation (events, raw mode) for Ratatui.
- **`tui-textarea`**: A widget for text input fields within the TUI.

## 4. Module Deep Dive

### `src/main.rs`
**Role**: Orchestrator.
- Loads `ads.txt` into a `HashSet`.
- Checks for the `--cli` flag.
- If `--cli` is present, validates inputs and initializes the `Crawler` directly.
- If not, passes control to `tui::run_tui`.

### `src/crawler.rs`
**Role**: The Engine.
- **`Crawler` struct**: Holds configuration and shared state.
- **`CrawlState` struct**: Shared via `Arc`. Contains:
    - `visited`: A `DashSet` of visited URLs to prevent cycles.
    - `last_request`: A `DashMap` tracking the last access time for each domain (for rate limiting).
    - `active_tasks`: An `AtomicUsize` to track when the crawl is complete (when queue is empty and no workers are busy).
- **`run()`**:
    - Spawns `N` worker threads (where `N = 4 * CPU cores`).
    - Creates an `async_channel`.
    - Workers loop on the channel receiver:
        1. Check `visited`.
        2. Check `robots.txt` (via `RobotsChecker`).
        3. Enforce per-domain rate limiting (sleep if necessary).
        4. Fetch page.
        5. Extract links and add unvisited ones to the channel.
        6. Emit events (`Log`, `Hit`, `Error`) to the UI.

### `src/robots.rs`
**Role**: The Gatekeeper.
- **`RobotsChecker` struct**: Wraps a `DashMap` cache of domain -> `Robot` rules.
- **`is_allowed()`**: Checks if a URL is permitted. If the domain rules aren't cached, it fetches `robots.txt` and `ai.txt`, combines them, parses them, and caches the result.

### `src/tui.rs`
**Role**: The Dashboard.
- **`App` struct**: Holds UI state (input fields, logs, hit list, current mode).
- **`run_tui()`**: Sets up the terminal (raw mode) and runs the main event loop.
- **Event Loop**:
    - Draws the UI using `ratatui`.
    - Listens for user input (keyboard).
    - Listens for `CrawlEvent` messages from the `Crawler` (via an `mpsc` channel).
    - Updates the `App` state based on events (e.g., appending logs, adding hits).

## 5. How to Read the Code

1.  **Start at `src/cli.rs`**: Understand what inputs the program accepts.
2.  **Go to `src/main.rs`**: See how the application bootstraps.
3.  **Dive into `src/crawler.rs`**: This is the most complex part. Focus on the `run` method and the worker loop to understand the concurrency model.
4.  **Check `src/robots.rs`**: To see how compliance is handled.
5.  **Explore `src/tui.rs`**: To see how the async crawler communicates back to the synchronous UI loop.

Happy Coding!
