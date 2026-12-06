//! A rotating **4D polytope** rendered in the terminal with ratatui.
//!
//! Ships with four shapes: Tesseract, 5-Cell, 16-Cell, and 24-Cell.
//!
//! Controls:
//!   * `q` or `Esc` — quit
//!   * `n` — cycle to the next shape
//!   * Resize the terminal window to re-fit the projection
//!
//! Configuration:
//!   * `./tesseract.toml` (committed to this repo) tunes rotation speed, scale, glyph
//!     depth mapping, frame rate, and initial shape — see `src/config.rs` for every
//!     option. An optional `$TESSERACT_CONFIG` env var or
//!     `~/.config/tesseract/config.toml` can override it.

mod config;
mod renderer;
mod shape;

use std::io;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{self, EnterAlternateScreen, LeaveAlternateScreen};
use ratatui::backend::CrosstermBackend;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::Paragraph;
use ratatui::Terminal;

use config::Config;
use renderer::Polytope;
use shape::Shape;

fn run(terminal: &mut Terminal<CrosstermBackend<io::Stdout>>, config: Config) -> io::Result<()> {
    let (width, height) = terminal.size()?.into();

    // Load initial shape from config (falls back to tesseract).
    let shapes = Shape::all();
    let initial_idx = shapes
        .iter()
        .position(|s| s.name.eq_ignore_ascii_case(&config.shape))
        .unwrap_or(0);
    let mut shape_idx = initial_idx;
    let mut polytope = Polytope::new(width, height, config.clone(), shapes[shape_idx].clone());

    // Pre-roll a few frames so the shape is mid-rotation on first paint.
    for _ in 0..config.preroll_frames {
        polytope.tick();
    }

    let frame_interval = Duration::from_millis(config.frame_interval_ms);
    let mut last_frame = Instant::now();

    loop {
        // Poll for input (non-blocking).
        if event::poll(Duration::ZERO)? {
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => match key.code {
                    KeyCode::Char('q') | KeyCode::Esc => break,
                    KeyCode::Char('n') => {
                        shape_idx = (shape_idx + 1) % shapes.len();
                        polytope.set_shape(shapes[shape_idx].clone());
                    }
                    _ => {}
                },
                Event::Resize(w, h) => {
                    polytope.resize(w, h);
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

        polytope.tick();
        terminal.draw(|frame| {
            // Draw the wireframe.
            polytope.render(frame);

            // HUD: shape name + controls in a dim line at the top.
            let area = frame.area();
            if area.height > 0 {
                let hud = format!(
                    " {}  [n]ext  [q]uit ",
                    polytope.shape_name()
                );
                let para = Paragraph::new(hud).style(
                    Style::default().add_modifier(Modifier::DIM),
                );
                frame.render_widget(
                    para,
                    ratatui::layout::Rect::new(area.x, area.y, area.width, 1),
                );
            }
        })?;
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
