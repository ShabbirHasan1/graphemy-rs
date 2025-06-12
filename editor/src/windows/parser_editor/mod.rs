use std::cmp::Ordering;

use char_visualization::Visualize;
use graphemy::parsing::{self, NormalizationMode, ParseRuleType, ParsedCharacter};

use crate::{
    syntax,
    util::{self, modal_body, modal_buttons, GmyWidgets},
};
mod char_visualization;

/// The parser editor window state
pub struct ParserEditor {
    /// Whether the window is open
    pub open: bool,
    /// The currently displayed rule
    display_rule: Option<(String, String, parsing::ParseRuleType)>,
    /// The index of the selected rule
    sel_rule: Option<usize>,
    /// The string entered in the test field
    test_str: String,
    /// The output of the parser tester
    test_res: Vec<ParsedCharacter>,
    /// The parsing error, if any
    test_err: Option<String>,
    /// Enables the structure visualization
    visualize: bool,
    /// An attempted action canceled by the current rule being modified
    action: Option<ParserEditAction>,
    /// Whether the currently displayed rule has been modified
    modified: bool,
}

#[derive(Debug, Clone)]
/// Actions that may require confirmation in the parser editor
enum ParserEditAction {
    Select(usize),
    New(ParseRuleType),
    Swap(usize, usize),
}

impl Default for ParserEditor {
    fn default() -> Self {
        Self {
            open: false,
            display_rule: None,
            sel_rule: None,
            test_str: "".to_string(),
            test_res: Vec::new(),
            test_err: None,
            visualize: false,
            action: None,
            modified: false,
        }
    }
}

impl ParserEditor {
    /// Creates the parser editor window
    pub fn new() -> Self {
        Self {
            open: false,
            display_rule: None,
            sel_rule: None,
            test_str: "".to_string(),
            test_res: Vec::new(),
            test_err: None,
            visualize: false,
            action: None,
            modified: false,
        }
    }

    /// Clears the data in the parser editor
    pub fn clear(&mut self) {
        self.open = false;
        self.display_rule = None;
        self.sel_rule = None;
        self.test_str = "".to_string();
        self.test_res = Vec::new();
        self.modified = false
    }

    /// Selects a parser rule
    fn select(&mut self, idx: usize, parser: &parsing::CharParser, force: bool) {
        if self.modified && !force {
            self.action = Some(ParserEditAction::Select(idx))
        } else {
            if let Some((name, rule)) = parser.rules.get(idx) {
                self.display_rule = Some((name.to_string(), rule.spec.clone(), rule.rule_type));
                self.sel_rule = Some(idx);
            } else {
                self.display_rule = None;
                self.sel_rule = None;
            }
            self.modified = false;
        }
    }

    /// Creates a new rule
    fn new_rule(
        &mut self,
        rule_type: parsing::ParseRuleType,
        parser: &mut parsing::CharParser,
        force: bool,
    ) {
        if self.modified && !force {
            self.action = Some(ParserEditAction::New(rule_type))
        } else {
            let num_rules = parser.rules.len();
            parser.rules.push((
                format!("rule{}", num_rules),
                parsing::ParserRule::new(rule_type),
            ));
            self.select(num_rules, parser, true);
        }
    }

    /// Swaps two parser rules
    fn swap(&mut self, idx_a: usize, idx_b: usize, parser: &mut parsing::CharParser, force: bool) {
        if self.modified && !force {
            self.action = Some(ParserEditAction::Swap(idx_a, idx_b))
        } else {
            let temp = parser.rules.get(idx_a).unwrap().clone();
            *parser.rules.get_mut(idx_a).unwrap() = parser.rules.get(idx_b).unwrap().clone();
            *parser.rules.get_mut(idx_b).unwrap() = temp;
            self.select(idx_b, parser, force);
        }
    }

