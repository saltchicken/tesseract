//! Generic 4D polytope renderer: rotates vertices in any of the six 4D planes,
//! perspective-projects 4D → 3D → 2D, and draws a depth-shaded wireframe.
//!
//! The shape data (vertices + edges) comes from [`crate::shape::Shape`], so this
//! module is agnostic to which polytope is being rendered.

use rand::Rng;
use ratatui::style::{Color, Modifier, Style};

use crate::config::Config;
use crate::shape::Shape;

/// Terminal character cells are typically ~2× taller than wide. Multiplying the
/// projected y by this factor compensates so shapes look square on screen.
const CELL_ASPECT: f64 = 0.5;

/// Fixed indices for the six 4D rotation planes. The order is shared by the
/// `angles`, `baseline`, and `held` arrays on [`Polytope`].
pub const PLANE_XY: usize = 0;
pub const PLANE_XZ: usize = 1;
pub const PLANE_XW: usize = 2;
pub const PLANE_YZ: usize = 3;
pub const PLANE_YW: usize = 4;
pub const PLANE_ZW: usize = 5;

/// Minimum positive distance from a perspective eye plane before clipping a vertex.
const MIN_EYE_DIST: f64 = 1e-3;

/// A single vertex after rotation and projection into screen space.
#[derive(Clone, Copy)]
struct Projected {
    /// Screen-space x in cells (already centred on the area).
    sx: f64,
    /// Screen-space y in cells (already centred on the area).
    sy: f64,
    /// Depth in [0, 1]; higher = closer to the viewer.
    depth: f64,
    /// True when the vertex is strictly in front of both perspective eye planes.
    valid: bool,
}

/// Clip a 2D line segment with endpoint depths to `[xmin, xmax] × [ymin, ymax]`
/// using Liang–Barsky clipping so off-screen segments never saturate `i32` casts
/// or run unbounded Bresenham loops.
#[allow(clippy::too_many_arguments)]
fn clip_segment(
    x0: f64,
    y0: f64,
    d0: f64,
    x1: f64,
    y1: f64,
    d1: f64,
    xmin: f64,
    ymin: f64,
    xmax: f64,
    ymax: f64,
) -> Option<(f64, f64, f64, f64, f64, f64)> {
    if !x0.is_finite() || !y0.is_finite() || !x1.is_finite() || !y1.is_finite() {
        return None;
    }

    let dx = x1 - x0;
    let dy = y1 - y0;
    let mut t0 = 0.0f64;
    let mut t1 = 1.0f64;

    let edges = [
        (-dx, x0 - xmin),
        (dx, xmax - x0),
        (-dy, y0 - ymin),
        (dy, ymax - y0),
    ];

    for (p, q) in edges {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                if r > t1 {
                    return None;
                }
                if r > t0 {
                    t0 = r;
                }
            } else {
                if r < t0 {
                    return None;
                }
                if r < t1 {
                    t1 = r;
                }
            }
        }
    }

    let dd = d1 - d0;
    Some((
        x0 + t0 * dx,
        y0 + t0 * dy,
        d0 + t0 * dd,
        x0 + t1 * dx,
        y0 + t1 * dy,
        d0 + t1 * dd,
    ))
}

/// A rotating 4D polytope rendered as a depth-shaded wireframe.
pub struct Polytope {
    width: u16,
    height: u16,
    /// Current rotation angle (radians) in each of the six 4D planes, in the
    /// fixed order [`PLANE_XY`], [`PLANE_XZ`], [`PLANE_XW`], [`PLANE_YZ`],
    /// [`PLANE_YW`], [`PLANE_ZW`].
    angles: [f64; 6],
    /// Baseline angular velocity (radians/second) per plane; XW and YZ come from
    /// config, the rest are 0.
    baseline: [f64; 6],
    /// Net interactive direction per plane in {-1, 0, 1}, driven by held keys.
    held: [i8; 6],
    config: Config,
    shape: Shape,
}

impl Polytope {
    /// Create a renderer for the given shape, sized to the terminal.
    pub fn new(width: u16, height: u16, config: Config, shape: Shape) -> Self {
        let mut baseline = [0.0f64; 6];
        baseline[PLANE_XW] = config.speed_xw;
        baseline[PLANE_YZ] = config.speed_yz;
        Self {
            width: width.max(1),
            height: height.max(1),
            angles: [0.0; 6],
            baseline,
            held: [0; 6],
            config,
            shape,
        }
    }

