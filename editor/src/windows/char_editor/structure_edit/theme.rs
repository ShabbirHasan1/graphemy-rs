use std::{
    io::{Read, Write},
    path::Path,
    str::FromStr,
};

use serde::{Deserialize, Serialize};

use crate::{preferences::ColorTheme, util::ColorSpec};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharEditTheme {
    pub name: String,
    pub bg: ColorSpec,
    pub grid_major: CharEditStroke,
    pub grid_minor: CharEditStroke,
    pub guide: CharEditStroke,
    pub bounding_box: CharEditStroke,
    pub nextpos: CharEditNodeTheme,
    pub reference_pos: CharEditNodeTheme,
    pub reference_outline: CharEditStroke,
    pub container_pos: CharEditNodeTheme,
    pub container_outline: CharEditStroke,
    pub path_node_major: CharEditNodeTheme,
    pub path_major: CharEditStroke,
    pub path_node_handle: CharEditNodeTheme,
    pub path_handle: CharEditStroke,
    pub anchor_node: CharEditNodeTheme,
    pub anchor_line: CharEditStroke,
    pub origin: CharEditNodeTheme,
    pub selection: ColorSpec,
    pub hover: ColorSpec,
}

impl CharEditTheme {
    pub fn new(base: ColorTheme) -> Self {
        match base {
            ColorTheme::Dark => Self {
                name: "default dark".to_string(),
                bg: ColorSpec::black(),
                grid_major: ColorSpec::gray(0x60).into(),
                grid_minor: ColorSpec::gray(0x60).into(),
                guide: ColorSpec::gray(0x60).into(),
                bounding_box: ColorSpec::gray(0xA0).into(),
                nextpos: CharEditNodeTheme::round_fill(5.0, ColorSpec::from_str("0000FF").unwrap()),
                reference_pos: CharEditNodeTheme::round_fill(
                    5.0,
                    ColorSpec::from_str("00FF00").unwrap(),
                ),
                reference_outline: ColorSpec::from_str("006400").unwrap().into(),
                container_pos: CharEditNodeTheme::round_fill(
                    5.0,
                    ColorSpec::from_str("FF0000").unwrap(),
                ),
                container_outline: ColorSpec::from_str("8B0000").unwrap().into(),
                path_node_major: CharEditNodeTheme::round_outline(
                    5.0,
                    CharEditStroke::new(2.0, ColorSpec::white()),
                ),
                path_major: CharEditStroke::new(2.0, ColorSpec::white()),
                path_node_handle: CharEditNodeTheme::round_fill(4.0, ColorSpec::gray(0xA0)),
                path_handle: ColorSpec::gray(0xA0).into(),
                anchor_node: CharEditNodeTheme::round_fill(3.0, ColorSpec::white()),
                anchor_line: ColorSpec::gray(0xA0).into(),
                origin: CharEditNodeTheme::round_outline(
                    7.0,
                    CharEditStroke::new(2.0, ColorSpec::gray(0xA0)),
                ),
                selection: ColorSpec::white(),
                hover: ColorSpec::from_str("ADD8E6").unwrap(),
            },
            ColorTheme::Light => Self {
                name: "default light".to_string(),
                bg: ColorSpec::white(),
                grid_major: ColorSpec::gray(0xA0).into(),
                grid_minor: ColorSpec::gray(0xA0).into(),
                guide: ColorSpec::gray(0xA0).into(),
                bounding_box: ColorSpec::gray(0x60).into(),
                nextpos: CharEditNodeTheme::round_fill(5.0, ColorSpec::from_str("000080").unwrap()),
                reference_pos: CharEditNodeTheme::round_fill(
                    5.0,
                    ColorSpec::from_str("008000").unwrap(),
                ),
                reference_outline: ColorSpec::from_str("00FF00").unwrap().into(),
                container_pos: CharEditNodeTheme::round_fill(
                    5.0,
                    ColorSpec::from_str("800000").unwrap(),
                ),
                container_outline: ColorSpec::from_str("FF0000").unwrap().into(),
                path_node_major: CharEditNodeTheme::round_outline(
                    5.0,
                    CharEditStroke::new(2.0, ColorSpec::black()),
                ),
                path_major: CharEditStroke::new(2.0, ColorSpec::black()),
                path_node_handle: CharEditNodeTheme::round_fill(4.0, ColorSpec::gray(0x60)),
                path_handle: ColorSpec::gray(0x60).into(),
                anchor_node: CharEditNodeTheme::round_fill(3.0, ColorSpec::black()),
                anchor_line: ColorSpec::gray(0x60).into(),
                origin: CharEditNodeTheme::round_outline(
                    7.0,
                    CharEditStroke::new(2.0, ColorSpec::gray(0x60)),
                ),
                selection: ColorSpec::black(),
                hover: ColorSpec::from_str("ADD8E6").unwrap(),
            },
        }
    }

