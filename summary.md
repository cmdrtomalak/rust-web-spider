# Project Summary

## Overview
We are building a basic web crawler in Rust designed to explore the web beyond standard search indexes. The goal is to discover information and "hits" for manual review, inspired by the concept of searching the "deep web".

## Current Status
A functional, basic command-line crawler has been implemented. It can:
- Accept a starting URL and a maximum depth.
- Recursively visit links found on pages.
- Print visited URLs to the console.
- Respect a politeness delay to avoid overwhelming servers.
- **Respect or ignore `robots.txt` and `ai.txt` rules via CLI modes (`--mode polite` vs `--mode aggressive`).**
- **Interactive TUI:** A terminal user interface to configure, launch, and monitor the crawler in real-time. Supports keyboard navigation (Tab/Shift+Tab), saving results (Ctrl+s), filtering (f), and refining searches (r).
- **Session Management:** Save and load crawl sessions (hits + visited URLs + config) to resume or refine searches later (`--load`).
- **Result Actions:** Open URLs directly from the TUI in a new terminal window with `links` (`o`) or default GUI browser (`b`).
- **Multi-threaded:** Intelligently distributes work across multiple worker threads (4x CPU cores) for maximum efficiency.
- **Data Persistence:** Automatically saves results to JSON files in `out/` directory (CLI default, TUI via Ctrl+s). Includes aggregation for blocked pages.
- **Ad Blocking:** Automatically filters out links to known ad domains listed in `ads.txt`.
- **Anti-Blocking:** Uses realistic browser headers and cookies to bypass basic checks. (Note: Advanced JS challenges still require a headless browser).

## Technology Stack
- **Language:** Rust (Idiomatic)
- **Async Runtime:** Tokio
- **HTTP Client:** Reqwest (with cookies & rustls)
- **HTML Parsing:** Scraper
- **TUI:** Ratatui, Crossterm, Tui-textarea
- **Concurrency:** DashMap, Async-channel, Atomics
- **Robots.txt Parsing:** texting_robots
- **CLI Parsing:** Clap
- **Error Handling:** Anyhow
- **Serialization:** Serde, Serde JSON
