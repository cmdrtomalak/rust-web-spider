//! Entry point for the Deep Crawler application.
//! Handles command-line argument parsing and initializes the crawler in either
//! TUI (Terminal User Interface) mode or CLI (Headless) mode.

mod cli;
mod crawler;
mod robots;
mod tui;
mod storage;

use anyhow::Result;
use clap::Parser;
use cli::Args;
use crawler::{Crawler, CrawlEvent};
use std::collections::HashSet;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

fn load_ad_blocklist() -> HashSet<String> {
    let mut blocklist = HashSet::new();
    let path = Path::new("ads.txt");
    
    if path.exists() {
        if let Ok(file) = File::open(path) {
            let reader = BufReader::new(file);
            for line in reader.lines() {
                if let Ok(l) = line {
                    let trimmed = l.trim();
                    if !trimmed.is_empty() && !trimmed.starts_with('#') {
                        blocklist.insert(trimmed.to_string());
                    }
                }
            }
            // println!("[+] Loaded {} ad domains from ads.txt", blocklist.len());
        }
    }
    blocklist
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    let ad_blocklist = load_ad_blocklist();

    // Collect start URLs
    let mut start_urls = Vec::new();
    if let Some(url) = &args.start_url {
        for u in url.split(';') {
            let trimmed = u.trim();
            if !trimmed.is_empty() {
                start_urls.push(trimmed.to_string());
            }
        }
    }
    if let Some(file_path) = &args.input_file {
        let path = Path::new(file_path);
        if path.exists() {
            let file = File::open(path)?;
            let reader = BufReader::new(file);
            for line in reader.lines() {
                let line = line?;
                let trimmed = line.trim();
                if !trimmed.is_empty() {
                    start_urls.push(trimmed.to_string());
                }
            }
        } else {
            eprintln!("Error: Input file '{}' not found.", file_path);
            std::process::exit(1);
        }
    }

    // Validate count
    if start_urls.len() > 100 {
        eprintln!("Error: Maximum 100 start URLs allowed. You provided {}.", start_urls.len());
        std::process::exit(1);
    }

    if !args.cli {
        let mut loaded_session = None;
        let mut final_start_urls = start_urls;
        let mut final_depth = args.max_depth;
        let mut final_mode = args.mode;

        if let Some(path) = &args.load {
            match storage::load_session(path) {
                Ok(session) => {
                    final_start_urls = session.start_urls.clone();
                    final_depth = session.depth;
                    final_mode = session.mode;
                    loaded_session = Some(session);
                }
                Err(e) => {
                    eprintln!("Error loading session from {}: {}", path, e);
                    std::process::exit(1);
                }
            }
        }

        // Launch TUI (default)
        return tui::run_tui(
            ad_blocklist, 
            final_start_urls, 
            final_depth, 
            final_mode,
            loaded_session
        ).await;
    }

    // CLI Mode
    if start_urls.is_empty() {
        eprintln!("Error: At least one start URL is required in CLI mode.");
        eprintln!("Usage: deep_crawler --cli <START_URL> [MAX_DEPTH]");
        eprintln!("   OR: deep_crawler --cli --input-file <FILE> [MAX_DEPTH]");
        std::process::exit(1);
    }

    println!("Starting crawl on {} URLs with depth {} (Mode: {:?})", start_urls.len(), args.max_depth, args.mode);
    
    println!("[+] Loaded {} ad domains from ads.txt", ad_blocklist.len());
    
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();

    let mut crawler = Crawler::new(
        start_urls.clone(), 
        args.max_depth, 
        args.mode, 
        ad_blocklist,
        std::sync::Arc::new(dashmap::DashSet::new()), // Empty visited set for CLI
        None, // No pause signal in CLI mode
        Some(tx)
    )?;

    let crawler_handle = tokio::spawn(async move {
        crawler.run().await
    });

    let mut hits = Vec::new();
    while let Some(event) = rx.recv().await {
        match event {
            CrawlEvent::Log(msg) => println!("{}", msg),
            CrawlEvent::Hit(summary) => {
                println!("    [+] HIT! Found relevant content: {}", summary.title);
                hits.push(summary);
            }
            CrawlEvent::Error(msg) => eprintln!("{}", msg),
        }
    }

    crawler_handle.await??;

    if !hits.is_empty() {
        match storage::save_hits(&hits, &start_urls[0]) {
            Ok(filename) => println!("[+] Saved {} hits to {}", hits.len(), filename),
            Err(e) => eprintln!("[-] Failed to save hits: {}", e),
        }
    }

    Ok(())
}
