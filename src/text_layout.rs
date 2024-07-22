use crate::character::{self, BoundingBoxResolveError, CharContext};
use crate::parsing::ParsedCharacter;
use crate::settings::{FileSettings, WritingDirection};
use glam::f32::Affine2;
use glam::Vec2;
use resvg::tiny_skia::{self, Pixmap};
use resvg::usvg;
use serde::{Deserialize, Serialize};
use svg::node::element::SVG;
use thiserror::Error;

/// Errors in the typesetting engine
#[derive(Debug, Error)]
pub enum LayoutError {
    #[error("no matching character variant")]
    NoCharVariant,
    #[error("no next character position")]
    NoCharNext,
    #[error("could not resolve bounding box: {0}")]
    BoundingBox(#[from] BoundingBoxResolveError),
}

/// Resolves and sets the given characters.
pub fn typeset(
    pchars: &Vec<ParsedCharacter>,
    library: &character::CharLibrary,
    container_context: &CharContext,
) -> (Vec<(character::Character, Affine2)>, Vec<LayoutError>) {
    let mut context = container_context.clone();
    context.container_size = pchars.len() as u32;

    let mut tf = Affine2::IDENTITY;

    let mut characters = Vec::new();
    let mut errors = Vec::new();

    for pch in pchars {
        let char_tf = tf.clone();
        match typeset_one(pch, library, &context) {
            Ok((ch, next)) => {
                tf = tf * Affine2::from_translation(next);
                context.incr_pos();
                characters.push((ch, char_tf))
            }
            Err(e) => errors.push(e),
        }
    }
    (characters, errors)
}

fn typeset_one(
    pch: &ParsedCharacter,
    library: &character::CharLibrary,
    context: &CharContext,
) -> Result<(character::Character, Vec2), LayoutError> {
    let mut ch = character::Character::realize_from(&pch, library, &context)?
        .ok_or(LayoutError::NoCharVariant)?;
    ch.get_bb().map_err(|e| e.first().unwrap().clone())?;
    let next = ch.next(&context).ok_or_else(|| LayoutError::NoCharNext)?;
    Ok((ch, next))
}

/// Generates SVG data from a typeset character data produced by [typeset].
pub fn render(
    input: Vec<(character::Character, Affine2)>,
    size: f32,
    comment: &str,
    settings: &FileSettings,
) -> Result<svg::Document, Vec<character::BoundingBoxResolveError>> {
    let mut root = svg::Document::new();

    let mut bbox = character::BoundingBox::default();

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

pub fn render_pixels(svg_tree: &SVG) -> Pixmap {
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

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LineWrapSettings {
    trigger: LineWrapTrigger,
    skip: LineSkip,
}

impl LineWrapSettings {
    const OFF: Self = Self {
        trigger: LineWrapTrigger::Disabled,
        skip: LineSkip::Auto(WritingDirection::TopDown),
    };
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
enum LineWrapTrigger {
    Disabled,
    Manual,
    #[default]
    Auto,
    AllowedChars(Vec<String>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
enum LineSkip {
    Static(Vec2),
    Auto(WritingDirection),
}

impl Default for LineSkip {
    fn default() -> Self {
        LineSkip::Auto(WritingDirection::TopDown)
    }
}