    /// Update the terminal dimensions (called on resize events).
    pub fn resize(&mut self, width: u16, height: u16) {
        self.width = width.max(1);
        self.height = height.max(1);
    }

    /// Switch to a different shape, resetting the rotation angles.
    pub fn set_shape(&mut self, shape: Shape) {
        self.shape = shape;
        self.angles = [0.0; 6];
    }

    /// The display name of the current shape.
    pub fn shape_name(&self) -> &'static str {
        self.shape.name
    }

    /// Randomize the rotation direction across all six planes. Each plane gets a
    /// random sign (+1 or −1), producing a unique tumble direction in 4D space.
    /// Call this when the user presses the tumble key.
    pub fn randomize_held(&mut self) {
        let mut rng = rand::rng();
        for i in 0..6 {
            self.held[i] = if rng.random_bool(0.5) { 1 } else { -1 };
        }
    }

    /// Clear all interactive rotation directions (e.g. when the tumble key is
    /// released). The baseline auto-rotation is unaffected.
    pub fn clear_held(&mut self) {
        self.held = [0; 6];
    }

    /// Reset the rotation to its initial state (angles zeroed, held cleared).
    /// The baseline auto-rotation will naturally rebuild from zero.
    pub fn reset(&mut self) {
        self.angles = [0.0; 6];
        self.held = [0; 6];
    }

    /// Advance the animation by `dt` seconds. Each plane's angle grows by its
    /// baseline velocity plus any held-key contribution, scaled by `dt` and by
    /// the global `speed_scale` multiplier.
    pub fn tick(&mut self, dt: f64) {
        let scale = self.config.speed_scale;
        for i in 0..6 {
            let v = (self.baseline[i] + self.held[i] as f64 * self.config.interactive_speed) * scale;
            self.angles[i] += v * dt;
        }
    }

    /// Rotate a 4D point in the plane spanned by axes `i` and `j` using
    /// precomputed `(cos, sin)` values.
    fn apply_rotation(v: &mut [f64; 4], i: usize, j: usize, cs: (f64, f64)) {
        let (c, s) = cs;
        let (vi, vj) = (v[i], v[j]);
        v[i] = vi * c - vj * s;
        v[j] = vi * s + vj * c;
    }

    /// Rotate a vertex through all six planes (in fixed order), then
    /// perspective-project 4D → 3D → 2D into screen coordinates.
    fn project_vertex(
        &self,
        v: [f64; 4],
        trig: &[(f64, f64); 6],
        cx: f64,
        cy: f64,
        scale: f64,
    ) -> Projected {
        let mut p = v;
        Self::apply_rotation(&mut p, 0, 1, trig[PLANE_XY]);
        Self::apply_rotation(&mut p, 0, 2, trig[PLANE_XZ]);
        Self::apply_rotation(&mut p, 0, 3, trig[PLANE_XW]);
        Self::apply_rotation(&mut p, 1, 2, trig[PLANE_YZ]);
        Self::apply_rotation(&mut p, 1, 3, trig[PLANE_YW]);
        Self::apply_rotation(&mut p, 2, 3, trig[PLANE_ZW]);

        let [x1, y1, z1, w1] = p;

        // Depth: the w-coordinate IS the 4D depth axis. Normalise by the shape's
        // actual max |w| (not the circumradius) so the full [0,1] range is used.
        let depth = ((w1 / self.shape.max_w + 1.0) / 2.0).clamp(0.0, 1.0);

        // Perspective project 4D → 3D (divide by distance from the 4D eye).
        let p4 = self.config.d4 - w1;
        if p4 <= MIN_EYE_DIST {
            return Projected {
                sx: cx,
                sy: cy,
                depth,
                valid: false,
            };
        }
        let px = x1 / p4;
        let py = y1 / p4;
        let pz = z1 / p4;

        // Perspective project 3D → 2D (divide by distance from the 3D eye).
        let p3 = self.config.d3 - pz;
        if p3 <= MIN_EYE_DIST {
            return Projected {
                sx: cx,
                sy: cy,
                depth,
                valid: false,
            };
        }
        let sx = cx + (px / p3) * scale;
        let sy = cy + (py / p3) * scale * CELL_ASPECT;

        Projected {
            sx,
            sy,
            depth,
            valid: sx.is_finite() && sy.is_finite(),
        }
    }

    /// Rotate all vertices and perspective-project 4D → 3D → 2D into screen
    /// coordinates.
    fn project(&self) -> Vec<Projected> {
        let cx = self.width as f64 / 2.0;
        let cy = self.height as f64 / 2.0;
        // Uniform scale from the smaller dimension; normalised by the shape's
        // circumradius so all shapes appear roughly the same size on screen.
        let base_scale = (self.width.min(self.height) as f64) * self.config.scale;
        let scale = base_scale * (2.0 / self.shape.radius);
        let trig = std::array::from_fn(|i| (self.angles[i].cos(), self.angles[i].sin()));

        self.shape
            .vertices
            .iter()
            .map(|&v| self.project_vertex(v, &trig, cx, cy, scale))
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
        if area.width == 0 || area.height == 0 {
            return;
        }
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
        let xmin = -0.5;
        let ymin = -0.5;
        let xmax = area.width as f64 - 0.5;
        let ymax = area.height as f64 - 0.5;

        // Sort visible edges far → near so nearer segments overpaint farther ones.
        let mut edges: Vec<(f64, usize, usize)> = self
            .shape
            .edges
            .iter()
            .filter(|&&(a, b)| verts[a].valid && verts[b].valid)
            .map(|&(a, b)| ((verts[a].depth + verts[b].depth) * 0.5, a, b))
            .collect();
        edges.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap_or(std::cmp::Ordering::Equal));

        for &(_, a, b) in &edges {
            let Some((cx0, cy0, da, cx1, cy1, db)) = clip_segment(
                verts[a].sx,
                verts[a].sy,
                verts[a].depth,
                verts[b].sx,
                verts[b].sy,
                verts[b].depth,
                xmin,
                ymin,
                xmax,
                ymax,
            ) else {
                continue;
            };

            let (x0, y0) = (cx0.round() as i32, cy0.round() as i32);
            let (x1, y1) = (cx1.round() as i32, cy1.round() as i32);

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
            if !v.valid {
                continue;
            }
            if v.sx < xmin || v.sx > xmax || v.sy < ymin || v.sy > ymax {
                continue;
            }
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
                p.tick(1.0 / 30.0);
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
                p.tick(1.0 / 30.0);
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
    fn set_shape_resets_rotation() {
        let mut p = Polytope::new(80, 24, Config::default(), Shape::tesseract());
        for _ in 0..50 {
            p.tick(1.0 / 30.0);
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
            p.tick(1.0 / 30.0);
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
        p.tick(1.0 / 30.0); // must not panic
    }

    #[test]
    fn each_plane_rotates_the_shape() {
        let base = Polytope::new(80, 24, Config::default(), Shape::tesseract());
        let before = base.project();
        for plane in 0..6usize {
            let mut p = Polytope::new(80, 24, Config::default(), Shape::tesseract());
            p.angles[plane] = 0.5;
            let after = p.project();
            let moved = before
                .iter()
                .zip(&after)
                .any(|(a, b)| (a.sx - b.sx).abs() > 1e-6 || (a.sy - b.sy).abs() > 1e-6);
            assert!(moved, "plane {plane} should rotate the shape");
        }
    }

    #[test]
    fn randomize_and_clear_held() {
        let mut p = Polytope::new(80, 24, Config::default(), Shape::tesseract());
        p.randomize_held();
        // Every plane should have a non-zero direction.
        for i in 0..6 {
            assert!(
                p.held[i] == 1 || p.held[i] == -1,
                "plane {i} should be ±1 after randomize"
            );
        }
        p.clear_held();
        for i in 0..6 {
            assert_eq!(p.held[i], 0, "plane {i} should be 0 after clear");
        }
    }

    #[test]
    fn depth_has_spread_under_full_rotation() {
        for shape in Shape::all() {
            let mut p = Polytope::new(80, 24, Config::default(), shape);
            // Drive every plane interactively to exercise the full rotation group.
            p.held = [1; 6];
            for _ in 0..37 {
                p.tick(0.1);
            }
            let depths: Vec<f64> = p.project().iter().map(|v| v.depth).collect();
            let min = depths.iter().cloned().fold(f64::INFINITY, f64::min);
            let max = depths.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
            assert!(
                (0.0..=1.0).contains(&min) && (0.0..=1.0).contains(&max),
                "{}: depth out of [0,1] (min {} max {})",
                p.shape_name(),
                min,
                max
            );
            assert!(
                max - min > 0.1,
                "{}: depth should have spread (min {} max {})",
                p.shape_name(),
                min,
                max
            );
        }
    }
}
