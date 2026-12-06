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
    /// Maximum |w| coordinate among the vertices; used to normalise depth into [0, 1].
    pub max_w: f64,
}

impl Shape {
    /// All available shapes, in cycle order (press `n` to advance).
    pub fn all() -> Vec<Shape> {
        vec![
            Self::tesseract(),
            Self::five_cell(),
            Self::sixteen_cell(),
            Self::twenty_four_cell(),
            Self::six_hundred_cell(),
            Self::one_hundred_twenty_cell(),
            Self::tetrahedron_prism(),
            Self::octahedron_prism(),
            Self::icosahedron_prism(),
            Self::dodecahedron_prism(),
            Self::truncated_tesseract(),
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
            max_w: 1.0,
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
            max_w: 1.0,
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
            max_w: 1.0,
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
            max_w: 1.0,
        }
    }

    // ─── 600-cell (icosahedral, dual of the 120-cell) ────────────────────────

    /// 120 vertices, 720 edges. The 4D analogue of the icosahedron.
    ///
    /// Unit-radius vertex set (all at distance 1 from the origin):
    ///   * 8 points — permutations of `(0, 0, 0, ±1)` (a 16-cell),
    ///   * 16 points — `(±1/2, ±1/2, ±1/2, ±1/2)` (a tesseract),
    ///   * 96 points — even permutations of `(±1/(2φ), ±1/2, ±1/(2φ⁻¹), 0)`.
    ///
    /// The first two groups together form an inscribed 24-cell. Edges are the
    /// minimum-distance vertex pairs (edge length φ⁻¹ ≈ 0.618).
    pub fn six_hundred_cell() -> Self {
        let phi = (1.0 + 5.0f64.sqrt()) / 2.0;
        let inv_phi = 1.0 / phi;

        let mut vertices = Vec::new();
        // 8: permutations of (0, 0, 0, ±1).
        vertices.extend(orbit([0.0, 0.0, 0.0, 1.0], false));
        // 16: (±1/2, ±1/2, ±1/2, ±1/2).
        vertices.extend(orbit([0.5, 0.5, 0.5, 0.5], false));
        // 96: even permutations of (±1/(2φ), ±1/2, ±1/(2φ⁻¹), 0).
        vertices.extend(orbit(
            [1.0 / (2.0 * phi), 0.5, 1.0 / (2.0 * inv_phi), 0.0],
            true,
        ));

        let vertices = dedup_points(vertices);
        let edges = edges_by_min_distance(&vertices);
        Self {
            name: "600-Cell",
            vertices,
            edges,
            radius: 1.0,
            max_w: 1.0,
        }
    }

    // ─── 120-cell (dodecahedral, dual of the 600-cell) ───────────────────────

    /// The raw (√8-radius) 120-Cell vertex set, before unit-radius normalisation.
    ///
    /// The 600 vertices are the union of seven Weyl orbits:
    ///   * 24 — permutations of `(0, 0, ±2, ±2)` (a 24-cell),
    ///   * 64 — permutations of `(±φ, ±φ, ±φ, ±φ⁻²)`,
    ///   * 64 — permutations of `(±1, ±1, ±1, ±√5)`,
    ///   * 64 — permutations of `(±φ⁻¹, ±φ⁻¹, ±φ⁻¹, ±φ²)`,
    ///   * 96 — even permutations of `(0, ±φ⁻¹, ±φ, ±√5)`,
    ///   * 96 — even permutations of `(0, ±φ⁻², ±1, ±φ²)`,
    ///   * 192 — even permutations of `(±φ⁻¹, ±1, ±φ, ±2)`.
    fn one_hundred_twenty_cell_vertices() -> Vec<[f64; 4]> {
        let phi = (1.0 + 5.0f64.sqrt()) / 2.0;
        let inv_phi = 1.0 / phi;
        let sqrt5 = 5.0f64.sqrt();

        let mut vertices = Vec::new();
        // 24: permutations of (0, 0, ±2, ±2).
        vertices.extend(orbit([0.0, 0.0, 2.0, 2.0], false));
        // 64: permutations of (±φ, ±φ, ±φ, ±φ⁻²).
        vertices.extend(orbit([phi, phi, phi, inv_phi * inv_phi], false));
        // 64: permutations of (±1, ±1, ±1, ±√5).
        vertices.extend(orbit([1.0, 1.0, 1.0, sqrt5], false));
        // 64: permutations of (±φ⁻¹, ±φ⁻¹, ±φ⁻¹, ±φ²).
        vertices.extend(orbit([inv_phi, inv_phi, inv_phi, phi * phi], false));
        // 96: even permutations of (0, ±φ⁻¹, ±φ, ±√5).
        vertices.extend(orbit([0.0, inv_phi, phi, sqrt5], true));
        // 96: even permutations of (0, ±φ⁻², ±1, ±φ²).
        vertices.extend(orbit([0.0, inv_phi * inv_phi, 1.0, phi * phi], true));
        // 192: even permutations of (±φ⁻¹, ±1, ±φ, ±2).
        vertices.extend(orbit([inv_phi, 1.0, phi, 2.0], true));

        dedup_points(vertices)
    }

