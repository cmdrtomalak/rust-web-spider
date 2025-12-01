use clap::{Parser, ValueEnum};
use serde::Deserialize;

/// Command line arguments for the Deep Crawler.
#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
pub struct Args {
    /// Start URL (Optional, if missing launches TUI)
    #[arg(index = 1)]
    pub start_url: Option<String>,

    /// File containing list of start URLs (one per line)
    #[arg(short = 'f', long)]
    pub input_file: Option<String>,

    /// Maximum recursion depth for the crawler
    #[arg(short = 'd', long, default_value_t = 2)]
    pub max_depth: usize,

    /// Crawling mode (Polite or Aggressive)
    #[arg(short, long, value_enum, default_value_t = Mode::Polite)]
    pub mode: Mode,

    /// Run in CLI mode (headless) instead of TUI
    #[arg(long, action)]
    pub cli: bool,

    /// Load a previous session from a JSON file
    #[arg(long)]
    pub load: Option<String>,
}

/// Defines how the crawler respects site rules.
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, ValueEnum, Debug, Deserialize, serde::Serialize)]
pub enum Mode {
    /// Respects robots.txt and ai.txt rules.
    Polite,
    /// Ignores all restrictions (Aggressive crawling).
    Aggressive,
}
