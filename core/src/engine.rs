use thiserror::Error;

use crate::{
    character::{BoundingBoxResolveError, CharContext, CharLibrary},
    layout::{
        render::{self, RenderSettings},
        typeset::typeset,
        LayoutError,
    },
    parsing::{ParseError, ParserInst},
    save::LoadError,
    settings::FileSettings,
    SaveFile,
};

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
            parser: ParserInst::try_from(&value.parser).map_err(EngineError::Compile)?,
            settings: value.settings,
        })
    }
}

impl Engine {
    /// Accesses the file settings of the loaded savefile
    pub fn settings(&self) -> &FileSettings {
        &self.settings
    }

    /// Parses the input text to graphemy's hierarchical character representation
    pub fn parse(&self, input: &str) -> Result<Vec<crate::parsing::ParsedCharacter>, EngineError> {
        self.parser.parse(input, "").map_err(|e| e.into())
    }

    /// Renders the specified input text to SVG
    pub fn render(
        &self,
        input: &str,
        line_size: f32,
        settings: RenderSettings,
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
        Ok(render::svg(
            typeset,
            settings.fallback_comment(input.to_string()),
            &self.settings,
        )
        .map_err(|e| e.first().unwrap().clone())?)
    }

    /// Renders the specified input text to a raster image
    #[cfg(feature = "render")]
    pub fn render_pixels(
        &self,
        input: &str,
        line_size: f32,
        settings: RenderSettings,
    ) -> Result<Pixmap, EngineError> {
        let render_svg = self.render(input, line_size, settings)?;
        Ok(render::pixels(&render_svg))
    }
}
