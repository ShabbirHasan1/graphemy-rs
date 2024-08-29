use crate::character::{self, BoundingBox, BoundingBoxResolveError, CharContext, Character};
use crate::parsing::ParsedCharacter;
use crate::settings::{FileSettings, WritingDirection};
use glam::f32::Affine2;
use glam::Vec2;
#[cfg(feature = "render")]
use resvg::tiny_skia::{self, Pixmap};
#[cfg(feature = "render")]
use resvg::usvg;
use serde::{Deserialize, Serialize};
use svg::node::element::SVG;
use thiserror::Error;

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

/// Resolves and sets the given characters.
pub fn typeset(
    pchars: &Vec<ParsedCharacter>,
    library: &character::CharLibrary,
    container_context: &CharContext,
    settings: &FileSettings,
    line_size: f32,
) -> (Vec<(character::Character, Affine2)>, Vec<LayoutError>) {
    let mut context = container_context.clone();
    context.container_size = pchars.len() as u32;

    let mut typesetter = Typesetter::new(line_size);

    for pch in pchars {
        typesetter.append(pch, library, &mut context, settings);
    }
    typesetter.finalize(&mut context, settings)
}

/// The state of the typesetting algorithm
struct Typesetter {
    /// The maximum dimension in the main writing direction for the linebreak algorithm
    line_size: f32,

    /// Stores the completed lines
    lines: Vec<Vec<(Character, Affine2)>>,
    /// The list of typesetting errors that ocurred
    errors: Vec<LayoutError>,

    /// The transform used for the next character in the line buffer
    line_tf: Affine2,
    /// The characters in the line currently being typeset
    line_buf: Vec<(Character, Affine2)>,
    /// The transform used for the next character in the word buffer
    word_tf: Affine2,
    /// The characters in the word currently being typeset
    word_buf: Vec<(ParsedCharacter, Character, Affine2)>,
}

impl Typesetter {
    /// Initializes the typesetter state
    fn new(line_size: f32) -> Self {
        Self {
            line_size,
            lines: Vec::new(),
            errors: Vec::new(),
            line_tf: Affine2::IDENTITY,
            line_buf: Vec::new(),
            word_tf: Affine2::IDENTITY,
            word_buf: Vec::new(),
        }
    }

    /// Commits the current line to the primary typesetting buffer, clearing the line buffer
    fn commit_line(&mut self, context: &mut CharContext) {
        self.lines.push(self.line_buf.drain(0..).collect());
        self.line_tf = Affine2::IDENTITY;
        context.incr_line();
    }

    /// Commits the current word to the line buffer, clearing the word buffer
    fn commit_word(&mut self) {
        self.line_buf.extend(
            self.word_buf
                .drain(0..)
                .map(|(_, ch, tf)| (ch, tf * self.line_tf)),
        );
        self.line_tf = self.word_tf * self.line_tf;
        self.word_tf = Affine2::IDENTITY;
    }

    /// Appends a character to the typesetter
    fn append(
        &mut self,
        pch: &ParsedCharacter,
        library: &character::CharLibrary,
        context: &mut CharContext,
        settings: &FileSettings,
    ) {
        if !["__blank", "__newline"].contains(&pch.name.as_str()) {
            let char_tf = self.word_tf.clone();
            match typeset_one(pch, library, &context, settings) {
                Ok((ch, next)) => {
                    self.word_tf = self.word_tf * Affine2::from_translation(next);
                    context.incr_pos();
                    self.word_buf.push((pch.clone(), ch, char_tf))
                }
                Err(e) => self.errors.push(e),
            }
        }
        if settings.line_wrap.trigger.can_break(&pch.name) {
            let word_bb = self
                .word_buf
                .iter_mut()
                .map(|(_, ch, tf)| ch.get_bb().unwrap_or_default().transform(tf))
                .reduce(|a, b| a.max(&b))
                .unwrap_or_default()
                .transform(&self.line_tf);
            if word_bb.in_direction(&settings.main_direction).abs() > self.line_size {
                self.commit_line(context);
                self.word_tf = Affine2::IDENTITY;
                self.word_buf = self
                    .word_buf
                    .iter_mut()
                    .filter_map(|(pch, _, _)| {
                        let char_tf = self.word_tf.clone();
                        match typeset_one(&pch, library, &context, settings) {
                            Ok((ch, next)) => {
                                self.word_tf = self.word_tf * Affine2::from_translation(next);
                                context.incr_pos();
                                Some((pch.clone(), ch, char_tf))
                            }
                            Err(e) => {
                                self.errors.push(e);
                                None
                            }
                        }
                    })
                    .collect();
            }
            self.commit_word();
        }
        if pch.name == "__newline" {
            println!("committing at newline");
            self.commit_line(context);
        }
    }

