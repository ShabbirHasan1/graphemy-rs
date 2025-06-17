use crate::{
    character::{BoundingBox, BoundingBoxResolveError, Character},
    settings::FileSettings,
};

use glam::f32::Affine2;
#[cfg(feature = "render")]
use resvg::{
    tiny_skia::{self, Pixmap},
    usvg,
};
use serde::{Deserialize, Serialize};
use svg::Document;

#[derive(Debug, Clone, Serialize, Deserialize)]
/// Settings for customizing the graphemy render output
pub struct RenderSettings {
    /// how to determine the size of the final output
    pub size: OutputSize,
    /// the margin around the character bounding boxes to add to the output SVG
    pub margin: f32,
    /// a comment to add at the end of the SVG file
    pub comment: Option<String>,
    pub color_mode: RenderColor,
}

impl RenderSettings {
    /// Adds the given comment if there is no comment set yet
    pub fn fallback_comment(self, comment: String) -> Self {
        if self.comment.is_some() {
            self
        } else {
            Self {
                comment: Some(comment),
                ..self
            }
        }
    }

    pub fn new(settings: &FileSettings) -> Self {
        Self {
            size: OutputSize::Scale(1.0),
            margin: 5.0,
            comment: None,
            color_mode: RenderColor::Static {
                fg: settings.fgcolor,
                bg: None,
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RenderColor {
    /// inserts a stylesheet which allows overriding the text color of the generated SVG by setting the
    /// css variable `--graphemy-color-override`, defaulting to white (`rgb(255,255,255)`)
    Css,
    /// hardcodes the color into the SVG data
    Static {
        fg: (u8, u8, u8, u8),
        bg: Option<(u8, u8, u8, u8)>,
    },
}

impl RenderColor {
    pub fn string_value(&self) -> String {
        match self {
            RenderColor::Css => "var(--gmy-text-color)".to_string(),
            RenderColor::Static {
                fg: (r, g, b, a),
                bg: _,
            } => {
                format!("#{r:02X}{g:02X}{b:02X}{a:02X}")
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
/// Options for determining the output size of the rendered result
pub enum OutputSize {
    /// scales the output so that the larger dimension is the given size
    MaxDimension(f32),
    /// scales the output so that the smaller dimension is the given size
    MinDimension(f32),
    /// scales the output so that it completely fits inside a rectangle of the given height and width
    MaxRect(f32, f32),
    /// scales the output so that it completely encloses a rectangle of the given height and width
    MinRect(f32, f32),
    /// scales the output to have the given width
    Width(f32),
    /// scales the output to have the given height
    Height(f32),
    /// scales the output by the given factor
    Scale(f32),
}

impl OutputSize {
    pub fn find_scale(&self, bb_size: (f32, f32)) -> f32 {
        match self {
            OutputSize::MaxDimension(size) => (size / bb_size.0).min(size / bb_size.1),
            OutputSize::MinDimension(size) => (size / bb_size.0).max(size / bb_size.1),
            OutputSize::MaxRect(w, h) => (w / bb_size.0).min(h / bb_size.1),
            OutputSize::MinRect(w, h) => (w / bb_size.0).max(h / bb_size.1),
            OutputSize::Width(w) => w / bb_size.0,
            OutputSize::Height(h) => h / bb_size.1,
            OutputSize::Scale(scale) => *scale,
        }
    }
}

/// Generates SVG data from typeset character data produced by [super::typeset::typeset].
pub fn svg(
    input: Vec<(Character, Affine2)>,
    settings: RenderSettings,
    file_settings: &FileSettings,
) -> Result<Document, Vec<BoundingBoxResolveError>> {
    let mut root = Document::new();
    if let RenderColor::Css = settings.color_mode {
        // the node type needs to be included inline here because otherwise there is weirdness with the
        // render_pixels function treating the root differently than previously
        use svg::Node;
        root.append(svg::node::element::Style::new(
            "svg { --gmy-text-color: var(--graphemy-color-override, rgb(255, 255, 255)) }",
        ));
    };
    let fgcolor = settings.color_mode.string_value();

    let mut bbox = BoundingBox::default();

    for (char, tf) in input {
        let bb = char.get_bb();
        bbox = bbox.max(&bb.transform(&tf));
        match char.draw(&tf, file_settings, &fgcolor) {
            Ok(char_node) => {
                root = root.add(char_node);
            }
            Err(e) => {
                println!("{e}");
            }
        }
    }

    let bb_with_margin = bbox.expand(settings.margin);
    let bb_size = bb_with_margin.size();
    let scale = settings.size.find_scale(bb_size);
    let width = bb_with_margin.size().0 * scale;
    let height = bb_with_margin.size().1 * scale;

    let comment = settings.comment.unwrap_or("".to_string());

    root = root
        .add(svg::node::Comment::new("rendered by graphemy"))
        .add(svg::node::Comment::new(comment))
        .set(
            "viewBox",
            (
                bb_with_margin.left,
                bb_with_margin.top,
                bb_with_margin.right - bb_with_margin.left,
                bb_with_margin.bottom - bb_with_margin.top,
            ),
        )
        .set("width", width)
        .set("height", height);
    Ok(root)
}

#[cfg(feature = "render")]
/// Renders the SVG data to a raster image
pub fn pixels(svg_tree: &Document, options: &usvg::Options) -> Pixmap {
    let resvg_tree = usvg::Tree::from_str(svg_tree.to_string().as_str(), options).unwrap();
    let w = svg_tree
        .get_attributes()
        .get("width")
        .unwrap()
        .parse::<f32>()
        .unwrap() as u32;
    let h = svg_tree
        .get_attributes()
        .get("height")
        .unwrap()
        .parse::<f32>()
        .unwrap() as u32;
    let mut pixmap = tiny_skia::Pixmap::new(w.max(1), h.max(1)).unwrap();
    resvg::render(
        &resvg_tree,
        usvg::Transform::identity(),
        &mut pixmap.as_mut(),
    );
    pixmap
}