    /// Shows the rule selection side panel
    fn show_side_panel(
        &mut self,
        ui: &mut egui::Ui,
        parser: &mut parsing::CharParser,
    ) -> Option<usize> {
        let mut schedule_delete = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .max_width(ui.available_width())
            .max_height(ui.available_height() - 50.0)
            .show(ui, |ui| {
                ui.label("Preprocessing");
                ui.end_row();
                let mut norm_sel = parser.normalization.into();
                egui::ComboBox::new("norm_mode_sel", "").show_index(ui, &mut norm_sel, 3, |idx| {
                    NormalizationMode::from(idx).to_string()
                });
                ui.end_row();
                ui.separator();
                egui::Grid::new("parser_editor_side_grid")
                    .num_columns(1)
                    .striped(true)
                    .show(ui, |ui| {
                        for (idx, (name, _)) in parser.rules.iter().enumerate() {
                            let label = ui.add_sized(
                                (ui.available_width(), 18.0),
                                egui::SelectableLabel::new(self.sel_rule == Some(idx), name),
                            );
                            if label.clicked() {
                                self.select(idx, parser, false);
                            }
                            label.context_menu(|ui| {
                                if ui.small_button("Delete").clicked() {
                                    schedule_delete = Some(idx);
                                    ui.close_menu();
                                }
                            });
                            ui.end_row();
                        }
                    });
            });
        let num_rules = parser.rules.len();
        ui.horizontal(|ui| {
            if ui.button("b").on_hover_text("add new basic rule").clicked() {
                self.new_rule(ParseRuleType::SubString, parser, false);
            };
            if ui.button("r").on_hover_text("add new regex rule").clicked() {
                self.new_rule(ParseRuleType::RegEx, parser, false);
            };
            if ui.button("e").on_hover_text("add new EBNF rule").clicked() {
                self.new_rule(ParseRuleType::Ebnf, parser, false);
            };
            if ui
                .button("s")
                .on_hover_text("add new script rule")
                .clicked()
            {
                self.new_rule(ParseRuleType::Script, parser, false);
            };
            if ui
                .button("n")
                .on_hover_text("add new number rule")
                .clicked()
            {
                self.new_rule(ParseRuleType::Number, parser, false);
            };
        });
        ui.horizontal(|ui| {
            if ui.button("^").on_hover_text("move up").clicked() {
                if let Some(idx) = self.sel_rule {
                    if idx > 0 && idx < num_rules {
                        self.swap(idx, idx - 1, parser, false);
                    }
                }
            };
            if ui.button("v").on_hover_text("move down").clicked() {
                if let Some(idx) = self.sel_rule {
                    if idx < (num_rules - 1) {
                        self.swap(idx, idx + 1, parser, false)
                    }
                }
            };
        });
        schedule_delete
    }

