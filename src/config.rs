//! Runtime-tunable parameters for the tesseract, loaded from a TOML config file.
//!
//! A `tesseract.toml` is committed to the repo as the source of truth; every value
//! has a sensible default that reproduces the original hard-coded behaviour, so the
//! app runs out of the box and you edit that file to tweak the look and feel without
//! recompiling. The first existing file in this order wins:
//!
//!   1. `$TESSERACT_CONFIG` — an explicit path (handy for testing / one-off overrides)
//!   2. `./tesseract.toml`  — the config committed to this repo (loaded when run from here)
//!   3. `$XDG_CONFIG_HOME/tesseract/config.toml` (or `~/.config/tesseract/config.toml`)
//!
//! A missing file is fine (defaults are used); an unreadable or malformed file
//! prints a warning to stderr and also falls back to defaults rather than aborting.

use std::path::{Path, PathBuf};

use serde::Deserialize;

/// A single depth → glyph rule: when `depth > min_depth`, draw `glyph`.
///
/// Rules are evaluated top-to-bottom and the first match wins, so list them from
/// the highest threshold (nearest) to the lowest.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct GlyphStep {
    /// Minimum depth (exclusive) required to use this glyph.
    pub min_depth: f64,
    /// The character drawn for depths above `min_depth`.
    pub glyph: char,
}

/// All tunable parameters of the tesseract animation.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Shape name to render (e.g. "tesseract", "5-cell", "16-cell", "24-cell",
    /// "600-cell", "120-cell", "tetrahedron prism", "octahedron prism",
    /// "icosahedron prism", "dodecahedron prism", "truncated tesseract").
    pub shape: String,
    /// Perspective distance for the 4D → 3D projection (eye depth along w).
    pub d4: f64,
    /// Perspective distance for the 3D → 2D projection (eye depth along z).
    pub d3: f64,
    /// Rotation speed in the XW plane, radians per second.
    pub speed_xw: f64,
    /// Rotation speed in the YZ plane, radians per second.
    pub speed_yz: f64,
    /// Rotation speed applied while a rotation key is held, radians per second.
    pub interactive_speed: f64,
    /// Global multiplier applied to all rotation speeds (baseline and
    /// interactive). 1.0 = as configured above; 2.0 = twice as fast; 0.5 = half.
    pub speed_scale: f64,
    /// Draw size relative to the smaller terminal dimension (1.0 fills the viewport).
    /// A uniform scale is used so the shape keeps a 1:1 aspect ratio.
    pub scale: f64,
    /// Target frame interval in milliseconds (~33 ms ≈ 30 FPS).
    pub frame_interval_ms: u64,
    /// Frames to pre-roll at startup so the shape is mid-rotation on first paint.
    pub preroll_frames: u32,
    /// Depth → glyph rules, evaluated top-to-bottom (first match wins).
    pub glyphs: Vec<GlyphStep>,
    /// Glyph used when no rule matches (the farthest depth).
    pub fallback_glyph: char,
    /// Depths at or above this are drawn bold (near / bright).
    pub bold_threshold: f64,
    /// Depths at or below this are drawn dim (far / dark).
    pub dim_threshold: f64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            shape: "tesseract".to_string(),
            d4: 2.5,
            d3: 3.0,
            speed_xw: 0.63,
            speed_yz: 0.51,
            interactive_speed: 1.0,
            speed_scale: 1.0,
            scale: 1.0,
            frame_interval_ms: 33,
            preroll_frames: 15,
            glyphs: vec![
                GlyphStep {
                    min_depth: 0.78,
                    glyph: '@',
                },
                GlyphStep {
                    min_depth: 0.62,
                    glyph: '#',
                },
                GlyphStep {
                    min_depth: 0.48,
                    glyph: '%',
                },
                GlyphStep {
                    min_depth: 0.34,
                    glyph: '+',
                },
                GlyphStep {
                    min_depth: 0.2,
                    glyph: ':',
                },
            ],
            fallback_glyph: '.',
            bold_threshold: 0.62,
            dim_threshold: 0.34,
        }
    }
}

impl Config {
    /// Load configuration from the first existing file in the documented search
    /// order, falling back to [`Config::default()`] if none is found or a file
    /// fails to read/parse (a warning is printed in that case).
    pub fn load() -> Self {
        match Self::find_config_path() {
            Some(path) => Self::from_path(&path),
            None => Self::default(),
        }
    }

