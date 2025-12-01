use crate::cli::Mode;
use crate::crawler::{CrawlEvent, Crawler, PageSummary};
use crate::storage;
use dashmap::DashSet;
use ratatui::crossterm::{
    event::{
        self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers,
    },
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::{Backend, CrosstermBackend},
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, Paragraph},
    Frame, Terminal,
};
use std::collections::HashSet;
use std::env;
use std::io;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use tokio::sync::mpsc;
use tui_textarea::TextArea;

/// UI Focus state
enum Focus {
    Url,
    Depth,
    Mode,
}

enum AppState {
    Config,
    Running,
    Done,
}

pub struct App<'a> {
    url_input: TextArea<'a>,
    depth_input: TextArea<'a>,
    mode: Mode,
    focus: Focus,
    state: AppState,
    logs: Vec<String>,
    hits: Vec<PageSummary>,
    hit_list_state: ratatui::widgets::ListState,
    ad_blocklist: HashSet<String>,
    filter_input: TextArea<'a>,
    show_filter: bool,
    filter_focused: bool,
    preserve_data: bool,
    pause_signal: Arc<AtomicBool>,
    visited: Arc<DashSet<String>>,
}

impl<'a> App<'a> {
    pub fn new(
        ad_blocklist: HashSet<String>,
        start_urls: Vec<String>,
        depth: usize,
        mode: Mode,
        loaded_hits: Option<Vec<PageSummary>>,
        loaded_visited: Option<HashSet<String>>,
    ) -> Self {
        let mut url_input = TextArea::default();
        if !start_urls.is_empty() {
            // Join with newlines for the text area
            let text = start_urls.join("\n");
            url_input.insert_str(&text);
        } else {
            url_input.set_placeholder_text("https://example.com;\nhttps://another-site.com");
        }
        url_input.set_block(
            Block::default()
                .borders(Borders::ALL)
                .title("Start URLs (One per line)"),
        );

        let mut depth_input = TextArea::default();
        depth_input.insert_str(depth.to_string());
        depth_input.set_block(Block::default().borders(Borders::ALL).title("Max Depth"));

        let mut filter_input = TextArea::default();
        filter_input.set_block(Block::default().borders(Borders::ALL).title("Filter Hits"));

        let visited = Arc::new(DashSet::new());
        if let Some(v) = loaded_visited {
            for url in v {
                visited.insert(url);
            }
        }

        Self {
            url_input,
            depth_input,
            mode,
            focus: Focus::Url,
            state: AppState::Config,
            logs: Vec::new(),
            hits: loaded_hits.unwrap_or_default(),
            hit_list_state: ratatui::widgets::ListState::default(),
            ad_blocklist,
            filter_input,
            show_filter: false,
            filter_focused: false,
            preserve_data: false,
            pause_signal: Arc::new(AtomicBool::new(false)),
            visited,
        }
    }

    fn next_focus(&mut self) {
        self.focus = match self.focus {
            Focus::Url => Focus::Depth,
            Focus::Depth => Focus::Mode,
            Focus::Mode => Focus::Url,
        };
    }

    fn prev_focus(&mut self) {
        self.focus = match self.focus {
            Focus::Url => Focus::Mode,
            Focus::Mode => Focus::Depth,
            Focus::Depth => Focus::Url,
        };
    }

    fn toggle_mode(&mut self) {
        self.mode = match self.mode {
            Mode::Polite => Mode::Aggressive,
            Mode::Aggressive => Mode::Polite,
        };
    }

    fn get_filtered_hits(&self) -> Vec<&PageSummary> {
        let filter_text = self
            .filter_input
            .lines()
            .get(0)
            .cloned()
            .unwrap_or_default()
            .to_lowercase();
        if filter_text.is_empty() {
            self.hits.iter().collect()
        } else {
            self.hits
                .iter()
                .filter(|h| {
                    h.title.to_lowercase().contains(&filter_text)
                        || h.url.to_lowercase().contains(&filter_text)
                        || h.snippet.to_lowercase().contains(&filter_text)
                })
                .collect()
        }
    }
}

fn get_links_path() -> String {
    if let Ok(output) = std::process::Command::new("which").arg("links").output() {
        if output.status.success() {
            return String::from_utf8_lossy(&output.stdout).trim().to_string();
        }
    }
    "links".to_string()
}

