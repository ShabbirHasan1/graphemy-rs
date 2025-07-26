use glam::Affine2;
use thiserror::Error;

use crate::{
    character::{BoundingBoxResolveError, CharContext, CharLibrary, Character},
    layout::{
        render::{self, RenderSettings},
        typeset::typeset,
        LayoutError, TypesetSettings,
    },
    parsing::{CharParser, ParseError, ParserInst, ParserRuleFilter},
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
pub struct Engine<'a> {
    /// The character library
    library: CharLibrary,
    /// The compiled parser definition
    parser: ParserInst,
    /// File settings
    settings: FileSettings,
    #[cfg(feature = "render")]
    resvg_options: resvg::usvg::Options<'a>,
}

impl<'a> TryFrom<&std::path::PathBuf> for Engine<'a> {
    type Error = EngineError;
    fn try_from(value: &std::path::PathBuf) -> Result<Self, Self::Error> {
        let loaded = SaveFile::load(value)?;
        Self::try_from(loaded)
    }
}

impl<'a> TryFrom<SaveFile> for Engine<'a> {
    type Error = EngineError;
    fn try_from(value: SaveFile) -> Result<Self, Self::Error> {
        let parser =
            ParserInst::compile(&value.parser, &value.characters).map_err(EngineError::Compile)?;
        Ok(Self {
            library: value.characters,
            parser,
            settings: value.settings,
            #[cfg(feature = "render")]
            resvg_options: Default::default(),
        })
    }
}

impl<'a> TryFrom<(CharLibrary, CharParser, FileSettings)> for Engine<'a> {
    type Error = EngineError;
    fn try_from(value: (CharLibrary, CharParser, FileSettings)) -> Result<Self, Self::Error> {
        let parser = ParserInst::compile(&value.1, &value.0).map_err(EngineError::Compile)?;
        Ok(Self {
            library: value.0,
            parser,
            settings: value.2,
            #[cfg(feature = "render")]
            resvg_options: Default::default(),
        })
    }
}

impl<'a> Engine<'a> {
    /// Accesses the file settings of the loaded savefile
    pub fn settings(&self) -> &FileSettings {
        &self.settings
    }

    /// Parses the input text to graphemy's hierarchical character representation
    pub fn parse(&self, input: &str) -> Result<Vec<crate::parsing::ParsedCharacter>, EngineError> {
        self.parser
            .parse(input, ParserRuleFilter::None)
            .map_err(|e| e.into())
    }

    /// Parses the input text and typesets characters, but does not draw them to SVG
    pub fn typeset(
        &self,
        input: &str,
        typeset_settings: TypesetSettings,
    ) -> Result<Vec<(Character, Affine2)>, EngineError> {
        let parsed = self.parser.parse(input, ParserRuleFilter::None)?;
        let (typeset, typeset_err) = typeset(
            &self.library,
            &mut CharContext::new(&parsed),
            &self.settings,
            typeset_settings,
        );
        if let Some(e) = typeset_err.into_iter().next() {
            Err(e)?;
        }
        Ok(typeset)
    }

    /// Renders the specified input text to SVG
    pub fn render(
        &self,
        input: &str,
        typeset_settings: TypesetSettings,
        settings: RenderSettings,
    ) -> Result<svg::Document, EngineError> {
        let typeset = self.typeset(input, typeset_settings)?;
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
        typeset_settings: TypesetSettings,
        settings: RenderSettings,
    ) -> Result<Pixmap, EngineError> {
        let render_svg = self.render(input, typeset_settings, settings)?;
        Ok(render::pixels(&render_svg, &self.resvg_options))
    }
}