    pub fn save(&self) {
        dirs::config_dir()
            .map(|mut path| {
                let out_string = toml::ser::to_string_pretty(self).ok()?;
                path.push("graphemy");
                path.push("themes");
                path.push("char_edit");
                if !path.exists() {
                    std::fs::create_dir_all(&path).ok()?;
                }
                path.push(format!("{}.toml", self.name));
                std::fs::File::create(path)
                    .ok()?
                    .write_all(out_string.as_bytes())
                    .ok()
            })
            .flatten();
    }

    pub fn load(path: &Path) -> Option<Self> {
        let mut stringbuf = String::new();
        std::fs::File::open(path)
            .ok()?
            .read_to_string(&mut stringbuf)
            .ok()?;
        toml::de::from_str(&stringbuf).ok()
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct CharEditStroke {
    pub width: f32,
    pub color: ColorSpec,
}

impl CharEditStroke {
    pub fn new(width: f32, color: ColorSpec) -> Self {
        Self { width, color }
    }
}

impl From<ColorSpec> for CharEditStroke {
    fn from(value: ColorSpec) -> Self {
        Self {
            width: 1.0,
            color: value,
        }
    }
}

impl From<CharEditStroke> for egui::Stroke {
    fn from(value: CharEditStroke) -> Self {
        egui::Stroke::new(value.width, value.color)
    }
}

impl From<&CharEditStroke> for egui::Stroke {
    fn from(value: &CharEditStroke) -> Self {
        egui::Stroke::new(value.width, value.color)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharEditNodeTheme {
    pub shape: CharEditNodeShape,
    pub size: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<ColorSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outline: Option<CharEditStroke>,
}

impl CharEditNodeTheme {
    pub fn draw(&self, canvas: &egui::Painter, pos: egui::Pos2) {
        match self.shape {
            CharEditNodeShape::Round => {
                if let Some(color) = self.fill {
                    canvas.circle_filled(pos, self.size, color);
                }
                if let Some(stroke) = &self.outline {
                    canvas.circle_stroke(pos, self.size, stroke);
                }
            }
            CharEditNodeShape::Square => {
                let rect = egui::Rect::from_center_size(pos, (self.size, self.size).into());
                if let Some(color) = self.fill {
                    canvas.rect_filled(rect, 0.0, color);
                }
                if let Some(stroke) = &self.outline {
                    canvas.rect_stroke(rect, 0.0, stroke, egui::StrokeKind::Middle);
                }
            }
        }
    }

    pub fn draw_selection(&self, canvas: &egui::Painter, pos: egui::Pos2, color: ColorSpec) {
        match self.shape {
            CharEditNodeShape::Round => {
                canvas.circle_stroke(pos, self.size + 2.0, egui::Stroke::new(2.0, color));
            }
            CharEditNodeShape::Square => {
                let rect =
                    egui::Rect::from_center_size(pos, (self.size + 2.0, self.size + 2.0).into());
                canvas.rect_stroke(
                    rect,
                    0.0,
                    egui::Stroke::new(2.0, color),
                    egui::StrokeKind::Middle,
                );
            }
        }
    }

    #[allow(unused)]
    pub fn round(size: f32, color: ColorSpec, outline: CharEditStroke) -> Self {
        Self {
            shape: CharEditNodeShape::Round,
            size,
            fill: Some(color),
            outline: Some(outline),
        }
    }

    #[allow(unused)]
    pub fn round_fill(size: f32, color: ColorSpec) -> Self {
        Self {
            shape: CharEditNodeShape::Round,
            size,
            fill: Some(color),
            outline: None,
        }
    }

    #[allow(unused)]
    pub fn round_outline(size: f32, outline: CharEditStroke) -> Self {
        Self {
            shape: CharEditNodeShape::Round,
            size,
            fill: None,
            outline: Some(outline),
        }
    }

    #[allow(unused)]
    pub fn square(size: f32, color: ColorSpec, outline: CharEditStroke) -> Self {
        Self {
            shape: CharEditNodeShape::Square,
            size,
            fill: Some(color),
            outline: Some(outline),
        }
    }

    #[allow(unused)]
    pub fn square_fill(size: f32, color: ColorSpec) -> Self {
        Self {
            shape: CharEditNodeShape::Square,
            size,
            fill: Some(color),
            outline: None,
        }
    }

    #[allow(unused)]
    pub fn square_outline(size: f32, outline: CharEditStroke) -> Self {
        Self {
            shape: CharEditNodeShape::Square,
            size,
            fill: None,
            outline: Some(outline),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CharEditNodeShape {
    Round,
    Square,
}
