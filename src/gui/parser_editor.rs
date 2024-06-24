use crate::parsing::{self, ParseRuleType};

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
    test_res: String,
}

impl Default for ParserEditor {
    fn default() -> Self {
        Self {
            open: false,
            display_rule: None,
            sel_rule: None,
            test_str: "".to_string(),
            test_res: "".to_string(),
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
            test_res: "".to_string(),
        }
    }

    /// Clears the data in the parser editor
    pub fn clear(&mut self) {
        self.open = false;
        self.display_rule = None;
        self.sel_rule = None;
    }

    /// Selects a parser rule
    fn select(&mut self, idx: usize, parser: &parsing::CharParser) {
        if let Some((name, rule)) = parser.rules.get(idx) {
            self.display_rule = Some((name.to_string(), rule.spec.clone(), rule.rule_type.clone()));
            self.sel_rule = Some(idx);
        } else {
            self.display_rule = None;
            self.sel_rule = None;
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
                egui::Grid::new("parser_editor_side_grid")
                    .num_columns(1)
                    .striped(true)
                    .show(ui, |ui| {
                        for (idx, (name, rule)) in parser.rules.iter().enumerate() {
                            let label = ui.add_sized(
                                (ui.available_width(), 18.0),
                                egui::SelectableLabel::new(self.sel_rule == Some(idx), name),
                            );
                            if label.clicked() {
                                self.sel_rule = Some(idx);
                                self.display_rule =
                                    Some((name.clone(), rule.spec.clone(), rule.rule_type))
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
                parser.rules.push((
                    format!("rule{}", num_rules),
                    parsing::ParserRule::new(parsing::ParseRuleType::SubString),
                ));
                self.select(num_rules, parser);
            };
            if ui.button("r").on_hover_text("add new regex rule").clicked() {
                parser.rules.push((
                    format!("rule{}", num_rules),
                    parsing::ParserRule::new(parsing::ParseRuleType::RegEx),
                ));
                self.select(num_rules, parser);
            };
            if ui.button("e").on_hover_text("add new EBNF rule").clicked() {
                parser.rules.push((
                    format!("rule{}", num_rules),
                    parsing::ParserRule::new(parsing::ParseRuleType::Ebnf),
                ));
                self.select(num_rules, parser);
            };
        });
        ui.horizontal(|ui| {
            if ui.button("^").on_hover_text("move up").clicked() {
                if let Some(idx) = self.sel_rule {
                    if idx > 0 && idx < num_rules {
                        let temp = parser.rules.get(idx).unwrap().clone();
                        *parser.rules.get_mut(idx).unwrap() =
                            parser.rules.get(idx - 1).unwrap().clone();
                        *parser.rules.get_mut(idx - 1).unwrap() = temp;
                        self.select(idx - 1, parser);
                    }
                }
            };
            if ui.button("v").on_hover_text("move down").clicked() {
                if let Some(idx) = self.sel_rule {
                    if idx < (num_rules - 1) {
                        let temp = parser.rules.get(idx).unwrap().clone();
                        *parser.rules.get_mut(idx).unwrap() =
                            parser.rules.get(idx + 1).unwrap().clone();
                        *parser.rules.get_mut(idx + 1).unwrap() = temp;
                        self.select(idx + 1, parser);
                    }
                }
            };
        });
        schedule_delete
    }

    /// Renders the parser editor window
    pub fn show(&mut self, ctx: &egui::Context, parser: &mut parsing::CharParser) {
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
                        let needs_reparse = ui.text_edit_singleline(&mut self.test_str).changed();
                        if needs_reparse {
                            self.test_res = match parser.parse(&self.test_str) {
                                Ok(cs) => cs
                                    .iter()
                                    .map(|c| c.to_string())
                                    .collect::<Vec<_>>()
                                    .join(" "),
                                Err(e) => format!("{}", e).to_string(),
                            }
                        }
                        ui.label(&self.test_res);
                    });

                if let Some((ref mut name, ref mut display_str, rule_type)) = &mut self.display_rule
                {
                    let save_button = ui
                        .horizontal(|ui| {
                            ui.text_edit_singleline(name);
                            ui.button("Save")
                        })
                        .inner;
                    ui.label(match rule_type {
                        parsing::ParseRuleType::SubString => "Substring Rule",
                        parsing::ParseRuleType::RegEx => "RegEx Rule",
                        parsing::ParseRuleType::Ebnf => "EBNF Rule",
                    });
                    egui::ScrollArea::vertical()
                        .max_height(ui.available_height() - 5.0)
                        .max_width(ui.available_width())
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.add_sized(
                                ui.available_size(),
                                egui::TextEdit::multiline(display_str).code_editor(),
                            )
                        });
                    if save_button.clicked() {
                        let (ref mut rule_name, ref mut rule) =
                            parser.rules.get_mut(self.sel_rule.unwrap()).unwrap();
                        *rule_name = name.clone();
                        match rule.rule_type {
                            ParseRuleType::Ebnf => {
                                if let Some(ch) = display_str.chars().last() {
                                    if ch != '\n' {
                                        display_str.push('\n')
                                    }
                                }
                            }
                            _ => {}
                        }
                        rule.spec = display_str.clone();
                    };
                }
            });
        if let Some(del_idx) = schedule_delete {
            if let Some(sel_idx) = self.sel_rule {
                if sel_idx == del_idx {
                    self.sel_rule = None;
                    self.display_rule = None;
                } else if sel_idx > del_idx {
                    self.sel_rule = Some(sel_idx - 1);
                }
                parser.rules.remove(del_idx);
            }
        }
        self.open = open;
    }
}
