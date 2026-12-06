//! Generic 4D polytope renderer: rotates vertices in two 4D planes (XW, YZ),
//! perspective-projects 4D → 3D → 2D, and draws a depth-shaded wireframe.
//!
//! The shape data (vertices + edges) comes from [`crate::shape::Shape`], so this
//! module is agnostic to which polytope is being rendered.

use ratatui::style::{Color, Modifier, Style};

use crate::config::Config;
use crate::shape::Shape;

/// Terminal character cells are typically ~2× taller than wide. Multiplying the
/// projected y by this factor compensates so shapes look square on screen.
const CELL_ASPECT: f64 = 0.5;

/// A single vertex after rotation and projection into screen space.
#[derive(Clone, Copy)]
struct Projected {
    /// Screen-space x in cells (already centred on the area).
    sx: f64,
    /// Screen-space y in cells (already centred on the area).
    sy: f64,
    /// Depth in [0, 1]; higher = closer to the viewer.
    depth: f64,
}

/// A rotating 4D polytope rendered as a depth-shaded wireframe.
pub struct Polytope {
    width: u16,
    height: u16,
    time: f64,
    config: Config,
    shape: Shape,
}

impl Polytope {
    /// Create a renderer for the given shape, sized to the terminal.
    pub fn new(width: u16, height: u16, config: Config, shape: Shape) -> Self {
        Self {
            width: width.max(1),
            height: height.max(1),
            time: 0.0,
            config,
            shape,
        }
    }

    /// Update the terminal dimensions (called on resize events).
    pub fn resize(&mut self, width: u16, height: u16) {
        self.width = width.max(1);
        self.height = height.max(1);
    }

    /// Switch to a different shape, resetting the rotation clock.
    pub fn set_shape(&mut self, shape: Shape) {
        self.shape = shape;
        self.time = 0.0;
    }

    /// The display name of the current shape.
    pub fn shape_name(&self) -> &'static str {
        self.shape.name
    }

    /// Advance the animation by one frame.
    pub fn tick(&mut self) {
        self.time += 1.0;
    }

    /// Rotate all vertices in the XW and YZ planes, then perspective-project
    /// 4D → 3D → 2D into screen coordinates.
    fn project(&self) -> Vec<Projected> {
        let a = self.time * self.config.speed_xw;
        let b = self.time * self.config.speed_yz;
        let (ca, sa) = (a.cos(), a.sin());
        let (cb, sb) = (b.cos(), b.sin());

        let cx = self.width as f64 / 2.0;
        let cy = self.height as f64 / 2.0;
        // Uniform scale from the smaller dimension; normalised by the shape's
        // circumradius so all shapes appear roughly the same size on screen.
        let base_scale = (self.width.min(self.height) as f64) * self.config.scale;
        let scale = base_scale * (2.0 / self.shape.radius);

        self.shape
            .vertices
            .iter()
            .map(|&[x, y, z, w]| {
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

                // Depth: normalise w1 into [0, 1].
                let depth = ((w1 / self.shape.depth_range) + 1.0) / 2.0;

                Projected {
                    sx,
                    sy,
                    depth: depth.clamp(0.0, 1.0),
                }
            })
            .collect()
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

    /// Depth shading using the terminal's own foreground colour. Near parts are
    /// bold (bright), far parts are dimmed; glyph density reinforces the cue.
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

    /// Draw the current polytope into the frame buffer.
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
        let mut edges: Vec<(f64, usize, usize)> = self
            .shape
            .edges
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
    use crate::shape::Shape;

    #[test]
    fn all_shapes_project_finite_points() {
        for shape in Shape::all() {
            let mut p = Polytope::new(80, 24, Config::default(), shape);
            for _ in 0..10 {
                p.tick();
            }
            for v in p.project() {
                assert!(v.sx.is_finite(), "{}: sx not finite", p.shape_name());
                assert!(v.sy.is_finite(), "{}: sy not finite", p.shape_name());
                assert!(
                    (0.0..=1.0).contains(&v.depth),
                    "{}: depth out of range",
                    p.shape_name()
                );
            }
        }
    }

    #[test]
    fn all_shapes_rotate_over_time() {
        for shape in Shape::all() {
            let mut p = Polytope::new(80, 24, Config::default(), shape);
            let before = p.project();
            for _ in 0..30 {
                p.tick();
            }
            let after = p.project();
            let moved = before
                .iter()
                .zip(&after)
                .any(|(a, b)| (a.sx - b.sx).abs() > 1e-6 || (a.sy - b.sy).abs() > 1e-6);
            assert!(moved, "{} should rotate over time", p.shape_name());
        }
    }

    #[test]
    fn set_shape_resets_time() {
        let mut p = Polytope::new(80, 24, Config::default(), Shape::tesseract());
        for _ in 0..50 {
            p.tick();
        }
        p.set_shape(Shape::five_cell());
        assert_eq!(p.shape_name(), "5-Cell");
        // After reset, projection should still be valid.
        let verts = p.project();
        assert!(!verts.is_empty());
    }

    #[test]
    fn degenerate_one_by_one() {
        let mut p = Polytope::new(1, 1, Config::default(), Shape::twenty_four_cell());
        for _ in 0..20 {
            p.tick();
        }
        for v in p.project() {
            assert!(v.sx.is_finite());
            assert!(v.sy.is_finite());
        }
    }

    #[test]
    fn resize_does_not_panic() {
        let mut p = Polytope::new(80, 24, Config::default(), Shape::sixteen_cell());
        p.resize(120, 40);
        assert_eq!(p.width, 120);
        assert_eq!(p.height, 40);
        p.tick(); // must not panic
    }
}
