use std::{
    cmp::Ordering,
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
};

use char_visualization::Visualize;
use egui::{Widget};
use graphemy::{
    character::{CharLibNode, CharLibrary},
    parsing::{self, NormalizationMode, ParseRuleType, ParsedCharacter},
};
use itertools::Itertools;
use notify::{Event, Watcher};

use crate::{
    file_handle::FileHandle,
    preferences::PREFERENCES,
    syntax,
    util::{self, modal_body, modal_buttons, CloseHandler, GmyWidgets},
};
mod char_visualization;

#[derive(Debug, Default)]
struct CategoryRuleEntry {
    path: String,
    valid: bool,
    count: usize,
}

impl CategoryRuleEntry {
    fn new(value: String, library: &CharLibrary) -> Self {
        let mut ret = Self::default();
        ret.set_path(value, library);
        ret
    }

    fn path(&self) -> &str {
        &self.path
    }

    fn set_path(&mut self, new_path: String, library: &CharLibrary) {
        let path = new_path
            .split('/')
            .map(|s| s.replace("\\/", "/").replace("\\\\", "\\"))
            .collect::<Vec<_>>();
        if let Some(CharLibNode::Category(_, content)) = library.get_path((&path).into()) {
            self.valid = true;
            self.count = content.iter().count();
        } else {
            self.valid = false;
        }
        self.path = new_path;
    }

    fn valid(&self) -> bool {
        self.valid
    }
}

struct ParserDisplayRule {
    name: String,
    content: String,
    rule_type: parsing::ParseRuleType,
    managed: Option<Vec<CategoryRuleEntry>>,
}

/// The parser editor window state
pub struct ParserEditor {
    /// The currently displayed rule
    display_rule: Option<ParserDisplayRule>,
    /// Watches for changes in the temp file when externally editing a rule
    watcher: Option<(notify::RecommendedWatcher, PathBuf)>,
    /// Events from the file system watcher
    needs_update: Arc<Mutex<bool>>,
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
    /// Handles closing the window
    try_close: CloseHandler,
    /// Whether the current rule has been modified
    pub modified: bool,
    /// The save file to save to
    savefile: FileHandle,
    /// Whether the window has focus
    pub focused: bool,
}

#[derive(Debug, Clone)]
/// Actions that may require confirmation in the parser editor
enum ParserEditAction {
    Select(usize),
    New(ParseRuleType),
    Swap(usize, usize),
}

impl ParserEditor {
    /// Creates the parser editor window
    pub fn new(savefile: FileHandle) -> Self {
        Self {
            display_rule: None,
            watcher: None,
            needs_update: Arc::new(Mutex::new(false)),
            sel_rule: None,
            test_str: "".to_string(),
            test_res: Vec::new(),
            test_err: None,
            visualize: false,
            action: None,
            try_close: CloseHandler::new(),
            modified: false,
            savefile,
            focused: false,
        }
    }

    /// Selects a parser rule
    fn select(&mut self, idx: usize, force: bool) {
        if self.modified && !force {
            self.action = Some(ParserEditAction::Select(idx))
        } else {
            if let Some((name, rule)) = self.savefile.borrow().parser.rules.get(idx) {
                self.display_rule = match rule.rule_type {
                    ParseRuleType::Category => Some(ParserDisplayRule {
                        name: name.clone(),
                        content: rule.spec.clone(),
                        rule_type: ParseRuleType::Category,
                        managed: Some(
                            rule.spec
                                .lines()
                                .map(|s| {
                                    CategoryRuleEntry::new(
                                        s.to_string(),
                                        &self.savefile.borrow().characters,
                                    )
                                })
                                .collect(),
                        ),
                    }),
                    _ => Some(ParserDisplayRule {
                        name: name.clone(),
                        content: rule.spec.clone(),
                        rule_type: rule.rule_type.clone(),
                        managed: None,
                    }),
                };
                self.sel_rule = Some(idx);
            } else {
                self.display_rule = None;
                self.sel_rule = None;
            }
            self.modified = false;
            self.watcher = None;
        }
    }

    /// Creates a new rule
    fn new_rule(&mut self, rule_type: parsing::ParseRuleType, force: bool) {
        if self.modified && !force {
            self.action = Some(ParserEditAction::New(rule_type))
        } else {
            let num_rules = self.savefile.borrow().parser.rules.len();
            self.savefile.modify(|sf| {
                sf.parser.rules.push((
                    format!("rule{}", num_rules),
                    parsing::ParserRule::new(rule_type),
                ))
            });
            self.select(num_rules, true);
        }
    }

