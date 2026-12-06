//! A rotating **tesseract** (4D hypercube) rendered in the terminal with ratatui.
//!
//! Controls:
//!   * `q` or `Esc` — quit
//!   * Resize the terminal window to re-fit the projection
//!
//! Configuration:
//!   * `./tesseract.toml` (committed to this repo) tunes rotation speed, scale, glyph
//!     depth mapping, and frame rate — see `src/config.rs` for every option. An
//!     optional `$TESSERACT_CONFIG` env var or `~/.config/tesseract/config.toml` can
//!     override it.

mod config;
mod tesseract;

use std::io;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{self, EnterAlternateScreen, LeaveAlternateScreen};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;

use config::Config;
use tesseract::Tesseract;

fn run(terminal: &mut Terminal<CrosstermBackend<io::Stdout>>, config: Config) -> io::Result<()> {
    let (width, height) = terminal.size()?.into();
    let mut tesseract = Tesseract::with_config(width, height, config.clone());

    // Pre-roll a few frames so the shape is mid-rotation on first paint.
    for _ in 0..config.preroll_frames {
        tesseract.tick();
    }

    let frame_interval = Duration::from_millis(config.frame_interval_ms);
    let mut last_frame = Instant::now();

    loop {
        // Poll for input (non-blocking).
        if event::poll(Duration::ZERO)? {
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => match key.code {
                    KeyCode::Char('q') | KeyCode::Esc => break,
                    _ => {}
                },
                Event::Resize(w, h) => {
                    tesseract.resize(w, h);
                }
                _ => {}
            }
        }

        // Throttle to the configured frame interval.
        let elapsed = last_frame.elapsed();
        if elapsed < frame_interval {
            std::thread::sleep(frame_interval - elapsed);
            continue;
        }
        last_frame = Instant::now();

        tesseract.tick();
        terminal.draw(|frame| tesseract.render(frame))?;
    }

    Ok(())
}

fn main() -> io::Result<()> {
    // Load config before touching the terminal so any warning is visible first.
    let config = Config::load();

    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    terminal::enable_raw_mode()?;

    let backend = CrosstermBackend::new(stdout);
    let mut term = Terminal::new(backend)?;

    let result = run(&mut term, config);

    // Restore the terminal.
    terminal::disable_raw_mode()?;
    execute!(term.backend_mut(), LeaveAlternateScreen)?;
    term.show_cursor()?;

    result
}
