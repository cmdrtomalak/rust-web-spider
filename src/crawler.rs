use anyhow::{Result, Context};
use reqwest::{Client, header};
use scraper::{Html, Selector};
use std::collections::HashSet;
use std::time::{Duration, Instant};
use tokio::time::sleep;
use url::Url;
use tokio::sync::mpsc;
use dashmap::{DashSet, DashMap};
use std::sync::{Arc, atomic::{AtomicUsize, AtomicBool, Ordering}};
use async_channel::{Sender, Receiver};

use crate::cli::Mode;
use crate::robots::RobotsChecker;

/// Events emitted by the crawler for UI consumption.
#[derive(Debug, Clone)]
pub enum CrawlEvent {
    Log(String),
    Hit(PageSummary),
    Error(String),
}

use serde::{Serialize, Deserialize};

/// Summary of a relevant page found during the crawl.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageSummary {
    pub title: String,
    pub snippet: String,
    pub url: String,
}

/// Shared state across crawler worker threads.
struct CrawlState {
    visited: DashSet<String>,
    last_request: DashMap<String, Instant>,
    ad_blocklist: Arc<HashSet<String>>,
    active_tasks: AtomicUsize,
}

/// The main Crawler struct.
/// Manages the configuration and execution of the multi-threaded crawl.
pub struct Crawler {
    client: Client,
    start_urls: Vec<String>,
    max_depth: usize,
    mode: Mode,
    robots_checker: RobotsChecker,
    state: Arc<CrawlState>,
    pause_signal: Option<Arc<AtomicBool>>,
    event_sender: Option<mpsc::UnboundedSender<CrawlEvent>>,
}

impl Crawler {
    pub fn new(
        start_urls: Vec<String>, 
        max_depth: usize, 
        mode: Mode, 
        ad_blocklist: HashSet<String>,
        visited: Arc<DashSet<String>>,
        pause_signal: Option<Arc<AtomicBool>>,
        event_sender: Option<mpsc::UnboundedSender<CrawlEvent>>
    ) -> Result<Self> {
        let mut headers = header::HeaderMap::new();
        headers.insert(header::ACCEPT, header::HeaderValue::from_static("text/html,application/xhtml+xml,application/xml;q=0.9,image/avif,image/webp,image/apng,*/*;q=0.8,application/signed-exchange;v=b3;q=0.7"));
        headers.insert(header::ACCEPT_LANGUAGE, header::HeaderValue::from_static("en-US,en;q=0.9"));
        headers.insert(header::UPGRADE_INSECURE_REQUESTS, header::HeaderValue::from_static("1"));
        headers.insert("sec-ch-ua", header::HeaderValue::from_static("\"Not_A Brand\";v=\"8\", \"Chromium\";v=\"120\", \"Google Chrome\";v=\"120\""));
        headers.insert("sec-ch-ua-mobile", header::HeaderValue::from_static("?0"));
        headers.insert("sec-ch-ua-platform", header::HeaderValue::from_static("\"macOS\""));
        headers.insert("sec-fetch-dest", header::HeaderValue::from_static("document"));
        headers.insert("sec-fetch-mode", header::HeaderValue::from_static("navigate"));
        headers.insert("sec-fetch-site", header::HeaderValue::from_static("none"));
        headers.insert("sec-fetch-user", header::HeaderValue::from_static("?1"));

        let client = Client::builder()
            .user_agent("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36")
            .default_headers(headers)
            .cookie_store(true)
            .timeout(Duration::from_secs(10))
            .build()?;

        for url in &start_urls {
            // Validate start URL
            Url::parse(url).context(format!("Invalid start URL: {}", url))?;
        }

        Ok(Self {
            client: client.clone(),
            start_urls,
            max_depth,
            mode,
            robots_checker: RobotsChecker::new(client),
            state: Arc::new(CrawlState {
                visited: (*visited).clone(),
                last_request: DashMap::new(),
                ad_blocklist: Arc::new(ad_blocklist),
                active_tasks: AtomicUsize::new(0),
            }),
            pause_signal,
            event_sender,
        })
    }

    /// Logs a message to the event stream or stdout.
    fn log(&self, msg: String) {
        if let Some(sender) = &self.event_sender {
            let _ = sender.send(CrawlEvent::Log(msg));
        } else {
            println!("{}", msg);
        }
    }

