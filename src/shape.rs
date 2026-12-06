//! 4D polytope definitions: vertex and edge data for various regular polytopes.
//!
//! Each shape is defined by its 4D vertex coordinates and an explicit edge list.
//! The renderer rotates vertices in two 4D planes (XW, YZ) and perspective-projects
//! them down to the terminal's 2D plane — see [`crate::renderer`].

/// A 4D polytope defined by its vertices and edges.
#[derive(Debug, Clone)]
pub struct Shape {
    /// Display name (used in the HUD and config lookup).
    pub name: &'static str,
    /// Vertex coordinates in 4D space: `[x, y, z, w]`.
    pub vertices: Vec<[f64; 4]>,
    /// Edge index pairs `(i, j)` meaning vertex `i` is connected to vertex `j`.
    pub edges: Vec<(usize, usize)>,
    /// Circumradius (distance from origin to a vertex); used for auto-scaling so
    /// all shapes appear roughly the same size on screen.
    pub radius: f64,
    /// Maximum |w| after rotation; used to normalise depth into [0, 1].
    pub depth_range: f64,
}

impl Shape {
    /// All available shapes, in cycle order (press `n` to advance).
    pub fn all() -> Vec<Shape> {
        vec![
            Self::tesseract(),
            Self::five_cell(),
            Self::sixteen_cell(),
            Self::twenty_four_cell(),
        ]
    }

    /// Look up a shape by name (case-insensitive). Returns `None` if not found.
    pub fn by_name(name: &str) -> Option<Shape> {
        Self::all()
            .into_iter()
            .find(|s| s.name.eq_ignore_ascii_case(name))
    }

    // ─── Tesseract (4D hypercube) ──────────────────────────────────────────────

    /// 16 vertices, 32 edges. The classic 4D cube: all sign combinations of (±1,±1,±1,±1).
    pub fn tesseract() -> Self {
        let mut vertices = Vec::with_capacity(16);
        for i in 0..16u32 {
            vertices.push([
                if i & 1 == 0 { -1.0 } else { 1.0 },
                if i & 2 == 0 { -1.0 } else { 1.0 },
                if i & 4 == 0 { -1.0 } else { 1.0 },
                if i & 8 == 0 { -1.0 } else { 1.0 },
            ]);
        }
        let mut edges = Vec::with_capacity(32);
        for i in 0..16usize {
            for dim in 0..4 {
                let j = i ^ (1 << dim);
                if i < j {
                    edges.push((i, j));
                }
            }
        }
        Self {
            name: "Tesseract",
            vertices,
            edges,
            radius: 2.0,
            depth_range: std::f64::consts::SQRT_2,
        }
    }

    // ─── 5-cell (4-simplex) ────────────────────────────────────────────────────

