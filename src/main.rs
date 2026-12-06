//! A rotating **tesseract** (4D hypercube) rendered in the terminal with ratatui.
//!
//! Controls:
//!   * `q` or `Esc` — quit
//!   * Resize the terminal window to re-fit the projection

mod color;
mod tesseract;

use std::io;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    self, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;

use tesseract::Tesseract;

/// Target frame interval (~30 FPS).
const FRAME_INTERVAL: Duration = Duration::from_millis(33);

fn run(terminal: &mut Terminal<CrosstermBackend<io::Stdout>>) -> io::Result<()> {
    let (width, height) = terminal.size()?.into();
    let mut tesseract = Tesseract::new(width, height);

    // Pre-roll a few frames so the shape is mid-rotation on first paint.
    for _ in 0..15 {
        tesseract.tick();
    }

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

        // Throttle to ~30 FPS.
        let elapsed = last_frame.elapsed();
        if elapsed < FRAME_INTERVAL {
            std::thread::sleep(FRAME_INTERVAL - elapsed);
            continue;
        }
        last_frame = Instant::now();

        tesseract.tick();
        terminal.draw(|frame| tesseract.render(frame))?;
    }

    Ok(())
}

fn main() -> io::Result<()> {
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    terminal::enable_raw_mode()?;

    let backend = CrosstermBackend::new(stdout);
    let mut term = Terminal::new(backend)?;

    let result = run(&mut term);

    // Restore the terminal.
    terminal::disable_raw_mode()?;
    execute!(term.backend_mut(), LeaveAlternateScreen)?;
    term.show_cursor()?;

    result
}
