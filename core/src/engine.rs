use thiserror::Error;

use crate::{
    character::{BoundingBoxResolveError, CharContext, CharLibrary},
    parsing::{ParseError, ParserInst},
    save::LoadError,
    settings::FileSettings,
    text_layout::{render, typeset, LayoutError},
    SaveFile,
};

#[cfg(feature = "render")]
use crate::text_layout::render_pixels;
#[cfg(feature = "render")]
use resvg::tiny_skia::Pixmap;

#[derive(Debug, Error)]
pub enum EngineError {
    #[error("error loading file: {0}")]
    Load(#[from] LoadError),
    #[error("error compiling parser: {0}")]
    Compile(ParseError),
    #[error("error parsing input: {0}")]
    Parse(#[from] ParseError),
    #[error("error in typesetting: {0}")]
    Typeset(#[from] LayoutError),
    #[error("error in rendering: {0}")]
    Render(#[from] BoundingBoxResolveError),
}

/// A graphemy typesetting engine; This reflects [SaveFile] with the parser rules compiled to allow more efficient batch processing
pub struct Engine {
    /// The character library
    library: CharLibrary,
    /// The compiled parser definition
    parser: ParserInst,
    /// File settings
    settings: FileSettings,
}

impl TryFrom<&std::path::PathBuf> for Engine {
    type Error = EngineError;
    fn try_from(value: &std::path::PathBuf) -> Result<Self, Self::Error> {
        let loaded = SaveFile::load(value)?;
        Self::try_from(loaded)
    }
}

impl TryFrom<SaveFile> for Engine {
    type Error = EngineError;
    fn try_from(value: SaveFile) -> Result<Self, Self::Error> {
        Ok(Self {
            library: value.characters,
            parser: ParserInst::try_from(&value.parser).map_err(|e| EngineError::Compile(e))?,
            settings: value.settings,
        })
    }
}

impl Engine {
    /// Renders the specified input text to SVG
    pub fn render(
        &self,
        input: &str,
        size: f32,
        line_size: f32,
        comment: Option<&str>,
    ) -> Result<svg::Document, EngineError> {
        let parsed = self.parser.parse(input, "")?;
        let (typeset, typeset_err) = typeset(
            &parsed,
            &self.library,
            &CharContext::default(),
            &self.settings,
            line_size,
        );
        if let Some(e) = typeset_err.into_iter().next() {
            Err(e)?;
        }
        let comment_int = if let Some(cmt) = comment { cmt } else { input };
        Ok(render(typeset, size, comment_int, &self.settings)
            .map_err(|e| e.first().unwrap().clone())?)
    }

    /// Renders the specified input text to a raster image
    #[cfg(feature = "render")]
    pub fn render_pixels(
        &self,
        input: &str,
        size: f32,
        line_size: f32,
        comment: Option<&str>,
    ) -> Result<Pixmap, EngineError> {
        let render_svg = self.render(input, size, line_size, comment)?;
        Ok(render_pixels(&render_svg))
    }
}