    /// 600 vertices, 1200 edges. The 4D analogue of the dodecahedron.
    ///
    /// Normalised to unit radius (every vertex at distance 1 from the origin) so it
    /// stays clear of the 4D eye plane and never triggers the perspective fly-through.
    /// This is the default; see [`Self::one_hundred_twenty_cell_raw`] for the
    /// pre-normalisation √8-radius form used in "effect" mode.
    pub fn one_hundred_twenty_cell() -> Self {
        let inv_sqrt8 = 1.0 / 8.0f64.sqrt();
        let vertices: Vec<[f64; 4]> = Self::one_hundred_twenty_cell_vertices()
            .iter()
            .map(|[x, y, z, w]| [x * inv_sqrt8, y * inv_sqrt8, z * inv_sqrt8, w * inv_sqrt8])
            .collect();
        let edges = edges_by_min_distance(&vertices);
        Self {
            name: "120-Cell",
            vertices,
            edges,
            radius: 1.0,
            max_w: 1.0,
        }
    }

    /// The raw √8-radius 120-Cell (the pre-fix shape). Its vertices reach |w| up to
    /// √8 ≈ 2.83, past the default `d4 = 2.5` eye plane, so rotating it produces the
    /// dramatic perspective fly-through. Used in "effect" mode.
    pub fn one_hundred_twenty_cell_raw() -> Self {
        let vertices = Self::one_hundred_twenty_cell_vertices();
        let edges = edges_by_min_distance(&vertices);
        Self {
            name: "120-Cell",
            vertices,
            edges,
            radius: 8.0f64.sqrt(),
            max_w: 2.0,
        }
    }

    // ─── Prisms (product of a 3D polyhedron with a line segment) ─────────────

    /// 8 vertices, 16 edges. Prism over a tetrahedron.
    pub fn tetrahedron_prism() -> Self {
        prism(&tetrahedron())
    }

    /// 12 vertices, 30 edges. Prism over an octahedron.
    pub fn octahedron_prism() -> Self {
        prism(&octahedron())
    }

    /// 24 vertices, 72 edges. Prism over an icosahedron.
    pub fn icosahedron_prism() -> Self {
        prism(&icosahedron())
    }

    /// 40 vertices, 80 edges. Prism over a dodecahedron.
    pub fn dodecahedron_prism() -> Self {
        prism(&dodecahedron())
    }

    /// 64 vertices, 128 edges. The truncated tesseract: a uniform 4-polytope
    /// obtained by cutting off the 16 vertices of the tesseract. Each vertex has
    /// exactly one coordinate of magnitude √2−1 and the other three of magnitude 1.
    pub fn truncated_tesseract() -> Self {
        let s = std::f64::consts::SQRT_2 - 1.0;
        let mut vertices = Vec::with_capacity(64);
        for small_pos in 0..4 {
            let others: Vec<usize> = (0..4).filter(|&i| i != small_pos).collect();
            for small_sign in [-1.0f64, 1.0] {
                for combo in 0..8u32 {
                    let mut v = [0.0f64; 4];
                    v[small_pos] = small_sign * s;
                    for (k, &pos) in others.iter().enumerate() {
                        v[pos] = if combo & (1 << k) == 0 { -1.0 } else { 1.0 };
                    }
                    vertices.push(v);
                }
            }
        }
        let edges = edges_by_min_distance(&vertices);
        Self {
            name: "Truncated Tesseract",
            vertices,
            edges,
            radius: (s * s + 3.0).sqrt(),
            max_w: 1.0,
        }
    }
}

// ─── Prisms: 3D base polyhedra + prism construction ──────────────────────────

/// A 3D polyhedron (vertices + edges) used as the base of a 4D prism.
struct Polyhedron {
    name: &'static str,
    vertices: Vec<[f64; 3]>,
    edges: Vec<(usize, usize)>,
    radius: f64,
}

