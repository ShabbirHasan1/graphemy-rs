use rhai::{CustomType, TypeBuilder};
use rhai::{Engine, ParseError, Scope, AST};
use std::collections::HashMap;
use thiserror::Error;

use super::ParsedCharacter;

mod syntax;

#[derive(Debug, Clone, Error)]
pub enum ScriptError {
    #[error("error parsing script: {0}")]
    RhaiParse(#[from] ParseError),
}

pub(super) struct ScriptParser {
    engine: Engine,
    compiled: AST,
}

impl TryFrom<&str> for ScriptParser {
    type Error = ScriptError;
    fn try_from(value: &str) -> Result<Self, Self::Error> {
        let mut engine = Engine::new();
        engine
            .build_type::<RhaiParsedCharacter>()
            .build_type::<RhaiParseResult>()
            .disable_symbol("eval")
            .set_max_expr_depths(32, 32);
        syntax::register_parser_decl(&mut engine)?;
        syntax::register_match(&mut engine)?;
        syntax::register_lookahead(&mut engine)?;
        syntax::register_rewind(&mut engine)?;
        syntax::register_class(&mut engine)?;
        let compiled = engine.compile(value)?;
        Ok(Self { engine, compiled })
    }
}

impl ScriptParser {
    pub fn parse(&self, input: &str) -> Option<(ParsedCharacter, usize)> {
        match self
            .engine
            .call_fn::<RhaiParseResult>(
                &mut Scope::new(),
                &self.compiled,
                "main",
                (input.to_string(),),
            )
            .map(|res| res.into())
        {
            Ok(res) => Some(res),
            Err(e) => {
                println!("rhai error: {e}");
                None
            }
        }
    }
}

#[derive(Debug, Clone, CustomType)]
#[rhai_type(name = "ParsedCharacter", extra = Self::build_extra)]
struct RhaiParsedCharacter {
    /// The name of the character
    pub name: String,
    /// Contents of any components of the character
    pub content: HashMap<String, Vec<RhaiParsedCharacter>>,
}

impl RhaiParsedCharacter {
    fn new(name: String) -> Self {
        Self {
            name,
            content: HashMap::new(),
        }
    }

    fn from_char(name: char) -> Self {
        Self {
            name: name.to_string(),
            content: HashMap::new(),
        }
    }

    fn add(&mut self, slot_name: String, character: RhaiParsedCharacter) {
        match self.content.get_mut(&slot_name) {
            Some(v) => v.push(character),
            None => {
                self.content.insert(slot_name, vec![character]);
            }
        }
    }

    fn add_str(&mut self, slot_name: String, name: String) {
        match self.content.get_mut(&slot_name) {
            Some(v) => v.push(Self::new(name)),
            None => {
                self.content.insert(slot_name, vec![Self::new(name)]);
            }
        }
    }

    /// dummy function to allow doing `ch.try_add(match ...)` with something that doesn't match
    fn add_empty(&mut self, _slot_name: String, _name: ()) {}

    fn build_extra(builder: &mut TypeBuilder<Self>) {
        builder.with_fn("new_char", Self::new);
        builder.with_fn("new_char", Self::from_char);
        builder.with_fn("add", Self::add);
        builder.with_fn("add", Self::add_str);
        builder.with_fn("try_add", Self::add);
        builder.with_fn("try_add", Self::add_str);
        builder.with_fn("try_add", Self::add_empty);
    }
}

impl From<RhaiParsedCharacter> for ParsedCharacter {
    fn from(value: RhaiParsedCharacter) -> Self {
        Self {
            name: value.name,
            content: value
                .content
                .into_iter()
                .map(|(slot_name, content)| {
                    (
                        slot_name,
                        content
                            .into_iter()
                            .map(|c| ParsedCharacter::from(c))
                            .collect::<Vec<_>>()
                            .into(),
                    )
                })
                .collect(),
        }
    }
}

#[derive(Debug, Clone, CustomType)]
#[rhai_type(name = "ParseResult", extra = Self::build_extra)]
struct RhaiParseResult {
    char: RhaiParsedCharacter,
    len: usize,
}

impl RhaiParseResult {
    fn new(char: RhaiParsedCharacter, len: i64) -> Self {
        Self {
            char,
            len: len as usize,
        }
    }

    fn build_extra(builder: &mut TypeBuilder<Self>) {
        builder.with_fn("parse_result", Self::new);
    }
}

impl From<RhaiParseResult> for (ParsedCharacter, usize) {
    fn from(value: RhaiParseResult) -> Self {
        (value.char.into(), value.len)
    }
}
