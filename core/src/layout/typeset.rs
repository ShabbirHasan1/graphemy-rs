use crate::character::{BoundingBox, CharContext, CharLibrary, Character, UnresolvedChar};
use crate::layout::{TypesetAlignment, TypesetSettings};
use crate::parsing::ParsedCharacter;
use crate::settings::{FileSettings, WritingDirection};

use glam::f32::{Affine2, Vec2};

use super::{linebreak::*, LayoutError};

/// Resolves and sets the given characters.
pub fn typeset<'s, 'c>(
    library: &'s CharLibrary,
    context: &'c mut CharContext<'c>,
    settings: &'s FileSettings,
    typeset_settings: TypesetSettings,
) -> (Vec<(Character<'s>, Affine2)>, Vec<LayoutError>) {
    let mut typesetter = Typesetter::new(settings, typeset_settings, context);

    typesetter.run(library);
    typesetter.finalize(settings)
}

/// A container struct to work with typeset words more easily
struct Word<'s>(Vec<(Character<'s>, Affine2)>);

impl<'s> std::ops::Mul<Affine2> for Word<'s> {
    type Output = Word<'s>;
    fn mul(self, rhs: Affine2) -> Self::Output {
        Word(self.0.into_iter().map(|(ch, tf)| (ch, tf * rhs)).collect())
    }
}

/// The state of the typesetting algorithm
struct Typesetter<'s, 'c> {
    /// The file settings of the project used to typeset this text
    settings: &'s FileSettings,
    /// The typeset settings for this run
    typeset_settings: TypesetSettings,

    /// The character context being typeset
    context: &'c mut CharContext<'c>,

    /// Stores the completed lines
    lines: Vec<Vec<Word<'s>>>,
    /// The list of typesetting errors that ocurred
    errors: Vec<LayoutError>,

    line_start: Vec2,
    /// The transform used for the next character in the line buffer
    line_tf: Affine2,
    /// The characters in the line currently being typeset
    line_buf: Vec<Word<'s>>,
    /// The transform used for the next character in the word buffer
    word_tf: Affine2,
    /// The characters in the word currently being typeset
    word_buf: Word<'s>,

    /// The distance from the edge of the previous character's bounding box to the end of the line
    prev_overrun: f32,
}

impl<'s, 'c> Typesetter<'s, 'c> {
    /// Initializes the typesetter state
    fn new(
        settings: &'s FileSettings,
        typeset_settings: TypesetSettings,
        context: &'c mut CharContext<'c>,
    ) -> Self {
        Self {
            settings,
            typeset_settings,
            context,
            lines: Vec::new(),
            errors: Vec::new(),
            line_start: Vec2::ZERO,
            line_tf: Affine2::IDENTITY,
            line_buf: Vec::new(),
            word_tf: Affine2::IDENTITY,
            word_buf: Word(Vec::new()),
            prev_overrun: 0.0,
        }
    }

    /// Runs the typesetter. This intended to eventually support typesetting multiple paragraphs and is
    /// therefore separate from [Typesetter::finalize]
    fn run(&mut self, library: &'s CharLibrary) {
        while !self.context.end() {
            self.advance(library);
        }
    }

    /// Gets the current writing direction, respecting the boustrophedon setting
    fn direction(&self) -> WritingDirection {
        if self.settings.boustrophedon && (self.context.line() % 2 == 1) {
            self.settings.main_direction.opposite()
        } else {
            self.settings.main_direction.clone()
        }
    }

    /// Commits the current line to the primary typesetting buffer, clearing the line buffer
    fn commit_line(&mut self, overrun: Option<f32>) {
        if self.line_buf.len() == 0 {
            return;
        }
        let adjust_fn: Box<dyn Fn(usize) -> Affine2> = match self.typeset_settings.align {
            TypesetAlignment::Min => Box::new(|_| Affine2::IDENTITY),
            TypesetAlignment::Max => {
                let tf =
                    Affine2::from_translation(self.direction().to_vec() * -overrun.unwrap_or(0.0));
                Box::new(move |_| tf)
            }
            TypesetAlignment::Center => {
                let tf = Affine2::from_translation(
                    self.direction().to_vec() * -overrun.unwrap_or(0.0) * 0.5,
                );
                Box::new(move |_| tf)
            }
            TypesetAlignment::Justify => {
                let space_adjust = if let Some(overrun) = overrun {
                    let space_adjust_perfect = -overrun / (self.line_buf.len() - 1) as f32;
                    space_adjust_perfect.clamp(
                        self.settings.justify.max_squeeze(),
                        self.settings.justify.max_stretch(),
                    )
                } else {
                    0.0
                };
                let adjust_vec = self.direction().to_vec() * space_adjust;
                Box::new(move |idx| Affine2::from_translation(idx as f32 * adjust_vec))
            }
        };
        self.lines.push(
            self.line_buf
                .drain(0..)
                .enumerate()
                .map(|(idx, word)| word * adjust_fn(idx))
                .collect(),
        );
        if self.settings.boustrophedon && self.context.line() % 2 == 0 {
            let startpoint = self.settings.main_direction.to_vec()
                * self
                    .typeset_settings
                    .area
                    .width(&self.settings.main_direction);
            self.line_tf = Affine2::from_translation(startpoint);
            self.line_start = startpoint;
        } else {
            self.line_tf = Affine2::IDENTITY;
            self.line_start = Vec2::ZERO;
        }
    }

