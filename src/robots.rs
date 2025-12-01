use reqwest::Client;
use dashmap::DashMap;
use url::Url;
use texting_robots::Robot;
use std::sync::Arc;

/// Handles checking of `robots.txt` and `ai.txt` rules for domains.
/// Caches results to avoid repeated fetches.
#[derive(Clone)]
pub struct RobotsChecker {
    client: Client,
    cache: Arc<DashMap<String, Option<Robot>>>, // Domain -> Robot rules
}

impl RobotsChecker {
    pub fn new(client: Client) -> Self {
        Self {
            client,
            cache: Arc::new(DashMap::new()),
        }
    }

    /// Checks if the given URL is allowed to be crawled.
    /// Fetches rules if not already cached.
    pub async fn is_allowed(&self, url_str: &str) -> bool {
        let url = match Url::parse(url_str) {
            Ok(u) => u,
            Err(_) => return false,
        };

        let domain = match url.host_str() {
            Some(d) => d.to_string(),
            None => return false,
        };

        if !self.cache.contains_key(&domain) {
            self.fetch_rules(&domain, url.scheme()).await;
        }

        if let Some(entry) = self.cache.get(&domain) {
            if let Some(robot) = entry.value() {
                return robot.allowed(url_str);
            }
        }

        true // Default to allowed if no rules found or error
    }

    /// Fetches and combines `robots.txt` and `ai.txt` for a domain.
    async fn fetch_rules(&self, domain: &str, scheme: &str) {
        let robots_url = format!("{}://{}/robots.txt", scheme, domain);
        let ai_url = format!("{}://{}/ai.txt", scheme, domain);

        let mut combined_rules = String::new();

        // Fetch robots.txt
        if let Ok(res) = self.client.get(&robots_url).send().await {
            if res.status().is_success() {
                if let Ok(text) = res.text().await {
                    combined_rules.push_str(&text);
                    combined_rules.push('\n');
                }
            }
        }

        // Fetch ai.txt
        if let Ok(res) = self.client.get(&ai_url).send().await {
            if res.status().is_success() {
                if let Ok(text) = res.text().await {
                    combined_rules.push_str(&text);
                    combined_rules.push('\n');
                }
            }
        }

        if combined_rules.trim().is_empty() {
            self.cache.insert(domain.to_string(), None);
        } else {
            // We use "DeepCrawler" as our user agent for checking
            let robot = Robot::new("DeepCrawler", combined_rules.as_bytes()).ok();
            self.cache.insert(domain.to_string(), robot);
        }
    }
}
