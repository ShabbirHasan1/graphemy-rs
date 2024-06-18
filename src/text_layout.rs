use crate::character::{self, BoundingBoxResolveError, CharContext};
use crate::parsing::ParsedCharacter;
use crate::settings::FileSettings;
use resvg::usvg;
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
) -> Result<Vec<(character::Character, usvg::Transform)>, LayoutError> {
    let mut context = container_context.clone();
    context.container_size = pchars.len() as u32;

    let mut tf = usvg::Transform::identity();
    pchars
        .iter()
        .map(|p| {
            let char_tf = tf.clone();
            let mut char = character::Character::realize_from(&p, library, &context)?
                .ok_or(LayoutError::NoCharVariant)?;
            char.get_bb().map_err(|e| e.first().unwrap().clone())?;
            let next = char.next(&context).ok_or_else(|| LayoutError::NoCharNext)?;
            tf = tf.post_translate(next.0, next.1);
            context.incr_pos();
            println!("{context:?}");
            Ok((char, char_tf))
        })
        .collect()
}

/// Generates SVG data from a typeset character data produced by [typeset].
pub fn render(
    input: Vec<(character::Character, usvg::Transform)>,
    size: f32,
    settings: &FileSettings,
) -> Result<usvg::Tree, Vec<character::BoundingBoxResolveError>> {
    let root = usvg::Node::new(usvg::NodeKind::Group(usvg::Group::default()));

    let mut bbox = character::BoundingBox::default();

    for (mut char, tf) in input {
        let bb = char.get_bb()?;
        bbox = bbox.max(&bb.transform(&tf));
        match char.draw(&tf, settings) {
            Ok(char_node) => {
                root.append(char_node);
            }
            Err(e) => {
                println!("{e}");
            }
        }
    }

    let bb_with_margin = bbox.expand(5.0);
    let bb_size = bb_with_margin.size();
    let scale = (size / bb_size.0).min(size / bb_size.1);

    Ok(usvg::Tree {
        size: usvg::Size::from_wh(
            bb_with_margin.size().0 * scale,
            bb_with_margin.size().1 * scale,
        )
        .unwrap(),
        view_box: usvg::ViewBox {
            rect: usvg::NonZeroRect::from_ltrb(
                bb_with_margin.left,
                bb_with_margin.top,
                bb_with_margin.right,
                bb_with_margin.bottom,
            )
            .unwrap(),
            aspect: usvg::AspectRatio::default(),
        },
        root,
    })
}