    /// Finalizes the typesetting results, laying out the lines using the configured line offset mode
    fn finalize(
        mut self,
        context: &mut CharContext,
        settings: &FileSettings,
    ) -> (Vec<(character::Character, Affine2)>, Vec<LayoutError>) {
        self.commit_word();
        self.commit_line(context);
        match &settings.line_wrap.skip {
            LineSkip::Static(offset) => {
                let mut main_tf = Affine2::IDENTITY;
                let chars = self
                    .lines
                    .into_iter()
                    .flat_map(|line| {
                        let chars = line
                            .into_iter()
                            .map(|(ch, tf)| (ch, main_tf * tf))
                            .collect::<Vec<_>>();
                        main_tf = Affine2::from_translation(*offset) * main_tf;
                        chars
                    })
                    .collect();
                (chars, self.errors)
            }
            LineSkip::Auto(dir, margin) => {
                let mut main_tf = Affine2::IDENTITY;
                let mut prev_line_bb: Option<BoundingBox> = None;
                let chars = self
                    .lines
                    .into_iter()
                    .flat_map(|mut line| {
                        let cur_line_bb = line
                            .iter_mut()
                            .map(|(ch, tf)| ch.get_bb().unwrap_or_default().transform(tf))
                            .reduce(|a, b| a.max(&b))
                            .unwrap_or_default();
                        let offset = match &prev_line_bb {
                            None => Vec2::ZERO,
                            Some(bb) => {
                                (cur_line_bb.in_direction(&dir.opposite())
                                    + bb.in_direction(dir)
                                    + margin)
                                    * dir.to_vec()
                            }
                        };
                        prev_line_bb = Some(cur_line_bb);
                        main_tf = Affine2::from_translation(offset) * main_tf;
                        line.into_iter()
                            .map(|(ch, tf)| (ch, main_tf * tf))
                            .collect::<Vec<_>>()
                    })
                    .collect();
                (chars, self.errors)
            }
        }
    }
}

/// Resolves one character and its next character
fn typeset_one(
    pch: &ParsedCharacter,
    library: &character::CharLibrary,
    context: &CharContext,
    settings: &FileSettings,
) -> Result<(character::Character, Vec2), LayoutError> {
    let mut ch = character::Character::realize_from(&pch, library, &context, settings)?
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

#[cfg(feature = "render")]
/// Renders the SVG data to a raster image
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

/// Settings for the line breaking algorithm
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LineWrapSettings {
    pub trigger: LineWrapTrigger,
    pub skip: LineSkip,
}

/// When to trigger a line break
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub enum LineWrapTrigger {
    /// Never breaks, even on newlines
    Disabled,
    /// Only breaks on explicit newlines
    Manual,
    /// Breaks on newlines and spaces
    #[default]
    Auto,
    /// Breaks after any character from a list
    AllowedChars(Vec<String>),
}

impl LineWrapTrigger {
    /// Returns `true` if an automatic linebreak can be placed after the given character
    fn can_break(&self, char_name: &str) -> bool {
        match self {
            Self::Disabled => false,
            Self::Manual => char_name == "__newline",
            Self::Auto => char_name == "__newline" || char_name == "__blank",
            Self::AllowedChars(chars) => {
                chars
                    .iter()
                    .map(|s| s == char_name)
                    .fold(false, |a, b| a || b)
                    || char_name == "__newline"
            }
        }
    }

    /// Initializes a trigger setting from a combo box list index
    pub fn from_index(idx: usize) -> Self {
        match idx {
            0 => Self::Disabled,
            1 => Self::Manual,
            2 => Self::Auto,
            3 => Self::AllowedChars(vec!["__blank".to_string(), "__newline".to_string()]),
            _ => Self::Disabled,
        }
    }

    /// Returns the index in the settings combo box
    pub fn to_index(&self) -> usize {
        match self {
            Self::Disabled => 0,
            Self::Manual => 1,
            Self::Auto => 2,
            Self::AllowedChars(_) => 3,
        }
    }
}

/// Settings for determining the position of the next line
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum LineSkip {
    /// Offsets each line by the given constant amount
    Static(Vec2),
    /// Determines the offset automatically based on the extents of the bounding boxes in the given direction
    Auto(WritingDirection, f32),
}

impl Default for LineSkip {
    fn default() -> Self {
        LineSkip::Auto(WritingDirection::TopDown, 2.0)
    }
}

impl LineSkip {
    /// Initializes a lineskip setting from a combo box list index
    pub fn from_index(idx: usize) -> Self {
        match idx {
            0 => Self::Static((0.0, 0.0).into()),
            1 => Self::Auto(WritingDirection::TopDown, 2.0),
            _ => Self::Static((0.0, 0.0).into()),
        }
    }

    /// Returns the index in the settings combo box
    pub fn to_index(&self) -> usize {
        match self {
            Self::Static(_) => 0,
            Self::Auto(_, _) => 1,
        }
    }
}