fn open_in_terminal(url: &str) {
    let links_path = get_links_path();
    let term_program = env::var("TERM_PROGRAM").unwrap_or_default();

    if term_program == "ghostty" {
        let _ = std::process::Command::new("open")
            .arg("-na")
            .arg("Ghostty.app")
            .arg("--args")
            .arg("-e")
            .arg("bash")
            .arg("-c")
            .arg(format!("'{}' '{}'", links_path, url))
            .output();
    } else if term_program == "iTerm.app" {
        let script = format!(
            "tell application \"iTerm\"
                create window with default profile
                tell current session of current window
                    write text \"{} {}\"
                end tell
            end tell",
            links_path, url
        );
        let _ = std::process::Command::new("osascript")
            .arg("-e")
            .arg(script)
            .output();
    } else {
        // Default to Terminal.app
        let script = format!(
            "tell application \"Terminal\"
                do script \"{} {}\"
                activate
            end tell",
            links_path, url
        );
        let _ = std::process::Command::new("osascript")
            .arg("-e")
            .arg(script)
            .output();
    }
}

pub async fn run_tui(
    ad_blocklist: HashSet<String>,
    start_urls: Vec<String>,
    depth: usize,
    mode: Mode,
    loaded_session: Option<storage::Session>,
) -> anyhow::Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let (hits, visited) = if let Some(session) = loaded_session {
        (Some(session.hits), Some(session.visited))
    } else {
        (None, None)
    };

    let mut app = App::new(ad_blocklist, start_urls, depth, mode, hits, visited);
    let res = run_app(&mut terminal, &mut app).await;

    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    if let Err(err) = res {
        println!("{:?}", err);
    }

    Ok(())
}

