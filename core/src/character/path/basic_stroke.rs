use serde::{Deserialize, Serialize};

use super::{ResolvedPath, Stroke};

/// Stroke settings for path components
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StrokeSettings {
    pub width: f32,
    pub cap: LineCap,
    pub join: LineJoin,
}

impl Default for StrokeSettings {
    /// Default stroke settings: width 1.0, butt cap, miter join
    fn default() -> Self {
        Self {
            width: 1.0,
            cap: LineCap::Butt,
            join: LineJoin::Miter,
        }
    }
}

impl StrokeSettings {
    /// Applies the stroke settings to an `svg` `Path`
    pub fn apply_to(
        &self,
        path: svg::node::element::Path,
        color: &str,
    ) -> svg::node::element::Path {
        path.set("stroke-width", self.width)
            .set("stroke", color)
            .set("stroke-linecap", self.cap.to_string())
            .set("stroke-linejoin", self.join.to_string())
    }
}

/// Line cap options
#[derive(Debug, Copy, Clone, Serialize, Deserialize)]
pub enum LineCap {
    Butt,
    Round,
    Square,
}

impl ToString for LineCap {
    fn to_string(&self) -> String {
        match self {
            Self::Butt => "butt".to_string(),
            Self::Round => "round".to_string(),
            Self::Square => "square".to_string(),
        }
    }
}

/// Line join options
#[derive(Debug, Copy, Clone, Serialize, Deserialize)]
pub enum LineJoin {
    Miter,
    Round,
    Bevel,
}

impl ToString for LineJoin {
    fn to_string(&self) -> String {
        match self {
            Self::Miter => "miter".to_string(),
            Self::Round => "round".to_string(),
            Self::Bevel => "bevel".to_string(),
        }
    }
}

impl Stroke for StrokeSettings {
    fn draw(&self, path: ResolvedPath, color: &str, fill: bool) -> svg::node::element::Path {
        let mut final_path = svg::node::element::Path::new();

        final_path = self.apply_to(final_path, &color);
        if fill {
            final_path = final_path.set("fill", color);
        } else {
            final_path = final_path.set("fill", "none");
        }
        final_path.set("d", path.to_svg())
    }
}