    /// Starts the crawling process.
    /// Spawns worker threads based on CPU count and distributes work via a channel.
    pub async fn run(&mut self) -> Result<()> {
        let num_workers = num_cpus::get() * 4;
        self.log(format!("Starting crawl with {} workers...", num_workers));

        let (tx, rx): (Sender<(String, usize)>, Receiver<(String, usize)>) = async_channel::unbounded();

        // Initialize queue with start URLs
        for url in &self.start_urls {
            self.state.active_tasks.fetch_add(1, Ordering::SeqCst);
            tx.send((url.clone(), 0)).await?;
        }

        let mut handles = Vec::new();

        for i in 0..num_workers {
            let rx = rx.clone();
            let tx = tx.clone();
            let client = self.client.clone();
            let state = self.state.clone();
            let robots_checker = self.robots_checker.clone();
            let mode = self.mode;
            let max_depth = self.max_depth;
            let event_sender = self.event_sender.clone();
            let pause_signal = self.pause_signal.clone();
            
            let worker_id = i;

            let handle = tokio::spawn(async move {
                while let Ok((url_str, depth)) = rx.recv().await {
                    // Check pause signal
                    if let Some(signal) = &pause_signal {
                        while signal.load(Ordering::SeqCst) {
                            sleep(Duration::from_millis(100)).await;
                        }
                    }

                    // Check if already visited
                    if state.visited.contains(&url_str) {
                        let remaining = state.active_tasks.fetch_sub(1, Ordering::SeqCst) - 1;
                        if remaining == 0 {
                            tx.close();
                        }
                        continue;
                    }

                    // Politeness check (Rate limiting per domain)
                    if let Ok(url) = Url::parse(&url_str) {
                        if let Some(host) = url.host_str() {
                            let host_string = host.to_string();
                            let last = state.last_request.get(&host_string).map(|v| *v);
                            
                            if let Some(last_time) = last {
                                let elapsed = last_time.elapsed();
                                if elapsed < Duration::from_millis(500) {
                                    sleep(Duration::from_millis(500) - elapsed).await;
                                }
                            }
                            state.last_request.insert(host_string, Instant::now());
                        }
                    }

                    // Robots.txt check
                    if mode == Mode::Polite {
                        if !robots_checker.is_allowed(&url_str).await {
                            if let Some(sender) = &event_sender {
                                let _ = sender.send(CrawlEvent::Log(format!("[-] Blocked by robots.txt: {}", url_str)));
                            }
                            let remaining = state.active_tasks.fetch_sub(1, Ordering::SeqCst) - 1;
                            if remaining == 0 {
                                tx.close();
                            }
                            continue;
                        }
                    }

                    if let Some(sender) = &event_sender {
                        let _ = sender.send(CrawlEvent::Log(format!("[Worker {}] Visiting: {}", worker_id, url_str)));
                    } else {
                        println!("[Worker {}] Visiting: {}", worker_id, url_str);
                    }
                    
                    state.visited.insert(url_str.clone());

                    if depth >= max_depth {
                        let remaining = state.active_tasks.fetch_sub(1, Ordering::SeqCst) - 1;
                        if remaining == 0 {
                            tx.close();
                        }
                        continue;
                    }

                    // Fetch and Extract
                    match Crawler::fetch_and_extract(&client, &url_str, &state.ad_blocklist).await {
                        Ok((links, summary)) => {
                            if let Some(s) = summary {
                                // Report Hit
                                if let Some(sender) = &event_sender {
                                    let _ = sender.send(CrawlEvent::Hit(s.clone()));
                                    let _ = sender.send(CrawlEvent::Log(format!("[+] HIT: {}", s.title)));
                                    let _ = sender.send(CrawlEvent::Log(format!("    -> Found {} links", links.len())));
                                } else {
                                    println!("    [+] HIT! Found relevant content: {}", s.title);
                                }

                                // Add links to queue
                                for link in links {
                                    if !state.visited.contains(&link) {
                                        state.active_tasks.fetch_add(1, Ordering::SeqCst);
                                        if let Err(_) = tx.send((link, depth + 1)).await {
                                            // Channel closed, rollback
                                            state.active_tasks.fetch_sub(1, Ordering::SeqCst);
                                        }
                                    }
                                }
                            }
                        }
                        Err(e) => {
                            if let Some(sender) = &event_sender {
                                let _ = sender.send(CrawlEvent::Error(format!("[-] Failed to fetch {}: {}", url_str, e)));
                            }
                        }
                    }

                    // Task done
                    let remaining = state.active_tasks.fetch_sub(1, Ordering::SeqCst) - 1;
                    if remaining == 0 {
                        tx.close();
                    }
                }
            });
            handles.push(handle);
        }

        // Wait for all workers to finish
        for handle in handles {
            handle.await?;
        }

        self.log("Crawl finished.".to_string());
        Ok(())
    }

    /// Fetches the URL and extracts links and summary.
    /// Returns a tuple of (Links, Optional Summary).
    async fn fetch_and_extract(
        client: &Client, 
        url_str: &str, 
        ad_blocklist: &HashSet<String>
    ) -> Result<(Vec<String>, Option<PageSummary>)> {
        let res = client.get(url_str).send().await?;
        let html_text = res.text().await?;
        
        let document = Html::parse_document(&html_text);
        
        // Extract title
        let title_selector = Selector::parse("title").unwrap();
        let title = document.select(&title_selector).next()
            .map(|e| e.text().collect::<Vec<_>>().join(" "))
            .unwrap_or_else(|| "No Title".to_string());

        // Extract body text for relevance check
        let body_selector = Selector::parse("body").unwrap();
        let body_text = document.select(&body_selector).next()
            .map(|e| e.text().collect::<Vec<_>>().join(" "))
            .unwrap_or_default();

        // Create summary
        let snippet: String = body_text.chars().take(200).collect();
        let summary = PageSummary {
            title,
            snippet: format!("{}...", snippet.replace('\n', " ").trim()),
            url: url_str.to_string(),
        };

        // Extract links
        let selector = Selector::parse("a").unwrap();
        let mut links = Vec::new();
        let base_url = Url::parse(url_str)?;

        for element in document.select(&selector) {
            if let Some(href) = element.value().attr("href") {
                if let Ok(url) = base_url.join(href) {
                    // We will collect all valid HTTP/HTTPS links
                    if url.scheme() == "http" || url.scheme() == "https" {
                        if let Some(host) = url.host_str() {
                            // Check if host is in ad blocklist
                            if !ad_blocklist.contains(host) {
                                links.push(url.to_string());
                            }
                        }
                    }
                }
            }
        }
        
        Ok((links, Some(summary)))
    }
}
