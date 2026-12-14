//! Screen profile: canvas size, rotation, scale.
//!
//! Widget sizes are designed for the Paperwhite 2 (212 dpi). On a less dense screen, `u()` scales them down so
//! they keep the same physical size under the finger (an 80 px button is about 9.6 mm).

/// A known e-reader model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Model {
    /// Kindle Paperwhite 2: 758 × 1024, 212 dpi, front light.
    Paperwhite2,
    /// Kindle Touch: 600 × 800, 167 dpi, headphone jack, microphone.
    Touch,
}

impl Model {
    /// Portrait size of the panel and its density.
    fn panel(self) -> (usize, usize, f32) {
        match self {
            Model::Paperwhite2 => (758, 1024, 212.0),
            Model::Touch => (600, 800, 167.0),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Screen {
    pub model: Model,
    /// Width and height of the canvas the app draws on.
    pub w: usize,
    pub h: usize,
    /// The canvas is landscape and must be rotated 90° to the portrait panel.
    pub rotate: bool,
    /// Scale factor relative to the Paperwhite 2.
    pub k: f32,
}

impl Screen {
    /// Profile for a model and an orientation.
    pub fn new(model: Model, landscape: bool) -> Screen {
        let (pw, ph, dpi) = model.panel();
        let (w, h) = if landscape { (ph, pw) } else { (pw, ph) };
        // 0.8 rather than 167/212 = 0.79: round sizes, and the value validated on mockups.
        let k = if dpi >= 200.0 { 1.0 } else { 0.8 };
        Screen { model, w, h, rotate: landscape, k }
    }

    /// Profile of the device running the app: `KINDLE_SCREEN` env var (`pw2` or `touch`), else the framebuffer
    /// width (`/sys/class/graphics/fb0/virtual_size`), else the Paperwhite 2.
    pub fn detect(landscape: bool) -> Screen {
        let model = match std::env::var("KINDLE_SCREEN").ok().as_deref() {
            Some("touch") => Model::Touch,
            Some("pw2") => Model::Paperwhite2,
            _ => {
                let fb = std::fs::read_to_string("/sys/class/graphics/fb0/virtual_size").unwrap_or_default();
                let w: usize = fb.split(',').next().and_then(|v| v.trim().parse().ok()).unwrap_or(758);
                if w < 700 {
                    Model::Touch
                } else {
                    Model::Paperwhite2
                }
            }
        };
        Screen::new(model, landscape)
    }

    /// Paperwhite 2 size → size on this screen (integer).
    pub fn u(&self, v: i32) -> i32 {
        (v as f32 * self.k).round() as i32
    }

    /// Same for a font size or a float coordinate.
    pub fn uf(&self, v: f32) -> f32 {
        v * self.k
    }
}

/// Reads a setting: an environment variable, else the file `dir/name` on the device. Trimmed, never empty.
pub fn setting(var: &str, dir: &str, name: &str) -> Option<String> {
    std::env::var(var)
        .ok()
        .or_else(|| std::fs::read_to_string(format!("{}/{}", dir, name)).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Folder of the running app on the device: `APP_DIR` (set by the Kindle Touch launcher), else `default`.
pub fn app_dir(default: &str) -> String {
    std::env::var("APP_DIR").unwrap_or_else(|_| default.to_string())
}