/// Build a 4D prism over a 3D polyhedron: two copies of the base at w = ±1,
/// connected by vertical edges. Every base edge appears in both layers.
fn prism(base: &Polyhedron) -> Shape {
    let n = base.vertices.len();
    let mut vertices = Vec::with_capacity(2 * n);
    for v in &base.vertices {
        vertices.push([v[0], v[1], v[2], 1.0]);
    }
    for v in &base.vertices {
        vertices.push([v[0], v[1], v[2], -1.0]);
    }
    let mut edges = Vec::with_capacity(2 * base.edges.len() + n);
    for &(i, j) in &base.edges {
        edges.push((i, j));
        edges.push((n + i, n + j));
    }
    for i in 0..n {
        edges.push((i, n + i));
    }
    Shape {
        name: base.name,
        vertices,
        edges,
        radius: (base.radius * base.radius + 1.0).sqrt(),
        max_w: 1.0,
    }
}

/// Tetrahedron: 4 vertices, 6 edges.
fn tetrahedron() -> Polyhedron {
    Polyhedron {
        name: "Tetrahedron Prism",
        vertices: vec![
            [1.0, 1.0, 1.0],
            [1.0, -1.0, -1.0],
            [-1.0, 1.0, -1.0],
            [-1.0, -1.0, 1.0],
        ],
        edges: vec![(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)],
        radius: 3.0f64.sqrt(),
    }
}

/// Octahedron: 6 vertices, 12 edges (all pairs except antipodal).
fn octahedron() -> Polyhedron {
    let vertices = vec![
        [1.0, 0.0, 0.0],
        [-1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, -1.0, 0.0],
        [0.0, 0.0, 1.0],
        [0.0, 0.0, -1.0],
    ];
    let vertices4: Vec<[f64; 4]> = vertices.iter().map(|v| [v[0], v[1], v[2], 0.0]).collect();
    let edges = edges_by_min_distance(&vertices4);
    Polyhedron {
        name: "Octahedron Prism",
        vertices,
        edges,
        radius: 1.0,
    }
}

/// Icosahedron: 12 vertices, 30 edges.
fn icosahedron() -> Polyhedron {
    let phi = (1.0 + 5.0f64.sqrt()) / 2.0;
    let mut vertices = Vec::with_capacity(12);
    for a in [-1.0f64, 1.0] {
        for b in [-1.0f64, 1.0] {
            vertices.push([0.0, a, b * phi]);
            vertices.push([a, b * phi, 0.0]);
            vertices.push([a * phi, 0.0, b]);
        }
    }
    // Embed at w = 0 and reuse the 4D min-distance edge finder (coplanar ⇒ 3D distance).
    let vertices4: Vec<[f64; 4]> = vertices.iter().map(|v| [v[0], v[1], v[2], 0.0]).collect();
    let edges = edges_by_min_distance(&vertices4);
    Polyhedron {
        name: "Icosahedron Prism",
        vertices,
        edges,
        radius: (1.0 + phi * phi).sqrt(),
    }
}

/// Dodecahedron: 20 vertices, 30 edges.
fn dodecahedron() -> Polyhedron {
    let phi = (1.0 + 5.0f64.sqrt()) / 2.0;
    let inv_phi = 1.0 / phi;
    let mut vertices = Vec::with_capacity(20);
    for a in [-1.0f64, 1.0] {
        for b in [-1.0f64, 1.0] {
            for c in [-1.0f64, 1.0] {
                vertices.push([a, b, c]);
            }
        }
    }
    for a in [-1.0f64, 1.0] {
        for b in [-1.0f64, 1.0] {
            vertices.push([0.0, a * inv_phi, b * phi]);
            vertices.push([a * inv_phi, b * phi, 0.0]);
            vertices.push([a * phi, 0.0, b * inv_phi]);
        }
    }
    let vertices4: Vec<[f64; 4]> = vertices.iter().map(|v| [v[0], v[1], v[2], 0.0]).collect();
    let edges = edges_by_min_distance(&vertices4);
    Polyhedron {
        name: "Dodecahedron Prism",
        vertices,
        edges,
        radius: 3.0f64.sqrt(),
    }
}

// ─── Vertex-orbit helpers ──────────────────────────────────────────────────────

/// All 24 permutations of the indices `[0, 1, 2, 3]`.
fn all_permutations() -> Vec<[usize; 4]> {
    let mut out = Vec::with_capacity(24);
    for a in 0..4 {
        for b in 0..4 {
            if b == a {
                continue;
            }
            for c in 0..4 {
                if c == a || c == b {
                    continue;
                }
                // The remaining index is forced: a + b + c + d = 0 + 1 + 2 + 3 = 6.
                let d = 6 - a - b - c;
                out.push([a, b, c, d]);
            }
        }
    }
    out
}

/// Whether a permutation of `[0, 1, 2, 3]` is even (an even number of inversions).
fn is_even_perm(p: &[usize; 4]) -> bool {
    let mut inversions = 0;
    for i in 0..4 {
        for j in (i + 1)..4 {
            if p[i] > p[j] {
                inversions += 1;
            }
        }
    }
    inversions % 2 == 0
}

