//! A rotating **4D polytope** rendered in the terminal with ratatui.
//!
//! Ships with eleven shapes: Tesseract, 5-Cell, 16-Cell, 24-Cell, 600-Cell,
//! 120-Cell, plus the Tetrahedron/Octahedron/Icosahedron/Dodecahedron prisms
//! and the Truncated Tesseract.
//!
//! Controls:
//!   * `q` or `Esc` — quit
//!   * `n` — cycle to the next shape
//!   * Hold `Space` to tumble in a random 4D direction (release to stop)
//!   * `r` — reset rotation to the initial state
//!   * `c` — toggle clipping: "fixed" (eye-plane-safe, clipped) ↔ "effect"
//!     (dramatic perspective fly-through + unclipped sweeping lines)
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
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::Paragraph;

use config::Config;
use renderer::Polytope;
use shape::Shape;

fn run(terminal: &mut Terminal<CrosstermBackend<io::Stdout>>, config: Config) -> io::Result<()> {
    let (width, height) = terminal.size()?.into();

    // Load initial shape from config (falls back to the first shape).
    let shapes = Shape::all();
    let initial_shape = Shape::by_name(&config.shape).unwrap_or_else(|| shapes[0].clone());
    let mut shape_idx = shapes
        .iter()
        .position(|s| s.name == initial_shape.name)
        .unwrap_or(0);
    let mut polytope = Polytope::new(width, height, config.clone(), initial_shape);

    // Pre-roll so the shape is mid-rotation on first paint (advance by the
    // configured number of frames worth of time).
    let preroll_dt = config.preroll_frames as f64 * config.frame_interval_ms as f64 / 1000.0;
    polytope.tick(preroll_dt);

    let frame_interval = Duration::from_millis(config.frame_interval_ms);
    let mut last_frame = Instant::now();

    'render: loop {
        // Drain any pending input events (non-blocking).
        while event::poll(Duration::ZERO)? {
            match event::read()? {
                Event::Key(key) => match key.kind {
                    KeyEventKind::Press => match key.code {
                        KeyCode::Char('q') | KeyCode::Esc => break 'render,
                        KeyCode::Char('n') => {
                            shape_idx = (shape_idx + 1) % shapes.len();
                            polytope.set_shape(shapes[shape_idx].clone());
                        }
                        KeyCode::Char(' ') => {
                            polytope.randomize_held();
                        }
                        KeyCode::Char('r') => {
                            polytope.reset();
                        }
                        KeyCode::Char('c') => {
                            polytope.toggle_clip();
                        }
                        _ => {}
                    },
                    KeyEventKind::Release if key.code == KeyCode::Char(' ') => {
                        polytope.clear_held();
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
        // Advance by the real elapsed time (clamped so a stall doesn't cause a
        // big visual jump), making the animation frame-rate independent.
        let dt = last_frame.elapsed().as_secs_f64().min(0.25);
        last_frame = Instant::now();

        polytope.tick(dt);
        terminal.draw(|frame| {
            // Draw the wireframe.
            polytope.render(frame);

            // HUD: shape name + controls in a dim line at the top.
            let area = frame.area();
            if area.height > 0 {
                let hud = format!(
                    " {}  [n]ext  [r]eset  [c]lip:{}  [q]uit  hold [space] to tumble ",
                    polytope.shape_name(),
                    if polytope.clip_enabled() { "on" } else { "off" }
                );
                let para = Paragraph::new(hud).style(Style::default().add_modifier(Modifier::DIM));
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
