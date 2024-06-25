use crate::character::{self, BoundingBoxResolveError, CharContext};
use crate::parsing::ParsedCharacter;
use crate::settings::FileSettings;
use glam::f32::Affine2;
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
) -> Result<Vec<(character::Character, Affine2)>, LayoutError> {
    let mut context = container_context.clone();
    context.container_size = pchars.len() as u32;

    let mut tf = Affine2::IDENTITY;
    pchars
        .iter()
        .map(|p| {
            let char_tf = tf.clone();
            let mut char = character::Character::realize_from(&p, library, &context)?
                .ok_or(LayoutError::NoCharVariant)?;
            char.get_bb().map_err(|e| e.first().unwrap().clone())?;
            let next = char.next(&context).ok_or_else(|| LayoutError::NoCharNext)?;
            tf = tf * Affine2::from_translation(next);
            context.incr_pos();
            Ok((char, char_tf))
        })
        .collect()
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