    /// Read and parse the config file at `path`, falling back to defaults (with a
    /// warning) if it can't be read or parsed.
    fn from_path(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(contents) => match toml::from_str::<Config>(&contents) {
                Ok(config) => config,
                Err(err) => {
                    eprintln!(
                        "warning: could not parse {} ({err}); using defaults",
                        path.display()
                    );
                    Self::default()
                }
            },
            Err(err) => {
                eprintln!(
                    "warning: could not read {} ({err}); using defaults",
                    path.display()
                );
                Self::default()
            }
        }
    }

    /// Resolve the config file path, or `None` if no candidate exists.
    fn find_config_path() -> Option<PathBuf> {
        // 1. Explicit override via environment variable (used even if missing, so a
        //    bad path surfaces a clear warning instead of silently using defaults).
        if let Ok(explicit) = std::env::var("TESSERACT_CONFIG") {
            return Some(PathBuf::from(explicit));
        }

        // 2. Local file next to the launch directory.
        let local = PathBuf::from("tesseract.toml");
        if local.is_file() {
            return Some(local);
        }

        // 3. XDG / home config directory.
        let config_dir = std::env::var("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .ok()
            .filter(|dir| dir.is_absolute())
            .or_else(|| {
                std::env::var("HOME")
                    .map(|home| PathBuf::from(home).join(".config"))
                    .ok()
            });
        if let Some(dir) = config_dir {
            let candidate = dir.join("tesseract").join("config.toml");
            if candidate.is_file() {
                return Some(candidate);
            }
        }

        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_original_behaviour() {
        let c = Config::default();
        assert_eq!(c.shape, "tesseract");
        assert_eq!(c.d4, 2.5);
        assert_eq!(c.d3, 3.0);
        assert_eq!(c.speed_xw, 0.63);
        assert_eq!(c.speed_yz, 0.51);
        assert_eq!(c.interactive_speed, 1.0);
        assert_eq!(c.speed_scale, 1.0);
        assert_eq!(c.scale, 1.0);
        assert_eq!(c.frame_interval_ms, 33);
        assert_eq!(c.preroll_frames, 15);
        assert_eq!(c.fallback_glyph, '.');
        assert_eq!(c.bold_threshold, 0.62);
        assert_eq!(c.dim_threshold, 0.34);
        assert_eq!(c.glyphs.len(), 5);
    }

    #[test]
    fn partial_toml_fills_missing_fields_with_defaults() {
        let toml = "d4 = 3.0\nscale = 0.8\n";
        let c: Config = toml::from_str(toml).unwrap();
        assert_eq!(c.d4, 3.0);
        assert_eq!(c.scale, 0.8);
        // Everything else should fall back to defaults.
        let d = Config::default();
        assert_eq!(c.d3, d.d3);
        assert_eq!(c.speed_xw, d.speed_xw);
        assert_eq!(c.fallback_glyph, d.fallback_glyph);
        assert_eq!(c.glyphs.len(), d.glyphs.len());
    }

    #[test]
    fn full_toml_round_trips_glyphs_and_char() {
        let toml = r##"
            shape = "16-cell"
            d4 = 2.0
            d3 = 2.5
            speed_xw = 0.01
            speed_yz = 0.01
            scale = 1.0
            frame_interval_ms = 16
            preroll_frames = 5
            fallback_glyph = "."
            bold_threshold = 0.8
            dim_threshold = 0.3

            [[glyphs]]
            min_depth = 0.9
            glyph = "@"

            [[glyphs]]
            min_depth = 0.4
            glyph = "#"
        "##;
        let c: Config = toml::from_str(toml).unwrap();
        assert_eq!(c.shape, "16-cell");
        assert_eq!(c.glyphs.len(), 2);
        assert_eq!(c.glyphs[0].glyph, '@');
        assert_eq!(c.glyphs[1].min_depth, 0.4);
        assert_eq!(c.fallback_glyph, '.');
        assert_eq!(c.bold_threshold, 0.8);
        assert_eq!(c.dim_threshold, 0.3);
    }

    #[test]
    fn from_missing_path_falls_back_to_defaults() {
        let c = Config::from_path(Path::new("/nonexistent/tesseract-config-test.toml"));
        assert_eq!(c, Config::default());
    }

    #[test]
    fn repo_config_file_is_valid() {
        // The committed ./tesseract.toml must exist at the crate root and parse to
        // valid values. This also guards against TOML table-ordering mistakes that
        // would silently drop root keys.
        let contents = std::fs::read_to_string("tesseract.toml")
            .expect("committed tesseract.toml should exist at the crate root");
        let c: Config = toml::from_str(&contents).expect("committed tesseract.toml should parse");
        // Spot-check that key fields survived parsing (not silently dropped).
        assert!(!c.shape.is_empty());
        assert!(c.d4 > 0.0);
        assert!(c.d3 > 0.0);
        assert!(!c.glyphs.is_empty());
        assert!(c.frame_interval_ms > 0);
    }
}
