use anyhow::Result;
use chrono::Local;
use std::fs;
use std::path::Path;
use std::collections::{HashMap, HashSet};
use serde::{Serialize, Deserialize};
use crate::crawler::PageSummary;
use crate::cli::Mode;

#[derive(Serialize, Deserialize)]
pub struct Session {
    pub timestamp: String,
    pub start_urls: Vec<String>,
    pub depth: usize,
    pub mode: Mode,
    pub hits: Vec<PageSummary>,
    pub visited: HashSet<String>,
}

#[derive(Serialize)]
#[serde(untagged)]
enum StorageEntry {
    Hit(PageSummary),
    BlockedSummary {
        error_type: String,
        count: usize,
        example_url: String,
        details: String,
    },
}

fn is_blocked(summary: &PageSummary) -> bool {
    let t = summary.title.to_lowercase();
    let s = summary.snippet.to_lowercase();
    
    t.contains("access to this page has been denied") ||
    t.contains("just a moment...") ||
    t.contains("attention required!") ||
    t.contains("security challenge") ||
    t.contains("403 forbidden") ||
    t.contains("access denied") ||
    s.contains("enable javascript and cookies") ||
    s.contains("prove you are not a robot")
}

pub fn generate_filename(first_url: &str) -> String {
    let now = Local::now();
    let timestamp = now.format("%Y-%m-%d:%H-%M-%S%3f").to_string();
    
    let sanitized_url = first_url
        .replace("https://", "")
        .replace("http://", "")
        .replace(|c: char| !c.is_alphanumeric() && c != '-' && c != '.', "_");
        
    // Truncate URL part if too long
    let safe_url = if sanitized_url.len() > 50 {
        &sanitized_url[..50]
    } else {
        &sanitized_url
    };

    format!("out/{}-{}", timestamp, safe_url)
}

pub fn save_session(
    hits: &[PageSummary], 
    visited: &HashSet<String>,
    start_urls: &[String],
    depth: usize,
    mode: Mode
) -> Result<String> {
    if !Path::new("out").exists() {
        fs::create_dir("out")?;
    }

    let first_url = start_urls.first().cloned().unwrap_or_else(|| "unknown".to_string());
    let filename = generate_filename(&first_url);
    let timestamp = Local::now().to_rfc3339();

    let session = Session {
        timestamp,
        start_urls: start_urls.to_vec(),
        depth,
        mode,
        hits: hits.to_vec(),
        visited: visited.clone(),
    };

    let json = serde_json::to_string_pretty(&session)?;
    fs::write(&filename, json)?;
    
    Ok(filename)
}

pub fn load_session(path: &str) -> Result<Session> {
    let content = fs::read_to_string(path)?;
    let session: Session = serde_json::from_str(&content)?;
    Ok(session)
}

pub fn save_hits(hits: &[PageSummary], first_url: &str) -> Result<String> {
    if !Path::new("out").exists() {
        fs::create_dir("out")?;
    }

    let mut entries = Vec::new();
    let mut blocked_counts: HashMap<String, (usize, String, String)> = HashMap::new();

    for hit in hits {
        if is_blocked(hit) {
            let key = hit.title.trim().to_string();
            let entry = blocked_counts.entry(key).or_insert((0, hit.url.clone(), hit.snippet.clone()));
            entry.0 += 1;
        } else {
            entries.push(StorageEntry::Hit(hit.clone()));
        }
    }

    for (title, (count, url, snippet)) in blocked_counts {
        entries.push(StorageEntry::BlockedSummary {
            error_type: title,
            count,
            example_url: url,
            details: snippet,
        });
    }

    let filename = generate_filename(first_url);
    let json = serde_json::to_string_pretty(&entries)?;
    
    fs::write(&filename, json)?;
    
    Ok(filename)
}
