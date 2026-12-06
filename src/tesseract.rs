//! A rotating **tesseract** — the four-dimensional hypercube — projected down to
//! the terminal's 2D plane.
//!
//! The 16 vertices and 32 edges of a unit tesseract are rotated in two of the six
//! 4D rotation planes (XW and YZ), then perspective-projected 4D → 3D → 2D. Each
//! edge is drawn as a line of glyphs whose character and weight encode depth, so
//! the near "face" reads bold and bright while the far face recedes into dim, sparse
//! marks — all in the terminal's own foreground colour, for a convincing sense of a
//! solid object turning in a dimension you can't quite see.

use ratatui::style::{Color, Modifier, Style};

use crate::config::Config;

/// Number of vertices of a tesseract (2^4) — a structural invariant of the 4D
/// hypercube, not a tunable parameter.
const VERTS: usize = 16;
/// Number of edges of a tesseract (4 · 2^3) — likewise structural.
const EDGES: usize = 32;

/// Terminal character cells are typically ~2× taller than wide. Multiplying the
/// projected y by this factor compensates so the shape looks square on screen.
const CELL_ASPECT: f64 = 0.5;

/// A single tesseract vertex after rotation and projection.
#[derive(Clone, Copy)]
struct Projected {
    /// Screen-space x in cells (already centred on the area).
    sx: f64,
    /// Screen-space y in cells (already centred on the area).
    sy: f64,
    /// Depth in [0, 1]; higher = closer to the viewer.
    depth: f64,
}

/// A rotating tesseract (4D hypercube) rendered as a depth-shaded wireframe.
pub struct Tesseract {
    width: u16,
    height: u16,
    time: f64,
    config: Config,
}

impl Tesseract {
    /// Create a tesseract sized to the given terminal dimensions.
    pub fn with_config(width: u16, height: u16, config: Config) -> Self {
        Self {
            width: width.max(1),
            height: height.max(1),
            time: 0.0,
            config,
        }
    }

    pub fn resize(&mut self, width: u16, height: u16) {
        self.width = width.max(1);
        self.height = height.max(1);
    }

    pub fn tick(&mut self) {
        self.time += 1.0;
    }

    /// The 32 edges of the tesseract as index pairs. Each vertex connects to its
    /// four neighbours (differing in exactly one coordinate); `i < j` avoids
    /// duplicates, yielding exactly 4 · 2^3 = 32 unique edges.
    fn edge_list() -> [(usize, usize); EDGES] {
        let mut e = [(0, 0); EDGES];
        let mut idx = 0;
        for i in 0..VERTS {
            for dim in 0..4usize {
                let j = i ^ (1 << dim);
                if i < j {
                    e[idx] = (i, j);
                    idx += 1;
                }
            }
        }
        debug_assert_eq!(idx, EDGES);
        e
    }

    /// Rotate all 16 vertices and perspective-project them to screen space.
    fn project(&self) -> [Projected; VERTS] {
        let a = self.time * self.config.speed_xw;
        let b = self.time * self.config.speed_yz;
        let (ca, sa) = (a.cos(), a.sin());
        let (cb, sb) = (b.cos(), b.sin());

        let cx = self.width as f64 / 2.0;
        let cy = self.height as f64 / 2.0;
        // Uniform scale from the smaller dimension to preserve a 1:1 aspect ratio.
        let scale = (self.width.min(self.height) as f64) * self.config.scale;

        let mut out = [Projected {
            sx: 0.0,
            sy: 0.0,
            depth: 0.0,
        }; VERTS];
        for (i, slot) in out.iter_mut().enumerate() {
            // Base vertex coordinates (±1 on each of the four axes).
            let x = if i & 1 == 0 { -1.0 } else { 1.0 };
            let y = if i & 2 == 0 { -1.0 } else { 1.0 };
            let z = if i & 4 == 0 { -1.0 } else { 1.0 };
            let w = if i & 8 == 0 { -1.0 } else { 1.0 };

            // Rotate in the XW plane, then the YZ plane.
            let x1 = x * ca - w * sa;
            let w1 = x * sa + w * ca;
            let y1 = y * cb - z * sb;
            let z1 = y * sb + z * cb;

            // Perspective project 4D → 3D (divide by distance from the 4D eye).
            let p4 = self.config.d4 - w1;
            let px = x1 / p4;
            let py = y1 / p4;
            let pz = z1 / p4;

            // Perspective project 3D → 2D (divide by distance from the 3D eye).
            let p3 = self.config.d3 - pz;
            let sx = cx + (px / p3) * scale;
            let sy = cy + (py / p3) * scale * CELL_ASPECT;

            // Depth: normalise w1 (≈ [-depth_range, depth_range]) into [0, 1].
            let depth = ((w1 / self.config.depth_range) + 1.0) / 2.0;

            *slot = Projected {
                sx,
                sy,
                depth: depth.clamp(0.0, 1.0),
            };
        }
        out
    }

    /// Pick a glyph for a given depth in [0, 1] — dense when near, sparse when far.
    fn glyph(&self, depth: f64) -> char {
        self.config
            .glyphs
            .iter()
            .find(|step| depth > step.min_depth)
            .map(|step| step.glyph)
            .unwrap_or(self.config.fallback_glyph)
    }

