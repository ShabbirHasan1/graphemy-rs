use resvg::usvg;
use serde::{Deserialize, Serialize};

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
    /// Converts the stroke settings to the appropriate USVG type
    pub fn with_color(&self, color: (u8, u8, u8, u8)) -> usvg::Stroke {
        let mut stroke: usvg::Stroke = self.into();
        stroke.paint = usvg::Paint::Color(usvg::Color {
            red: color.0,
            green: color.1,
            blue: color.2,
        });
        stroke.opacity =
            usvg::Opacity::from(usvg::NormalizedF32::new(color.3 as f32 / 255.0).unwrap());
        stroke
    }
}

impl From<&StrokeSettings> for usvg::Stroke {
    fn from(value: &StrokeSettings) -> Self {
        usvg::Stroke {
            paint: usvg::Paint::Color(usvg::Color::black()),
            dasharray: None,
            dashoffset: 0.0,
            miterlimit: usvg::StrokeMiterlimit::default(),
            opacity: usvg::Opacity::ONE,
            width: usvg::StrokeWidth::new(value.width).unwrap(),
            linecap: value.cap.into(),
            linejoin: value.join.into(),
        }
    }
}

#[derive(Debug, Copy, Clone, Serialize, Deserialize)]
pub enum LineCap {
    Butt,
    Round,
    Square,
}

impl ToString for LineCap {
    fn to_string(&self) -> String {
        match self {
            Self::Butt => "Butt".to_string(),
            Self::Round => "Round".to_string(),
            Self::Square => "Square".to_string(),
        }
    }
}

impl From<LineCap> for usvg::LineCap {
    fn from(value: LineCap) -> Self {
        match value {
            LineCap::Butt => usvg::LineCap::Butt,
            LineCap::Round => usvg::LineCap::Round,
            LineCap::Square => usvg::LineCap::Square,
        }
    }
}

#[derive(Debug, Copy, Clone, Serialize, Deserialize)]
pub enum LineJoin {
    Miter,
    Round,
    Bevel,
}

impl From<LineJoin> for usvg::LineJoin {
    fn from(value: LineJoin) -> Self {
        match value {
            LineJoin::Miter => usvg::LineJoin::Miter,
            LineJoin::Round => usvg::LineJoin::Round,
            LineJoin::Bevel => usvg::LineJoin::Bevel,
        }
    }
}
