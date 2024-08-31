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
use svg::Document;

pub struct RenderSettings {
    pub size: OutputSize,
    pub margin: f32,
    pub comment: Option<String>,
    pub css_mode: bool,
}

impl RenderSettings {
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
}

#[derive(Debug, Clone)]
pub enum OutputSize {
    MaxDimension(f32),
    MinDimension(f32),
    MaxRect(f32, f32),
    MinRect(f32, f32),
    MaxWidth(f32),
    MinWidth(f32),
    MaxHeight(f32),
    MinHeight(f32),
    Scale(f32),
}

/// Generates SVG data from typeset character data produced by [super::typeset::typeset].
pub fn svg(
    input: Vec<(Character, Affine2)>,
    settings: RenderSettings,
    file_settings: &FileSettings,
) -> Result<Document, Vec<BoundingBoxResolveError>> {
    let mut root = Document::new();
    if settings.css_mode {
        root = root.add(svg::node::element::Style::new(
            "svg { --gmy-text-color: var(--graphemy-color-override, rgb(255, 255, 255)) }",
        ));
    }

    let mut bbox = BoundingBox::default();

    for (mut char, tf) in input {
        let bb = char.get_bb()?;
        bbox = bbox.max(&bb.transform(&tf));
        match char.draw(&tf, file_settings, settings.css_mode) {
            Ok(char_node) => {
                root = root.add(char_node);
            }
            Err(e) => {
                println!("{e}");
            }
        }
    }

    let bb_with_margin = bbox.expand(5.0);
    let bb_size = bb_with_margin.size();
    let scale = match settings.size {
        OutputSize::MaxDimension(size) => (size / bb_size.0).min(size / bb_size.1),
        OutputSize::MinDimension(size) => (size / bb_size.0).max(size / bb_size.1),
        OutputSize::MaxRect(w, h) => (w / bb_size.0).min(h / bb_size.1),
        OutputSize::MinRect(w, h) => (w / bb_size.0).max(h / bb_size.1),
        OutputSize::MaxWidth(w) | OutputSize::MinWidth(w) => w / bb_size.0,
        OutputSize::MaxHeight(h) | OutputSize::MinHeight(h) => h / bb_size.1,
        OutputSize::Scale(scale) => scale,
    };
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
pub fn pixels(svg_tree: &Document) -> Pixmap {
    let resvg_tree =
        usvg::Tree::from_str(svg_tree.to_string().as_str(), &Default::default()).unwrap();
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
    let mut pixmap = tiny_skia::Pixmap::new(w, h).unwrap();
    resvg::render(
        &resvg_tree,
        usvg::Transform::identity(),
        &mut pixmap.as_mut(),
    );
    pixmap
}