    /// Depth shading using the terminal's own foreground colour — no custom RGB, so it
    /// adapts to whatever theme the user has set. Near parts are bold (bright), far
    /// parts are dimmed; the glyph density (see [`Self::glyph`]) reinforces the cue.
    fn style(&self, depth: f64) -> Style {
        let modifier = if depth >= self.config.bold_threshold {
            Modifier::BOLD
        } else if depth <= self.config.dim_threshold {
            Modifier::DIM
        } else {
            Modifier::empty()
        };
        Style::default().add_modifier(modifier)
    }

    /// Draw the current tesseract into the frame buffer.
    pub fn render(&self, frame: &mut ratatui::Frame) {
        let area = frame.area();
        let buf = frame.buffer_mut();
        let ox = area.x;
        let oy = area.y;

        // Clear the whole area to a transparent background (terminal default).
        for y in 0..area.height {
            for x in 0..area.width {
                let cell = &mut buf[(ox + x, oy + y)];
                cell.set_char(' ');
                cell.set_fg(Color::Reset);
                cell.set_bg(Color::Reset);
            }
        }

        let verts = self.project();

        // Sort edges far → near so nearer segments overpaint farther ones.
        let mut edges: Vec<(f64, usize, usize)> = Self::edge_list()
            .iter()
            .map(|&(a, b)| ((verts[a].depth + verts[b].depth) * 0.5, a, b))
            .collect();
        edges.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap_or(std::cmp::Ordering::Equal));

        for &(_, a, b) in &edges {
            let (x0, y0) = (verts[a].sx.round() as i32, verts[a].sy.round() as i32);
            let (x1, y1) = (verts[b].sx.round() as i32, verts[b].sy.round() as i32);
            let (da, db) = (verts[a].depth, verts[b].depth);

            // Bresenham line with per-pixel depth interpolation.
            let dx = (x1 - x0).abs();
            let dy = -(y1 - y0).abs();
            let sx = if x0 < x1 { 1 } else { -1 };
            let sy = if y0 < y1 { 1 } else { -1 };
            let mut err = dx + dy;
            let total = dx.max(dy);
            let (mut x, mut y) = (x0, y0);
            let mut step = 0i32;

            loop {
                let t = if total == 0 {
                    0.0
                } else {
                    (step as f64) / (total as f64)
                };
                let d = da + (db - da) * t;
                if (0..area.width as i32).contains(&x) && (0..area.height as i32).contains(&y) {
                    let cell = &mut buf[(ox + x as u16, oy + y as u16)];
                    cell.set_char(self.glyph(d));
                    cell.set_style(self.style(d));
                }
                if x == x1 && y == y1 {
                    break;
                }
                let e2 = 2 * err;
                if e2 >= dy {
                    err += dy;
                    x += sx;
                }
                if e2 <= dx {
                    err += dx;
                    y += sy;
                }
                step += 1;
            }
        }

        // Vertex dots on top for a solid, connected look.
        for v in &verts {
            let x = v.sx.round() as i32;
            let y = v.sy.round() as i32;
            if (0..area.width as i32).contains(&x) && (0..area.height as i32).contains(&y) {
                let cell = &mut buf[(ox + x as u16, oy + y as u16)];
                cell.set_char('@');
                cell.set_style(self.style(v.depth));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tesseract_projects_finite_points() {
        let mut t = Tesseract::with_config(80, 24, Config::default());
        for _ in 0..10 {
            t.tick();
        }
        for v in t.project() {
            assert!(v.sx.is_finite());
            assert!(v.sy.is_finite());
            assert!((0.0..=1.0).contains(&v.depth));
        }
    }

    #[test]
    fn tesseract_rotates_over_time() {
        let mut t = Tesseract::with_config(80, 24, Config::default());
        let before = t.project();
        for _ in 0..30 {
            t.tick();
        }
        let after = t.project();
        let moved = before
            .iter()
            .zip(after.iter())
            .any(|(a, b)| (a.sx - b.sx).abs() > 1e-6 || (a.sy - b.sy).abs() > 1e-6);
        assert!(moved, "tesseract should rotate over time");
    }

    #[test]
    fn tesseract_has_32_unique_edges() {
        let edges = Tesseract::edge_list();
        assert_eq!(edges.len(), EDGES);
        let mut set: Vec<(usize, usize)> = edges.to_vec();
        set.sort();
        set.dedup();
        assert_eq!(set.len(), EDGES, "edges should be unique");
    }

    #[test]
    fn tesseract_resizes() {
        let mut t = Tesseract::with_config(80, 24, Config::default());
        t.resize(120, 40);
        assert_eq!(t.width, 120);
        assert_eq!(t.height, 40);
        t.tick(); // must not panic
    }

    #[test]
    fn tesseract_degenerate_one_by_one() {
        let mut t = Tesseract::with_config(1, 1, Config::default());
        for _ in 0..20 {
            t.tick();
        }
        for v in t.project() {
            assert!(v.sx.is_finite());
            assert!(v.sy.is_finite());
        }
    }
}
