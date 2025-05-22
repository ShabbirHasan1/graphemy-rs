//! *Graphemy* is a typesetting system designed for constructed languages which are difficult or impossible to implement using fonts.
//!
//! The entire data representation of writing system projects is exposed in [SaveFile], however users primarily wishing to use the typesetting engine
//! to typeset writing systems created in `graphemy_editor` should use the [Engine]:
//!
//! ```
//! # use graphemy::*;
//! # use std::path::PathBuf;
//! let engine = Engine::try_from(&PathBuf::from("../examples/yyrhxen.gmy")).unwrap();
//! let settings = RenderSettings {
//!     size: OutputSize::MaxRect(100.0, 100.0),
//!     margin: 5.0,
//!     comment: None,
//!     css_mode: false,
//! };
//! let svg = engine.render("yyrhxen", 100.0, settings).unwrap();
//! ```

pub mod character;
pub mod chart;
mod engine;
pub mod expression;
pub mod layout;
pub mod parsing;
pub mod save;
pub mod settings;

pub use engine::{Engine, EngineError};
pub use layout::render::{OutputSize, RenderSettings};
pub use save::SaveFile;
