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

/// Generates SVG data from a typeset character data produced by [super::typeset::typeset].
pub fn svg(
    input: Vec<(Character, Affine2)>,
    size: f32,
    comment: &str,
    settings: &FileSettings,
) -> Result<Document, Vec<BoundingBoxResolveError>> {
    let mut root = Document::new();

    let mut bbox = BoundingBox::default();

    for (mut char, tf) in input {
        let bb = char.get_bb()?;
        bbox = bbox.max(&bb.transform(&tf));
        match char.draw(&tf, settings) {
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
    let scale = (size / bb_size.0).min(size / bb_size.1);
    let width = bb_with_margin.size().0 * scale;
    let height = bb_with_margin.size().1 * scale;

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
