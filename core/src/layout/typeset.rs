use crate::character::{BoundingBox, CharContext, CharLibrary, Character, UnresolvedChar};
use crate::parsing::ParsedCharacter;
use crate::settings::FileSettings;

use glam::f32::{Affine2, Vec2};

use super::{linebreak::*, LayoutError};

/// Resolves and sets the given characters.
pub fn typeset<'s>(
    library: &'s CharLibrary,
    context: &mut CharContext,
    settings: &FileSettings,
    line_size: f32,
) -> (Vec<(Character<'s>, Affine2)>, Vec<LayoutError>) {
    let mut typesetter = Typesetter::new(line_size);

    while !context.end() {
        typesetter.advance(library, context, settings);
    }
    typesetter.finalize(settings)
}

type Word<'s> = Vec<(Character<'s>, Affine2)>;

/// The state of the typesetting algorithm
struct Typesetter<'s> {
    /// The maximum dimension in the main writing direction for the linebreak algorithm
    line_size: f32,

    /// Stores the completed lines
    lines: Vec<Vec<Word<'s>>>,
    /// The list of typesetting errors that ocurred
    errors: Vec<LayoutError>,

    /// The transform used for the next character in the line buffer
    line_tf: Affine2,
    /// The characters in the line currently being typeset
    line_buf: Vec<Word<'s>>,
    /// The transform used for the next character in the word buffer
    word_tf: Affine2,
    /// The characters in the word currently being typeset
    word_buf: Word<'s>,
}

impl<'s> Typesetter<'s> {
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
    fn commit_line(&mut self) {
        self.lines.push(self.line_buf.drain(0..).collect());
        self.line_tf = Affine2::IDENTITY;
    }

    /// Commits the current word to the line buffer, clearing the word buffer
    fn commit_word(&mut self) {
        self.line_buf.push(
            self.word_buf
                .drain(0..)
                .map(|(ch, tf)| (ch, tf * self.line_tf))
                .collect(),
        );
        self.line_tf = self.word_tf * self.line_tf;
        self.word_tf = Affine2::IDENTITY;
    }

    /// Appends a character to the typesetter
    fn advance(
        &mut self,
        library: &'s CharLibrary,
        context: &mut CharContext,
        settings: &FileSettings,
    ) {
        let pch = context.current().unwrap();
        // flags for how to advance the context to avoid borrow checker issues
        let mut start_word = false;
        let mut reset_word = false;
        let mut next_line = false;
        if !["__blank", "__newline"].contains(&pch.name.as_str()) {
            let char_tf = self.word_tf;
            match typeset_one(pch, library, context, settings) {
                Ok((ch, next)) => {
                    self.word_tf *= Affine2::from_translation(next);
                    self.word_buf.push((ch, char_tf))
                }
                Err(e) => self.errors.push(e),
            }
        }
        if settings.line_wrap.trigger.can_break(&pch.name) {
            let word_bb = self
                .word_buf
                .iter_mut()
                .map(|(ch, tf)| ch.get_bb().transform(tf))
                .reduce(|a, b| a.max(&b))
                .unwrap_or_default()
                .transform(&self.line_tf);
            if word_bb.in_direction(&settings.main_direction).abs() > self.line_size {
                // if the word is an entire line, commit it anyway
                if context.line_pos() == 0 {
                    self.commit_word();
                    start_word = true;
                }
                self.commit_line();
                next_line = true;
                // if the word isn't an entire line, reset
                if context.line_pos() != 0 {
                    self.word_tf = Affine2::IDENTITY;
                    self.word_buf.clear();
                    reset_word = true;
                }
            } else {
                self.commit_word();
                start_word = true;
            }
        }
        if pch.name == "__newline" && !next_line {
            println!("committing at newline");
            self.commit_line();
            next_line = true;
            start_word = true;
        }
        // advance context state at the end
        if reset_word {
            context.reset_word();
        } else {
            if start_word {
                context.start_word();
            }
            context.advance();
        }
        if next_line {
            context.new_line();
        }
    }

    /// Finalizes the typesetting results, laying out the lines using the configured line offset mode
    fn finalize(
        mut self,
        settings: &FileSettings,
    ) -> (Vec<(Character<'s>, Affine2)>, Vec<LayoutError>) {
        self.commit_word();
        self.commit_line();
        match &settings.line_wrap.skip {
            LineSkip::Static(offset) => {
                let mut main_tf = Affine2::IDENTITY;
                let chars = self
                    .lines
                    .into_iter()
                    .flat_map(|line| {
                        let chars = line
                            .into_iter()
                            .flat_map(|word| word.into_iter().map(|(ch, tf)| (ch, main_tf * tf)))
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
                            .flat_map(|word| word.iter().map(|(ch, tf)| ch.get_bb().transform(tf)))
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
                            .flat_map(|word| word.into_iter().map(|(ch, tf)| (ch, main_tf * tf)))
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
    settings: &FileSettings,
) -> Result<(Character<'s>, Vec2), LayoutError> {
    let ch = UnresolvedChar::realize_from(pch, library, context, settings)?
        .ok_or(LayoutError::NoCharVariant)?
        .resolve()
        .map_err(|v| v.iter().next().unwrap().clone())?;
    let next = ch.next(context).ok_or(LayoutError::NoCharNext)?;
    Ok((ch, next))
}