    /// Swaps two parser rules
    fn swap(&mut self, idx_a: usize, idx_b: usize, force: bool) {
        if self.modified && !force {
            self.action = Some(ParserEditAction::Swap(idx_a, idx_b))
        } else {
            self.savefile.modify(|sf| {
                let temp_a = sf.parser.rules.get(idx_a).unwrap().clone();
                let temp_b = sf.parser.rules.get(idx_b).unwrap().clone();
                *sf.parser.rules.get_mut(idx_a).unwrap() = temp_b;
                *sf.parser.rules.get_mut(idx_b).unwrap() = temp_a;
            });
            self.select(idx_b, force);
        }
    }

    /// Shows the rule selection side panel
    fn show_side_panel(&mut self, ui: &mut egui::Ui) -> Option<usize> {
        let mut schedule_delete = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .max_width(ui.available_width())
            .max_height(ui.available_height() - 50.0)
            .show(ui, |ui| {
                ui.label("Preprocessing");
                ui.end_row();
                let mut norm_sel = self.savefile.borrow().parser.normalization.into();
                egui::ComboBox::new("norm_mode_sel", "").show_index(ui, &mut norm_sel, 3, |idx| {
                    NormalizationMode::from(idx).to_string()
                });
                // actually save the normalization setting when the user changes it:
                if norm_sel != self.savefile.borrow().parser.normalization.into() {
                    self.savefile.modify(|sf|{
                        sf.parser.normalization = norm_sel.into();
                    });
                }
                ui.end_row();
                ui.separator();
                let mut sel_idx = None;
                egui::Grid::new("parser_editor_side_grid")
                    .num_columns(1)
                    .striped(true)
                    .show(ui, |ui| {
                        for (idx, (name, _)) in
                            self.savefile.borrow().parser.rules.iter().enumerate()
                        {
                            let label = ui.add_sized(
                                (ui.available_width(), 18.0),
                                egui::Button::selectable(self.sel_rule == Some(idx), name),
                            );
                            if label.clicked() {
                                sel_idx = Some(idx);
                            }
                            label.context_menu(|ui| {
                                if ui.small_button("Delete").clicked() {
                                    schedule_delete = Some(idx);
                                }
                            });
                            ui.end_row();
                        }
                    });
                if let Some(idx) = sel_idx {
                    self.select(idx, false);
                }
            });
        let num_rules = self.savefile.borrow().parser.rules.len();
        ui.horizontal(|ui| {
            if ui
                .square_button("G")
                .on_hover_text("add new EBNF rule")
                .clicked()
            {
                self.new_rule(ParseRuleType::Ebnf, false);
            };
            if ui
                .square_button("S")
                .on_hover_text("add new script rule")
                .clicked()
            {
                self.new_rule(ParseRuleType::Script, false);
            };
            if ui
                .square_button("#")
                .on_hover_text("add new number rule")
                .clicked()
            {
                self.new_rule(ParseRuleType::Number, false);
            };
            ui.menu_button("+", |ui| {
                if ui.button("New Substring Rule").clicked() {
                    self.new_rule(ParseRuleType::SubString, false);
                };
                if ui.button("New Regular Expression Rule").clicked() {
                    self.new_rule(ParseRuleType::RegEx, false);
                };
                if ui.button("New Category Rule").clicked() {
                    self.new_rule(ParseRuleType::Category, false);
                };
            });
        });
        ui.horizontal(|ui| {
            if ui.square_button("▲").on_hover_text("move up").clicked() {
                if let Some(idx) = self.sel_rule {
                    if idx > 0 && idx < num_rules {
                        self.swap(idx, idx - 1, false);
                    }
                }
            };
            if ui.square_button("▼").on_hover_text("move down").clicked() {
                if let Some(idx) = self.sel_rule {
                    if idx < (num_rules - 1) {
                        self.swap(idx, idx + 1, false)
                    }
                }
            };
        });
        schedule_delete
    }

    /// Renders the parser editor window
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let mut schedule_delete = None;
        egui::SidePanel::right("parser_editor_side")
            .resizable(true)
            .min_width(150.0)
            .max_width(150.0)
            .default_width(150.0)
            .show_inside(ui, |ui| {
                schedule_delete = self.show_side_panel(ui);
            });

