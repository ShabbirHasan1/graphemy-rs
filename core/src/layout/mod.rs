pub mod linebreak;
pub mod render;
pub mod typeset;

use thiserror::Error;

use crate::character::BoundingBoxResolveError;

/// Errors in the typesetting engine
#[derive(Debug, Error, Clone)]
pub enum LayoutError {
    #[error("no matching character variant")]
    NoCharVariant,
    #[error("no next character position")]
    NoCharNext,
    #[error("could not resolve bounding box: {0}")]
    BoundingBox(#[from] BoundingBoxResolveError),
}
