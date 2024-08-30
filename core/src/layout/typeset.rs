use crate::character::{BoundingBox, CharContext, CharLibrary, Character};
use crate::parsing::ParsedCharacter;
use crate::settings::FileSettings;

use glam::f32::{Affine2, Vec2};

use super::{linebreak::*, LayoutError};

/// Resolves and sets the given characters.
pub fn typeset(
    pchars: &Vec<ParsedCharacter>,
    library: &CharLibrary,
    container_context: &CharContext,
    settings: &FileSettings,
    line_size: f32,
) -> (Vec<(Character, Affine2)>, Vec<LayoutError>) {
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
        library: &CharLibrary,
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
    ) -> (Vec<(Character, Affine2)>, Vec<LayoutError>) {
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
    library: &CharLibrary,
    context: &CharContext,
    settings: &FileSettings,
) -> Result<(Character, Vec2), LayoutError> {
    let mut ch = Character::realize_from(&pch, library, &context, settings)?
        .ok_or(LayoutError::NoCharVariant)?;
    ch.get_bb().map_err(|e| e.first().unwrap().clone())?;
    let next = ch.next(&context).ok_or_else(|| LayoutError::NoCharNext)?;
    Ok((ch, next))
}