    /// Commits the current word to the line buffer, clearing the word buffer
    fn commit_word(&mut self) {
        if self.word_buf.0.len() == 0 {
            return;
        }
        self.line_buf.push(Word(
            self.word_buf
                .0
                .drain(0..)
                .map(|(ch, tf)| (ch, tf * self.line_tf))
                .collect(),
        ));
        let space = Affine2::from_translation(
            self.direction().to_vec() * self.settings.justify.default_space,
        );
        self.line_tf = space * self.word_tf * self.line_tf;
        self.word_tf = Affine2::IDENTITY;
    }

    /// Appends a character to the typesetter
    fn advance(&mut self, library: &'s CharLibrary) {
        let pch = self.context.current().unwrap();
        // flags for how to advance the context to avoid borrow checker issues
        let mut start_word = false;
        let mut reset_word = false;
        let mut next_line = false;
        let is_newline = pch.name == "__newline";
        let is_blank = pch.name == "__blank";
        if !(is_newline || is_blank) {
            let char_tf = self.word_tf;
            match typeset_one(pch, library, self.context, self.settings) {
                Ok((ch, next)) => {
                    self.word_tf *= Affine2::from_translation(next);
                    self.word_buf.0.push((ch, char_tf))
                }
                Err(e) => self.errors.push(e),
            }
        }
        let can_break_at_end = match self.settings.line_wrap.trigger {
            LineWrapTrigger::Disabled | LineWrapTrigger::Manual => false,
            _ => true,
        };
        let can_break = self.settings.line_wrap.trigger.can_break(&pch.name)
            || (self.context.end() && can_break_at_end);
        if can_break {
            let word_bb = self
                .word_buf
                .0
                .iter()
                .map(|(ch, tf)| ch.get_bb().transform(tf))
                .reduce(|a, b| a.max(&b))
                .unwrap_or_default()
                .transform(&self.line_tf);
            let overrun = self.typeset_settings.area.word_overrun(
                &word_bb,
                &self.direction(),
                &self.line_start,
            );
            if overrun > 0.0 {
                // if the word is an entire line or can be squeezed in, commit it anyway
                let can_squeeze = matches!(self.typeset_settings.align, TypesetAlignment::Justify)
                    && overrun
                        < (self.line_buf.len() as f32 * self.settings.justify.max_squeeze().abs());
                if self.context.line_pos() == 0 || can_squeeze {
                    self.commit_word();
                    start_word = true;
                    if matches!(self.typeset_settings.align, TypesetAlignment::Justify) {
                        self.commit_line(if can_squeeze { Some(overrun) } else { None });
                    } else {
                        self.commit_line(Some(overrun));
                    }
                } else {
                    self.commit_line(Some(self.prev_overrun));
                }
                next_line = true;
                // if the word isn't an entire line, reset
                if !start_word {
                    self.word_tf = Affine2::IDENTITY;
                    self.word_buf.0.clear();
                    reset_word = true;
                }
            } else {
                self.commit_word();
                start_word = true;
            }
            self.prev_overrun = overrun;
        }
        if is_newline && !next_line {
            if matches!(self.typeset_settings.align, TypesetAlignment::Justify) {
                self.commit_line(None);
            } else {
                self.commit_line(Some(self.prev_overrun));
            }
            next_line = true;
            start_word = true;
        }
        // advance context state at the end
        if reset_word {
            self.context.reset_word();
        } else {
            self.context.advance();
            if start_word {
                self.context.start_word();
            }
        }
        if next_line {
            self.context.new_line();
        }
    }

    /// Finalizes the typesetting results, laying out the lines using the configured line offset mode
    fn finalize(
        mut self,
        settings: &FileSettings,
    ) -> (Vec<(Character<'s>, Affine2)>, Vec<LayoutError>) {
        self.commit_word();
        if matches!(self.typeset_settings.align, TypesetAlignment::Justify) {
            self.commit_line(None);
        } else {
            self.commit_line(Some(self.prev_overrun));
        }
        match &settings.line_wrap.skip {
            LineSkip::Static(offset) => {
                let mut main_tf = Affine2::IDENTITY;
                let chars = self
                    .lines
                    .into_iter()
                    .flat_map(|line| {
                        let chars = line
                            .into_iter()
                            .flat_map(|word| (word * main_tf).0)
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
                            .flat_map(|word| {
                                word.0.iter().map(|(ch, tf)| ch.get_bb().transform(tf))
                            })
                            .reduce(|a, b| a.max(&b))
                            .unwrap_or_default();
                        let offset = match &prev_line_bb {
                            None => Vec2::ZERO,
                            Some(bb) => {
                                (cur_line_bb.in_direction(&dir.opposite()).abs()
                                    + bb.in_direction(dir).abs()
                                    + margin)
                                    * dir.to_vec()
                            }
                        };
                        prev_line_bb = Some(cur_line_bb);
                        main_tf = Affine2::from_translation(offset) * main_tf;
                        line.into_iter()
                            .flat_map(|word| (word * main_tf).0)
                            .collect::<Vec<_>>()
                    })
                    .collect();
                (chars, self.errors)
            }
        }
    }
}

/// Resolves one character and its next character
fn typeset_one<'s>(
    pch: &ParsedCharacter,
    library: &'s CharLibrary,
    context: &CharContext,
    settings: &'s FileSettings,
) -> Result<(Character<'s>, Vec2), LayoutError> {
    let ch = UnresolvedChar::realize_from(pch, library, context, settings, None)?
        .ok_or(LayoutError::NoCharVariant)?
        .resolve(None)
        .map_err(|v| v.iter().next().unwrap().clone())?;
    let next = ch.next(context).ok_or(LayoutError::NoCharNext)?;
    Ok((ch, next))
}