        egui::TopBottomPanel::bottom("parse_edit_test_panel")
            .min_height(100.0)
            .show_inside(ui, |ui| {
                ui.label("Test parser");
                let mut needs_reparse = false;
                ui.horizontal(|ui| {
                    needs_reparse = ui
                        .add(
                            egui::TextEdit::singleline(&mut self.test_str)
                                .desired_width(ui.available_width() - 30.0),
                        )
                        .changed();
                    if ui.selectable_label(self.visualize, "👁️").clicked() {
                        self.visualize = !self.visualize;
                    }
                });
                if needs_reparse {
                    self.test_res = match self
                        .savefile
                        .borrow()
                        .parser
                        .parse(&self.test_str, &self.savefile.borrow().characters)
                    {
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
                        let tt_width =
                            viz_size.min(ui.ctx().input(|r| r.screen_rect().width() - 20.0));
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

        egui::CentralPanel::default().show_inside(ui, |ui| {
            let ext_is_open = self.watcher.is_some();
            let mut open_ext = false;
            let mut close_ext = false;
            if let Some(ParserDisplayRule {
                name,
                content,
                rule_type,
                managed,
            }) = &mut self.display_rule
            {
                let save_button = ui
                    .horizontal(|ui| {
                        self.modified |= ui
                            .add(
                                egui::TextEdit::singleline(name)
                                    .desired_width(ui.available_width().min(300.0) - 75.0),
                            )
                            .changed();
                        ui.button("Save")
                    })
                    .inner;
                ui.horizontal(|ui| {
                    ui.label(match rule_type {
                        ParseRuleType::SubString => "Substring Rule",
                        ParseRuleType::RegEx => "RegEx Rule",
                        ParseRuleType::Ebnf => "EBNF Rule",
                        ParseRuleType::Script => "Script Rule",
                        ParseRuleType::Number => "Number Rule",
                        ParseRuleType::Category => "Category Rule",
                    });
                    if self.modified {
                        ui.label("*");
                    }
                    if let Some(true) = PREFERENCES
                        .read()
                        .ok()
                        .map(|prefs| prefs.behavior.show_open_in_editor)
                    {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                            if ext_is_open {
                                if ui.alert_button("Disconnect Editor").clicked() {
                                    close_ext = true;
                                }
                            } else {
                                if ui.button("Open in Editor").clicked() {
                                    open_ext = true;
                                }
                            }
                        });
                    }
                });
                if let Some(categories) = managed {
                    egui::Grid::new("parse_cat_rule")
                        .num_columns(3)
                        .min_col_width(20.0)
                        .show(ui, |ui| {
                            categories.retain_mut(|cat| {
                                let remove = ui.square_button("-").clicked();
                                self.modified |= remove;
                                let mut edit_str = cat.path().to_string();
                                if egui::TextEdit::singleline(&mut edit_str)
                                    .min_size((200.0, 18.0).into())
                                    .ui(ui)
                                    .changed()
                                {
                                    self.modified = true;
                                    cat.set_path(edit_str, &self.savefile.borrow().characters);
                                }
                                if cat.valid() {
                                    ui.label(format!("{} characters", cat.count));
                                } else {
                                    ui.label(
                                        egui::RichText::new("⚠️")
                                            .color(ui.style().visuals.error_fg_color),
                                    );
                                }
                                ui.end_row();
                                !remove
                            });
                            if ui.square_button("+").clicked() {
                                self.modified = true;
                                categories.push(CategoryRuleEntry::default());
                            }
                        });
                } else {
                    egui::ScrollArea::vertical()
                        .max_height(ui.available_height() - 5.0)
                        .max_width(ui.available_width())
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let mut layouter = syntax::get_layouter(rule_type);
                            if ui
                                .add_sized(
                                    ui.available_size(),
                                    egui::TextEdit::multiline(content)
                                        .background_color(
                                            PREFERENCES
                                                .read()
                                                .map(|prefs| prefs.style.get_editor_bg())
                                                .unwrap_or_default(),
                                        )
                                        .code_editor()
                                        .layouter(&mut layouter),
                                )
                                .changed()
                            {
                                self.modified = true
                            }
                        });
                }
                if save_button.clicked() {
                    self.save();
                };
            }
            if close_ext {
                self.watcher = None
            } else if open_ext {
                self.open_ext();
            }
            if let Some((_, path)) = &self.watcher {
                if self
                    .needs_update
                    .lock()
                    .map(|mut val| {
                        let ret = *val;
                        *val = false;
                        ret
                    })
                    .unwrap_or(false)
                {
                    if let Ok(new_rule) = fs::read_to_string(path) {
                        self.display_rule.as_mut().map(|dr| dr.content = new_rule);
                        self.modified = true;
                    }
                }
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
                self.savefile.modify(|sf| {
                    sf.parser.rules.remove(del_idx);
                });
            }
        }

        if self.focused
            && self.modified
            && ui.ctx().input_mut(|i| {
                i.consume_shortcut(&egui::KeyboardShortcut::new(
                    egui::Modifiers::COMMAND,
                    egui::Key::S,
                ))
            })
        {
            self.save();
        }

        if let Some(action) = self.action.clone() {
            let mut confirm = None;
            egui::Modal::new(egui::Id::new("parser_edit_confirm_modal")).show(ui.ctx(), |ui| {
                ui.set_max_width(400.0);
                modal_body(
                    ui,
                    Some(util::ModalIcon::Warn),
                    "There are unsaved changes in the selected rule, save before continuing?",
                );
                modal_buttons(ui, |ui| {
                    if ui.button("Save").clicked() {
                        self.save();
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
                        ParserEditAction::New(rule_type) => self.new_rule(rule_type, true),
                        ParserEditAction::Select(idx) => self.select(idx, true),
                        ParserEditAction::Swap(idx_a, idx_b) => self.swap(idx_a, idx_b, true),
                    }
                    self.action = None;
                }
                Some(false) => {
                    self.action = None;
                }
                _ => {}
            }
        }
        if self.try_close.update(
            ui,
            &format!(
                "Parser rule \"{}\"",
                self.display_rule
                    .as_ref()
                    .map(|dr| dr.name.as_str())
                    .unwrap_or("")
            ),
            true,
        ) {
            self.save();
        }
    }

    /// Saves the currently displayed rule to the parser
    fn save(&mut self) {
        if let Some(dr) = &mut self.display_rule {
            self.savefile.modify(|sf| {
                let parser = &mut sf.parser;
                let (ref mut rule_name, ref mut rule) =
                    parser.rules.get_mut(self.sel_rule.unwrap()).unwrap();
                *rule_name = dr.name.clone();
                let content = match rule.rule_type {
                    ParseRuleType::Ebnf | ParseRuleType::Number => {
                        if let Some(ch) = dr.content.chars().last() {
                            if ch != '\n' {
                                dr.content.push('\n')
                            }
                        }
                        dr.content.clone()
                    }
                    ParseRuleType::Category => dr
                        .managed
                        .as_ref()
                        .unwrap()
                        .iter()
                        .map(|cat| cat.path())
                        .join("\n"),
                    _ => dr.content.clone(),
                };
                rule.spec = content;
                rule.rule_type = dr.rule_type;
                self.modified = false;
            });
        }
    }

    fn open_ext(&mut self) {
        if let Some(ParserDisplayRule {
            name,
            content,
            rule_type,
            managed: _,
        }) = &self.display_rule
        {
            let mut path = dirs::state_dir().unwrap();
            path.push("graphemy");
            path.push("temp");
            if !path.exists() {
                let _ = fs::create_dir_all(&path);
            }
            path.push(format!("edit_{}.txt", name));
            match rule_type {
                ParseRuleType::Ebnf => {
                    path.set_extension("gbnf");
                }
                ParseRuleType::Script => {
                    path.set_extension("rhai");
                }
                _ => {}
            };
            let _ = fs::write(&path, content);
            let needs_update = self.needs_update.clone();
            let mut watcher =
                notify::recommended_watcher(move |evt: Result<Event, notify::Error>| {
                    if let Ok(evt) = evt {
                        if evt.kind.is_modify() {
                            let _ = needs_update.lock().map(|mut flag| *flag = true);
                        }
                    }
                })
                .unwrap();
            let _ = watcher.watch(&path, notify::RecursiveMode::NonRecursive);
            let _ = open::that_detached(&path);
            self.watcher = Some((watcher, path));
        }
    }

    /// Starts a closing sequence
    pub fn try_close(&mut self) {
        self.try_close.try_close(self.modified);
    }

    /// Returns `true` if the window should close
    pub fn should_close(&mut self) -> bool {
        self.try_close.should_close(false)
    }
}