    /// 5 vertices, 10 edges. The 4D analogue of a tetrahedron: the origin plus
    /// unit vectors on each axis. Every pair of vertices is connected.
    pub fn five_cell() -> Self {
        let vertices = vec![
            [0.0, 0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let mut edges = Vec::with_capacity(10);
        for i in 0..5 {
            for j in (i + 1)..5 {
                edges.push((i, j));
            }
        }
        Self {
            name: "5-Cell",
            vertices,
            edges,
            radius: 1.0,
            depth_range: 1.0,
        }
    }

    // ─── 16-cell (4D cross-polytope) ──────────────────────────────────────────

    /// 8 vertices, 24 edges. The dual of the tesseract: unit vectors on each axis
    /// (positive and negative). All pairs are connected except antipodal ones.
    pub fn sixteen_cell() -> Self {
        let vertices = vec![
            [1.0, 0.0, 0.0, 0.0],
            [-1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, -1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, -1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
            [0.0, 0.0, 0.0, -1.0],
        ];
        // All pairs except antipodal (vertex i is antipodal to vertex i ^ 7).
        let mut edges = Vec::with_capacity(24);
        for i in 0..8 {
            for j in (i + 1)..8 {
                if j != i ^ 7 {
                    edges.push((i, j));
                }
            }
        }
        Self {
            name: "16-Cell",
            vertices,
            edges,
            radius: 1.0,
            depth_range: 1.0,
        }
    }

    // ─── 24-cell (self-dual) ──────────────────────────────────────────────────

    /// 24 vertices, 96 edges. The self-dual 4D polytope with no 3D analogue.
    /// Vertices are all permutations of (±1, ±1, 0, 0). Two vertices are adjacent
    /// iff their dot product equals 1.
    pub fn twenty_four_cell() -> Self {
        // Generate all permutations of (±1, ±1, 0, 0):
        // choose 2 positions out of 4 for the non-zero values, assign ±1 to each.
        let mut vertices = Vec::with_capacity(24);
        for i in 0..4usize {
            for j in (i + 1)..4 {
                for si in [-1.0f64, 1.0] {
                    for sj in [-1.0f64, 1.0] {
                        let mut v = [0.0f64; 4];
                        v[i] = si;
                        v[j] = sj;
                        vertices.push(v);
                    }
                }
            }
        }
        // Two vertices are adjacent iff their dot product is exactly 1.
        let mut edges = Vec::with_capacity(96);
        for i in 0..vertices.len() {
            for j in (i + 1)..vertices.len() {
                let dot: f64 = vertices[i]
                    .iter()
                    .zip(&vertices[j])
                    .map(|(a, b)| a * b)
                    .sum();
                if (dot - 1.0).abs() < 1e-9 {
                    edges.push((i, j));
                }
            }
        }
        Self {
            name: "24-Cell",
            vertices,
            edges,
            radius: std::f64::consts::SQRT_2,
            depth_range: std::f64::consts::SQRT_2,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tesseract_counts() {
        let s = Shape::tesseract();
        assert_eq!(s.vertices.len(), 16);
        assert_eq!(s.edges.len(), 32);
    }

    #[test]
    fn five_cell_counts() {
        let s = Shape::five_cell();
        assert_eq!(s.vertices.len(), 5);
        assert_eq!(s.edges.len(), 10);
    }

    #[test]
    fn sixteen_cell_counts() {
        let s = Shape::sixteen_cell();
        assert_eq!(s.vertices.len(), 8);
        assert_eq!(s.edges.len(), 24);
    }

    #[test]
    fn twenty_four_cell_counts() {
        let s = Shape::twenty_four_cell();
        assert_eq!(s.vertices.len(), 24);
        assert_eq!(s.edges.len(), 96);
    }

    #[test]
    fn by_name_lookup() {
        assert!(Shape::by_name("tesseract").is_some());
        assert!(Shape::by_name("5-cell").is_some());
        assert!(Shape::by_name("16-cell").is_some());
        assert!(Shape::by_name("24-cell").is_some());
        assert!(Shape::by_name("nonexistent").is_none());
    }

    #[test]
    fn all_shapes_have_valid_edges() {
        for shape in Shape::all() {
            let n = shape.vertices.len();
            for &(i, j) in &shape.edges {
                assert!(
                    i < n && j < n,
                    "edge ({}, {}) out of range for {}",
                    i,
                    j,
                    shape.name
                );
                assert_ne!(i, j, "self-loop in {}", shape.name);
            }
        }
    }

    #[test]
    fn all_shapes_have_unique_edges() {
        for shape in Shape::all() {
            let mut set: Vec<(usize, usize)> = shape.edges.clone();
            set.sort();
            let len_before = set.len();
            set.dedup();
            assert_eq!(set.len(), len_before, "duplicate edges in {}", shape.name);
        }
    }

    #[test]
    fn vertex_coordinates_are_finite() {
        for shape in Shape::all() {
            for v in &shape.vertices {
                for c in v {
                    assert!(c.is_finite(), "{} has non-finite coordinate", shape.name);
                }
            }
        }
    }
}