/// Generate a Weyl orbit of a base coordinate tuple: apply every permutation of the
/// four slots (only the even ones when `even_only`), assign an independent sign to
/// each slot, and de-duplicate points that coincide because of repeated values.
fn orbit(base: [f64; 4], even_only: bool) -> Vec<[f64; 4]> {
    let mut pts = Vec::new();
    for perm in all_permutations() {
        if even_only && !is_even_perm(&perm) {
            continue;
        }
        for signs in 0..16u32 {
            let mut p = [0.0f64; 4];
            for i in 0..4 {
                let s = if signs & (1 << i) == 0 { -1.0 } else { 1.0 };
                p[i] = s * base[perm[i]];
            }
            pts.push(p);
        }
    }
    dedup_points(pts)
}

/// Remove points that are equal within a small tolerance (handles repeated values).
fn dedup_points(mut pts: Vec<[f64; 4]>) -> Vec<[f64; 4]> {
    let mut out = Vec::with_capacity(pts.len());
    for p in pts.drain(..) {
        if !out
            .iter()
            .any(|q: &[f64; 4]| (0..4).all(|k| (p[k] - q[k]).abs() < 1e-9))
        {
            out.push(p);
        }
    }
    out
}

/// Squared Euclidean distance between two 4D points.
fn dist2(a: &[f64; 4], b: &[f64; 4]) -> f64 {
    (0..4).map(|k| (a[k] - b[k]).powi(2)).sum()
}

/// Build the edge list as all vertex pairs at the minimum positive distance.
///
/// For a convex polytope the 1-skeleton edges are exactly the closest-neighbor
/// vertex pairs, so this recovers the true edges without needing an explicit
/// adjacency rule. Runs in O(n²), which is trivial for these vertex counts.
fn edges_by_min_distance(vertices: &[[f64; 4]]) -> Vec<(usize, usize)> {
    let n = vertices.len();
    let mut min_d2 = f64::INFINITY;
    for i in 0..n {
        for j in (i + 1)..n {
            let d2 = dist2(&vertices[i], &vertices[j]);
            if d2 > 1e-12 && d2 < min_d2 {
                min_d2 = d2;
            }
        }
    }
    let tol = 1e-6 * min_d2.max(1.0);
    let mut edges = Vec::new();
    for i in 0..n {
        for j in (i + 1)..n {
            if (dist2(&vertices[i], &vertices[j]) - min_d2).abs() < tol {
                edges.push((i, j));
            }
        }
    }
    edges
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
    fn six_hundred_cell_counts() {
        let s = Shape::six_hundred_cell();
        assert_eq!(s.vertices.len(), 120);
        assert_eq!(s.edges.len(), 720);
    }

    #[test]
    fn one_hundred_twenty_cell_counts() {
        let s = Shape::one_hundred_twenty_cell();
        assert_eq!(s.vertices.len(), 600);
        assert_eq!(s.edges.len(), 1200);
    }

    #[test]
    fn tetrahedron_prism_counts() {
        let s = Shape::tetrahedron_prism();
        assert_eq!(s.vertices.len(), 8);
        assert_eq!(s.edges.len(), 16);
    }

    #[test]
    fn octahedron_prism_counts() {
        let s = Shape::octahedron_prism();
        assert_eq!(s.vertices.len(), 12);
        assert_eq!(s.edges.len(), 30);
    }

    #[test]
    fn icosahedron_prism_counts() {
        let s = Shape::icosahedron_prism();
        assert_eq!(s.vertices.len(), 24);
        assert_eq!(s.edges.len(), 72);
    }

    #[test]
    fn dodecahedron_prism_counts() {
        let s = Shape::dodecahedron_prism();
        assert_eq!(s.vertices.len(), 40);
        assert_eq!(s.edges.len(), 80);
    }

    #[test]
    fn truncated_tesseract_counts() {
        let s = Shape::truncated_tesseract();
        assert_eq!(s.vertices.len(), 64);
        assert_eq!(s.edges.len(), 128);
    }

    #[test]
    fn by_name_lookup() {
        assert!(Shape::by_name("tesseract").is_some());
        assert!(Shape::by_name("5-cell").is_some());
        assert!(Shape::by_name("16-cell").is_some());
        assert!(Shape::by_name("24-cell").is_some());
        assert!(Shape::by_name("600-cell").is_some());
        assert!(Shape::by_name("120-cell").is_some());
        assert!(Shape::by_name("tetrahedron prism").is_some());
        assert!(Shape::by_name("octahedron prism").is_some());
        assert!(Shape::by_name("icosahedron prism").is_some());
        assert!(Shape::by_name("dodecahedron prism").is_some());
        assert!(Shape::by_name("truncated tesseract").is_some());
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
