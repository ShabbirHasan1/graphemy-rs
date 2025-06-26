use egui::{Layout, UiBuilder};
use graphemy::{
    layout::linebreak::LineSkip, parsing::ParserRule, save::metadata::SaveMetadata,
    settings::WritingDirection, SaveFile,
};

use crate::util::GmyWidgets;

#[derive(Debug, Clone)]
/// Character groups for templates
pub enum TemplateChars {
    Alphabet(String),
    Abugida {
        vowels: String,
        consonants: String,
    },
    Syllables {
        vowels: String,
        initial: String,
        coda: String,
    },
}

/// States of the template wizard
pub enum TemplateWizard {
    Start,
    InputLetters(TemplateChars),
    Finalize {
        chars: TemplateChars,
        main_direction: WritingDirection,
        line_direction: WritingDirection,
        metadata: SaveMetadata,
    },
}

/// Results of updating the template wizard
pub enum TemplateWizardResult {
    /// nothing to do
    Nothing,
    /// file creation was cancelled
    Cancel,
    /// file creation was completed
    Finalized(SaveFile),
}

impl TemplateWizard {
    pub fn show(&mut self, ctx: &egui::Context) -> TemplateWizardResult {
        let mut ret = TemplateWizardResult::Nothing;
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.allocate_new_ui(
                UiBuilder::new()
                    .layout(Layout::top_down(egui::Align::Min))
                    .max_rect(egui::Rect::from_center_size(
                        ui.max_rect().center(),
                        egui::vec2(500.0, 500.0),
                    )),
                |ui| match self {
                    Self::Start => {
                        ui.heading("Select Parser Template");
                        ui.label(egui::RichText::new("or none").weak().size(10.0));
                        ui.group(|ui| {
                            ui.heading("No Template");
                            ui.label("skip the template wizard");
                            ui.with_layout(Layout::right_to_left(egui::Align::Min), |ui| {
                                if ui.button("Select").clicked() {
                                    ret = TemplateWizardResult::Finalized(SaveFile::default());
                                }
                            });
                        });
                        ui.group(|ui| {
                            ui.heading("Alphabet");
                            ui.label("a basic parser without any hierarchical structure");
                            ui.with_layout(Layout::right_to_left(egui::Align::Min), |ui| {
                                if ui.button("Select").clicked() {
                                    *self = Self::InputLetters(TemplateChars::Alphabet(String::new()));
                                }
                            });
                        });
                        ui.group(|ui| {
                            ui.heading("Abugida");
                            ui.label("parses consonant-vowel pairs, attaching vowels to consonants");
                            ui.with_layout(Layout::right_to_left(egui::Align::Min), |ui| {
                                if ui.button("Select").clicked() {
                                    *self = Self::InputLetters(TemplateChars::Abugida{vowels: String::new(), consonants: String::new()});
                                }
                            });
                        });
                        ui.group(|ui| {
                            ui.heading("Syllable Blocks");
                            ui.label("parses (C)V(C) syllables and slots them into syllable block characters");
                            ui.with_layout(Layout::right_to_left(egui::Align::Min), |ui| {
                                if ui.button("Select").clicked() {
                                    *self = Self::InputLetters(TemplateChars::Syllables { vowels: String::new(), initial: String::new(), coda: String::new()});
                                }
                            });
                        });
                        if ui.button("Cancel").clicked() {
                            ret = TemplateWizardResult::Cancel;
                        }
                    }
                    Self::InputLetters(chars) => {
                        ui.heading("Define Characters");
                        ui.label(egui::RichText::new("space separated lists").weak().size(10.0));
                        match chars {
                            TemplateChars::Alphabet(letters) => {
                                ui.group(|ui| {
                                    char_entry_field(letters, "Characters", ui);
                                });
                            }
                            TemplateChars::Abugida { vowels, consonants } => {
                                ui.group(|ui| {
                                    char_entry_field(vowels, "Vowels", ui);
                                });
                                ui.group(|ui| {
                                    char_entry_field(consonants, "Consonants", ui);
                                });
                            }
                            TemplateChars::Syllables { vowels, initial, coda } => {
                                ui.group(|ui| {
                                    char_entry_field(vowels, "Vowels", ui);
                                });
                                ui.group(|ui| {
                                    char_entry_field(initial, "Initial Consonants", ui);
                                });
                                ui.group(|ui| {
                                    char_entry_field(coda, "Coda Consonants", ui);
                                });
                            }
                        }
                        let mut next = false;
                        let mut back = false;
                        ui.horizontal(|ui| {
                            if ui.button("Back").clicked() {
                                back = true;
                            };
                            ui.with_layout(Layout::right_to_left(egui::Align::Min), |ui| {
                                if ui.button("Next").clicked() {
                                    next = true;
                                }
                            });
                        });
                        if next {
                            *self = Self::Finalize {
                                chars: chars.clone(),
                                main_direction: WritingDirection::LeftRight,
                                line_direction: WritingDirection::TopDown,
                                metadata: SaveMetadata::default()
                            };
                        } else if back {
                            *self = Self::Start;
                        }
                    }
                    Self::Finalize {
                        chars,
                        main_direction,
                        line_direction,
                        metadata,
                    } => {
                        ui.heading("Finalize");
                        ui.label(egui::RichText::new("metadata and writing direction").weak().size(10.0));
                        ui.group(|ui| {
                            labeled_text_field(&mut metadata.name, "Script Name", ui);
                            labeled_text_field(&mut metadata.native_name, "Native Name", ui);
                            labeled_text_field(&mut metadata.designer, "Designer", ui);
                            labeled_text_field(&mut metadata.license, "License", ui);
                            direction_selector(main_direction, "Writing Direction", ui);
                            direction_selector(line_direction, "Line Direction", ui);
                        });
                        let mut next = false;
                        let mut back = false;
                        ui.horizontal(|ui| {
                            if ui.button("Back").clicked() {
                                back = true;
                            };
                            ui.with_layout(Layout::right_to_left(egui::Align::Min), |ui| {
                                if ui.button("Finish").clicked() {
                                    next = true;
                                }
                            });
                        });
                        if next {
                            ret = self.make();
                        } else if back {
                            *self = Self::InputLetters(chars.clone());
                        }
                    }
                },
            );
        });
        ret
    }

    /// Creates the file
    fn make(&self) -> TemplateWizardResult {
        match self {
            Self::Finalize {
                chars,
                main_direction,
                line_direction,
                metadata,
            } => {
                let mut created = SaveFile::default();
                created.metadata = metadata.clone();
                created.settings.main_direction = main_direction.clone();
                created.settings.line_wrap.skip = LineSkip::Auto(line_direction.clone(), 2.0);
                let mut rule = ParserRule::new(graphemy::parsing::ParseRuleType::Ebnf);
                rule.spec = match chars {
                    TemplateChars::Alphabet(chars) => {
                        format!("char :: {chars} ;\n\nrule = [char] ;")
                    }
                    TemplateChars::Abugida { vowels, consonants } => {
                        let classes = format!("vowel :: {vowels} ;\ncons  :: {consonants} ;");
                        let rules = "rule = ( [cons] vowel -> vowel ) | [vowel] ;".to_string();
                        format!("{classes}\n\n{rules}")
                    }
                    TemplateChars::Syllables {
                        vowels,
                        initial,
                        coda,
                    } => {
                        let classes = format!("vowel   :: {vowels} ;\ninitial :: {initial} ;\ncoda    :: {coda} ;\nend     :: \" \" . , ;");
                        let rules = format!("syllable = \n    initial? -> initial\n    vowel    -> vowel\n    ( coda   -> coda >>( initial | end | \\Z ) )? ;");
                        format!("{classes}\n\n{rules}")
                    }
                };
                created.parser.rules.push(("main".to_string(), rule));
                TemplateWizardResult::Finalized(created)
            }
            _ => TemplateWizardResult::Nothing,
        }
    }
}