async fn run_app<B: Backend>(terminal: &mut Terminal<B>, app: &mut App<'_>) -> io::Result<()> {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let mut crawler_handle: Option<tokio::task::JoinHandle<()>> = None;

    loop {
        terminal.draw(|f| ui(f, app))?;

        // Handle async events from crawler
        while let Ok(event) = rx.try_recv() {
            match event {
                CrawlEvent::Log(msg) => {
                    app.logs.push(msg);
                    if app.logs.len() > 1000 {
                        app.logs.remove(0);
                    }
                }
                CrawlEvent::Hit(summary) => {
                    app.hits.push(summary);
                }
                CrawlEvent::Error(msg) => {
                    app.logs.push(format!("ERROR: {}", msg));
                }
            }
        }

        // Check if crawler is done
        if let Some(handle) = &crawler_handle {
            if handle.is_finished() {
                app.state = AppState::Done;
                crawler_handle = None;
                app.logs.push("Crawler finished.".to_string());
            }
        }

        // Handle input
        if event::poll(std::time::Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    match app.state {
                        AppState::Config => {
                            match key.code {
                                KeyCode::Esc => return Ok(()),
                                KeyCode::Tab => app.next_focus(),
                                KeyCode::BackTab => app.prev_focus(),
                                KeyCode::Enter => {
                                    // Start crawling
                                    let urls: Vec<String> = app
                                        .url_input
                                        .lines()
                                        .iter()
                                        .flat_map(|s| s.split(';'))
                                        .map(|s| s.trim().to_string())
                                        .filter(|s| !s.is_empty())
                                        .collect();

                                    let depth = app
                                        .depth_input
                                        .lines()
                                        .get(0)
                                        .and_then(|s| s.parse().ok())
                                        .unwrap_or(2);

                                    if urls.len() > 100 {
                                        app.logs.push(
                                            "ERROR: Maximum 100 start URLs allowed.".to_string(),
                                        );
                                    } else if !urls.is_empty() {
                                        app.state = AppState::Running;

                                        if !app.preserve_data {
                                            app.logs.clear();
                                            app.hits.clear();
                                        }
                                        app.preserve_data = false; // Reset flag

                                        app.logs.push(format!(
                                            "Starting crawl on {} URLs...",
                                            urls.len()
                                        ));

                                        let tx_clone = tx.clone();
                                        let mode = app.mode;
                                        let ad_blocklist = app.ad_blocklist.clone();
                                        let pause_signal = app.pause_signal.clone();
                                        let visited = app.visited.clone();
                                        // Reset pause state
                                        pause_signal.store(false, Ordering::SeqCst);

                                        crawler_handle = Some(tokio::spawn(async move {
                                            match Crawler::new(
                                                urls,
                                                depth,
                                                mode,
                                                ad_blocklist,
                                                visited,
                                                Some(pause_signal),
                                                Some(tx_clone.clone()),
                                            ) {
                                                Ok(mut crawler) => {
                                                    if let Err(e) = crawler.run().await {
                                                        let _ = tx_clone
                                                            .send(CrawlEvent::Error(e.to_string()));
                                                    }
                                                }
                                                Err(e) => {
                                                    let _ = tx_clone
                                                        .send(CrawlEvent::Error(e.to_string()));
                                                }
                                            }
                                        }));
                                    }
                                }
                                _ => match app.focus {
                                    Focus::Url => {
                                        app.url_input.input(key);
                                    }
                                    Focus::Depth => {
                                        app.depth_input.input(key);
                                    }
                                    Focus::Mode => {
                                        if key.code == KeyCode::Left || key.code == KeyCode::Right {
                                            app.toggle_mode();
                                        }
                                    }
                                },
                            }
                        }
                        AppState::Running | AppState::Done => {
                            if app.filter_focused {
                                match key.code {
                                    KeyCode::Esc => {
                                        app.filter_focused = false;
                                        app.show_filter = false;
                                        // Clear filter
                                        app.filter_input = TextArea::default();
                                        app.filter_input.set_block(
                                            Block::default()
                                                .borders(Borders::ALL)
                                                .title("Filter Hits"),
                                        );
                                    }
                                    KeyCode::Enter => {
                                        app.filter_focused = false;
                                    }
                                    _ => {
                                        app.filter_input.input(key);
                                    }
                                }
                            } else {
                                match key.code {
                                    KeyCode::Char('q') | KeyCode::Char('Q') => return Ok(()),
                                    KeyCode::Esc => {
                                        // Stop crawler if running
                                        if let Some(handle) = crawler_handle.take() {
                                            handle.abort();
                                        }
                                        app.state = AppState::Config;
                                        app.preserve_data = false;
                                        app.logs.clear();
                                        app.hits.clear();
                                        app.show_filter = false;
                                        app.filter_focused = false;
                                    }
                                    KeyCode::Char('r') => {
                                        // Refine: Go back to config, preserve data
                                        if let Some(handle) = crawler_handle.take() {
                                            handle.abort();
                                        }
                                        app.state = AppState::Config;
                                        app.preserve_data = true;
                                        app.show_filter = false;
                                        app.filter_focused = false;
                                    }
                                    KeyCode::Char('f') | KeyCode::Char('F') => {
                                        app.show_filter = true;
                                        app.filter_focused = true;
                                    }
                                    KeyCode::Char('p') => {
                                        app.pause_signal.store(true, Ordering::SeqCst);
                                        app.logs.push("Paused.".to_string());
                                    }
                                    KeyCode::Char('c') => {
                                        app.pause_signal.store(false, Ordering::SeqCst);
                                        app.logs.push("Resumed.".to_string());
                                    }
                                    KeyCode::Char('o') => {
                                        if let Some(i) = app.hit_list_state.selected() {
                                            let filtered = app.get_filtered_hits();
                                            if let Some(hit) = filtered.get(i) {
                                                open_in_terminal(&hit.url);
                                            }
                                        }
                                    }
                                    KeyCode::Char('b') => {
                                        if let Some(i) = app.hit_list_state.selected() {
                                            let filtered = app.get_filtered_hits();
                                            if let Some(hit) = filtered.get(i) {
                                                let _ = std::process::Command::new("open")
                                                    .arg(&hit.url)
                                                    .output();
                                            }
                                        }
                                    }
                                    KeyCode::Char('s')
                                        if key.modifiers.contains(KeyModifiers::CONTROL) =>
                                    {
                                        let filtered_hits = app.get_filtered_hits();
                                        if !filtered_hits.is_empty() {
                                            let urls: Vec<String> = app
                                                .url_input
                                                .lines()
                                                .iter()
                                                .flat_map(|s| s.split(';'))
                                                .map(|s| s.trim().to_string())
                                                .filter(|s| !s.is_empty())
                                                .collect();
                                            let depth = app
                                                .depth_input
                                                .lines()
                                                .get(0)
                                                .and_then(|s| s.parse().ok())
                                                .unwrap_or(2);

                                            let hits_to_save: Vec<PageSummary> =
                                                filtered_hits.into_iter().cloned().collect();
                                            let visited_set: HashSet<String> = app
                                                .visited
                                                .iter()
                                                .map(|r| r.key().clone())
                                                .collect();

                                            match storage::save_session(
                                                &hits_to_save,
                                                &visited_set,
                                                &urls,
                                                depth,
                                                app.mode,
                                            ) {
                                                Ok(filename) => app
                                                    .logs
                                                    .push(format!("Saved session to {}", filename)),
                                                Err(e) => {
                                                    app.logs.push(format!("Error saving: {}", e))
                                                }
                                            }
                                        } else {
                                            app.logs.push("No hits to save.".to_string());
                                        }
                                    }
                                    KeyCode::Down => {
                                        let filtered_len = app.get_filtered_hits().len();
                                        if filtered_len > 0 {
                                            let i = match app.hit_list_state.selected() {
                                                Some(i) => {
                                                    if i >= filtered_len.saturating_sub(1) {
                                                        0
                                                    } else {
                                                        i + 1
                                                    }
                                                }
                                                None => 0,
                                            };
                                            app.hit_list_state.select(Some(i));
                                        }
                                    }
                                    KeyCode::Up => {
                                        let filtered_len = app.get_filtered_hits().len();
                                        if filtered_len > 0 {
                                            let i = match app.hit_list_state.selected() {
                                                Some(i) => {
                                                    if i == 0 {
                                                        filtered_len.saturating_sub(1)
                                                    } else {
                                                        i - 1
                                                    }
                                                }
                                                None => 0,
                                            };
                                            app.hit_list_state.select(Some(i));
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn ui(f: &mut Frame, app: &mut App) {
    match app.state {
        AppState::Config => draw_config(f, app),
        AppState::Running | AppState::Done => draw_running(f, app),
    }
}

fn draw_config(f: &mut Frame, app: &mut App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .margin(2)
        .constraints(
            [
                Constraint::Length(3), // Title
                Constraint::Length(3), // URL
                Constraint::Length(3), // Depth
                Constraint::Length(3), // Mode
                Constraint::Min(1),    // Help
            ]
            .as_ref(),
        )
        .split(f.area());

    let title = Paragraph::new("Advance Web Spider")
        .style(
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )
        .alignment(ratatui::layout::Alignment::Center)
        .block(Block::default().borders(Borders::ALL));
    f.render_widget(title, chunks[0]);

    // URL Input
    app.url_input.set_style(Style::default());
    if let Focus::Url = app.focus {
        app.url_input.set_style(Style::default().fg(Color::Yellow));
        app.url_input.set_block(
            Block::default()
                .borders(Borders::ALL)
                .title("Start URL")
                .style(Style::default().fg(Color::Yellow)),
        );
    } else {
        app.url_input
            .set_block(Block::default().borders(Borders::ALL).title("Start URL"));
    }
    f.render_widget(&app.url_input, chunks[1]);

    // Depth Input
    app.depth_input.set_style(Style::default());
    if let Focus::Depth = app.focus {
        app.depth_input
            .set_style(Style::default().fg(Color::Yellow));
        app.depth_input.set_block(
            Block::default()
                .borders(Borders::ALL)
                .title("Max Depth")
                .style(Style::default().fg(Color::Yellow)),
        );
    } else {
        app.depth_input
            .set_block(Block::default().borders(Borders::ALL).title("Max Depth"));
    }
    f.render_widget(&app.depth_input, chunks[2]);

    // Mode Selection
    let mode_text = format!(" < {:?} > ", app.mode);
    let mode_style = if let Focus::Mode = app.focus {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default()
    };
    let mode_p = Paragraph::new(mode_text)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title("Mode")
                .style(mode_style),
        )
        .alignment(ratatui::layout::Alignment::Center);
    f.render_widget(mode_p, chunks[3]);

    // Help
    let help_text = "Tab: Next Field | Enter: Start Crawl | Q: Quit | Ctrl+s: Save Hits | r: Refine | F: Filter | Esc: Reset";
    let help = Paragraph::new(help_text)
        .style(Style::default().fg(Color::Gray))
        .alignment(ratatui::layout::Alignment::Center);
    f.render_widget(help, chunks[4]);
}

fn draw_running(f: &mut Frame, app: &mut App) {
    let constraints = if app.show_filter {
        vec![
            Constraint::Percentage(50), // Logs
            Constraint::Percentage(40), // Hits
            Constraint::Length(3),      // Filter Input
            Constraint::Length(1),      // Status Bar
        ]
    } else {
        vec![
            Constraint::Percentage(50), // Logs
            Constraint::Percentage(50), // Hits
            Constraint::Length(1),      // Status Bar
        ]
    };

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints(constraints)
        .split(f.area());

    // Logs
    let logs: Vec<ListItem> = app
        .logs
        .iter()
        .rev()
        .take(20)
        .map(|m| ListItem::new(Line::from(Span::raw(m))))
        .collect();
    let logs_list = List::new(logs)
        .block(Block::default().borders(Borders::ALL).title("Activity Log"))
        .direction(ratatui::widgets::ListDirection::BottomToTop);
    f.render_widget(logs_list, chunks[0]);

    // Filter Hits
    let filter_text = app
        .filter_input
        .lines()
        .get(0)
        .cloned()
        .unwrap_or_default()
        .to_lowercase();
    let filtered_hits: Vec<&PageSummary> = if filter_text.is_empty() {
        app.hits.iter().collect()
    } else {
        app.hits
            .iter()
            .filter(|h| {
                h.title.to_lowercase().contains(&filter_text)
                    || h.url.to_lowercase().contains(&filter_text)
                    || h.snippet.to_lowercase().contains(&filter_text)
            })
            .collect()
    };

    // Hits
    let hits: Vec<ListItem> = filtered_hits
        .iter()
        .map(|h| {
            let title = Line::from(vec![Span::styled(
                &h.title,
                Style::default()
                    .add_modifier(Modifier::BOLD)
                    .fg(Color::Green),
            )]);
            let url = Line::from(vec![Span::styled(&h.url, Style::default().fg(Color::Blue))]);
            let snippet = Line::from(Span::raw(&h.snippet));

            ListItem::new(vec![title, url, snippet, Line::from("")])
        })
        .collect();

    let hits_block = Block::default().borders(Borders::ALL).title(format!(
        "Hits ({}/{}) - Use Up/Down to scroll",
        filtered_hits.len(),
        app.hits.len()
    ));
    let hits_list = List::new(hits)
        .block(hits_block)
        .highlight_style(Style::default().add_modifier(Modifier::REVERSED));

    f.render_stateful_widget(hits_list, chunks[1], &mut app.hit_list_state);

    // Filter Input
    if app.show_filter {
        if app.filter_focused {
            app.filter_input
                .set_style(Style::default().fg(Color::Yellow));
            app.filter_input.set_block(
                Block::default()
                    .borders(Borders::ALL)
                    .title("Filter Hits")
                    .style(Style::default().fg(Color::Yellow)),
            );
        } else {
            app.filter_input.set_style(Style::default());
            app.filter_input
                .set_block(Block::default().borders(Borders::ALL).title("Filter Hits"));
        }
        f.render_widget(&app.filter_input, chunks[2]);
    }

    // Status Bar
    let paused = app.pause_signal.load(Ordering::SeqCst);
    let status_text = if app.filter_focused {
        "Enter: Apply Filter | Esc: Cancel"
    } else if paused {
        "PAUSED | c: Continue | q: Quit"
    } else {
        "Esc: Reset | r: Refine | f: Filter | p: Pause | o: Open (Links) | b: Open (Browser) | Ctrl+s: Save | q: Quit"
    };
    let status_bar = Paragraph::new(status_text)
        .style(
            Style::default()
                .fg(if paused { Color::Red } else { Color::Gray })
                .add_modifier(Modifier::REVERSED),
        )
        .alignment(ratatui::layout::Alignment::Center);

    let status_chunk_idx = if app.show_filter { 3 } else { 2 };
    f.render_widget(status_bar, chunks[status_chunk_idx]);
}