    /// Renders the parser editor window
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        parser: &mut parsing::CharParser,
        project_modified: &mut bool,
    ) {
        if !self.open {
            return;
        }
        let mut open = self.open;
        let mut schedule_delete = None;
        egui::Window::new("Parsing")
            .min_width(430.0)
            .open(&mut open)
            .show(ctx, |ui| {
                egui::SidePanel::right("parser_editor_side")
                    .resizable(true)
                    .min_width(100.0)
                    .max_width(200.0)
                    .default_width(100.0)
                    .show_inside(ui, |ui| {
                        schedule_delete = self.show_side_panel(ui, parser);
                    });

                egui::TopBottomPanel::bottom("parse_edit_test_panel")
                    .min_height(100.0)
                    .show_inside(ui, |ui| {
                        ui.label("Test parser");
                        let mut needs_reparse = false;
                        ui.horizontal(|ui| {
                            needs_reparse = ui.text_edit_singleline(&mut self.test_str).changed();
                            if ui.selectable_label(self.visualize, "👁️").clicked() {
                                self.visualize = !self.visualize;
                            }
                        });
                        if needs_reparse {
                            self.test_res = match parser.parse(&self.test_str) {
                                Ok(cs) => {
                                    self.test_err = None;
                                    cs
                                }
                                Err(e) => {
                                    self.test_err = Some(format!("{e}"));
                                    Vec::new()
                                }
                            }
                        }
                        if self.visualize {
                            ui.allocate_response(
                                (0.0, 0.0).into(),
                                egui::Sense::focusable_noninteractive(),
                            )
                            .show_tooltip_ui(|ui| {
                                let viz_size = egui::ScrollArea::horizontal()
                                    .max_width(ui.ctx().input(|r| r.screen_rect().width()) - 20.0)
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            let mut counter = 0;
                                            self.test_res
                                                .iter()
                                                .for_each(|ch| ch.visualize(ui, &mut counter));
                                        });
                                    })
                                    .content_size
                                    .x;
                                let tt_width = viz_size
                                    .min(ui.ctx().input(|r| r.screen_rect().width() - 20.0));
                                ui.allocate_space((tt_width, 0.0).into());
                            });
                        }
                        ui.label(
                            &self
                                .test_res
                                .iter()
                                .map(|c| c.to_string())
                                .collect::<Vec<_>>()
                                .join(" "),
                        );
                        if let Some(err_str) = &self.test_err {
                            ui.label(err_str);
                        };
                    });

                if let Some((ref mut name, ref mut display_str, rule_type)) = &mut self.display_rule
                {
                    let save_button = ui
                        .horizontal(|ui| {
                            if ui.text_edit_singleline(name).changed() {
                                self.modified = true;
                            };
                            ui.button("Save")
                        })
                        .inner;
                    ui.horizontal(|ui| {
                        ui.label(match rule_type {
                            parsing::ParseRuleType::SubString => "Substring Rule",
                            parsing::ParseRuleType::RegEx => "RegEx Rule",
                            parsing::ParseRuleType::Ebnf => "EBNF Rule",
                            parsing::ParseRuleType::Script => "Script Rule",
                            parsing::ParseRuleType::Number => "Number Rule",
                        });
                        if self.modified {
                            ui.label("*");
                        }
                    });
                    egui::ScrollArea::vertical()
                        .max_height(ui.available_height() - 5.0)
                        .max_width(ui.available_width())
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let mut layouter = syntax::get_layouter(rule_type);
                            if ui
                                .add_sized(
                                    ui.available_size(),
                                    egui::TextEdit::multiline(display_str)
                                        .code_editor()
                                        .layouter(&mut layouter),
                                )
                                .changed()
                            {
                                self.modified = true
                            }
                        });
                    if save_button.clicked() {
                        self.save(parser, project_modified);
                    };
                }
            });
        if let Some(del_idx) = schedule_delete {
            if let Some(sel_idx) = self.sel_rule {
                match sel_idx.cmp(&del_idx) {
                    Ordering::Equal => {
                        self.sel_rule = None;
                        self.display_rule = None;
                        self.modified = false;
                    }
                    Ordering::Greater => {
                        self.sel_rule = Some(sel_idx - 1);
                    }
                    _ => {}
                };
                parser.rules.remove(del_idx);
            }
        }

        let gui_id = egui::Id::new("Parsing");
        let focused = ctx.top_layer_id() == Some(egui::LayerId::new(egui::Order::Middle, gui_id));
        if focused
            && self.modified
            && ctx.input_mut(|i| {
                i.consume_shortcut(&egui::KeyboardShortcut::new(
                    egui::Modifiers::COMMAND,
                    egui::Key::S,
                ))
            })
        {
            self.save(parser, project_modified);
        }

        if let Some(action) = self.action.clone() {
            let mut confirm = None;
            egui::Modal::new(egui::Id::new("parser_edit_confirm_modal")).show(ctx, |ui| {
                ui.set_max_width(400.0);
                modal_body(
                    ui,
                    Some(util::ModalIcon::Warn),
                    "There are unsaved changes in the selected rule, save before continuing?",
                );
                modal_buttons(ui, |ui| {
                    if ui.button("Save").clicked() {
                        self.save(parser, project_modified);
                        confirm = Some(true);
                    }
                    if ui.highlight_button("Cancel").clicked() {
                        confirm = Some(false);
                    }
                    if ui.alert_button("Discard").clicked() {
                        confirm = Some(true);
                    }
                });
            });
            match confirm {
                Some(true) => {
                    match action {
                        ParserEditAction::New(rule_type) => self.new_rule(rule_type, parser, true),
                        ParserEditAction::Select(idx) => self.select(idx, parser, true),
                        ParserEditAction::Swap(idx_a, idx_b) => {
                            self.swap(idx_a, idx_b, parser, true)
                        }
                    }
                    self.action = None;
                }
                Some(false) => {
                    self.action = None;
                }
                _ => {}
            }
        }
        self.open = open;
    }

    /// Saves the currently displayed rule to the parser
    fn save(&mut self, parser: &mut parsing::CharParser, project_modified: &mut bool) {
        if let Some((ref mut name, ref mut display_str, rule_type)) = &mut self.display_rule {
            let (ref mut rule_name, ref mut rule) =
                parser.rules.get_mut(self.sel_rule.unwrap()).unwrap();
            *rule_name = name.clone();
            match rule.rule_type {
                ParseRuleType::Ebnf | ParseRuleType::Number => {
                    if let Some(ch) = display_str.chars().last() {
                        if ch != '\n' {
                            display_str.push('\n')
                        }
                    }
                }
                _ => {}
            }
            rule.spec = display_str.clone();
            rule.rule_type = *rule_type;
            self.modified = false;
            *project_modified = true;
        }
    }
}