/// common logic for character group entry panels
fn char_entry_field(chars: &mut String, label: &str, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.fixed_width_label(label, 120.0);
        ui.add(egui::TextEdit::multiline(chars).desired_width(ui.available_width()));
    });
}

/// common logic for text fields on the metadata page
fn labeled_text_field(text: &mut String, label: &str, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.fixed_width_label(label, 120.0);
        ui.add(egui::TextEdit::singleline(text).desired_width(ui.available_width()));
    });
}

/// common logic for the main/line direction selector
fn direction_selector(dir: &mut WritingDirection, label: &str, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.fixed_width_label(label, 120.0);
        if ui
            .add_sized(
                (75.0, 18.0),
                egui::SelectableLabel::new(
                    matches!(dir, WritingDirection::LeftRight),
                    "Left to Right",
                ),
            )
            .clicked()
        {
            *dir = WritingDirection::LeftRight;
        }
        if ui
            .add_sized(
                (75.0, 18.0),
                egui::SelectableLabel::new(
                    matches!(dir, WritingDirection::RightLeft),
                    "Right to Left",
                ),
            )
            .clicked()
        {
            *dir = WritingDirection::RightLeft;
        }
        if ui
            .add_sized(
                (75.0, 18.0),
                egui::SelectableLabel::new(matches!(dir, WritingDirection::TopDown), "Top Down"),
            )
            .clicked()
        {
            *dir = WritingDirection::TopDown;
        }
        if ui
            .add_sized(
                (75.0, 18.0),
                egui::SelectableLabel::new(matches!(dir, WritingDirection::BottomUp), "Bottom Up"),
            )
            .clicked()
        {
            *dir = WritingDirection::BottomUp;
        }
    });
}
