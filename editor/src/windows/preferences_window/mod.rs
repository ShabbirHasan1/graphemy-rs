use std::path::PathBuf;

use graphemy_syntax::TokenType;

use crate::{
    preferences::{Preferences, SyntaxTheme, PREFERENCES},
    syntax::{HighlightingStyle, TokenStyle},
    util::GmyWidgets,
};

mod style;
use style::*;

pub struct PreferencesWindow {
    open: bool,
    local_state: Preferences,
    tab: PreferencesTab,
    modified: bool,
    style_section: StyleSection,
    syntax_theme: Option<Vec<(TokenType, TokenStyle)>>,
    syntax_theme_files: Vec<(String, PathBuf)>,
    char_edit_theme_files: Vec<(String, PathBuf)>,
}

#[derive(Debug, PartialEq, Eq)]
enum PreferencesTab {
    Behavior,
    Style,
}

impl PreferencesWindow {
    pub fn new() -> Self {
        let syntax_theme_files = dirs::config_dir()
            .map(|mut path| {
                path.push("graphemy");
                path.push("themes");
                path.push("syntax");
                let themes = std::fs::read_dir(path)
                    .ok()?
                    .filter_map(|entry| {
                        let theme_path = entry.ok()?.path();
                        let theme = HighlightingStyle::load(&theme_path)?;
                        Some((theme.name.clone(), theme_path))
                    })
                    .collect();
                Some(themes)
            })
            .flatten()
            .unwrap_or_default();
        Self {
            open: false,
            local_state: Preferences::default(),
            tab: PreferencesTab::Behavior,
            modified: false,
            style_section: StyleSection::General,
            syntax_theme: None,
            syntax_theme_files,
            char_edit_theme_files: vec![],
        }
    }

    pub fn open(&mut self) {
        if !self.open {
            if let Ok(prefs) = PREFERENCES.lock() {
                self.open = true;
                self.local_state = prefs.clone();
                self.modified = false;
                self.style_section = StyleSection::General;
                self.syntax_theme = Some(
                    HighlightingStyle::from(
                        prefs
                            .style
                            .syntax_theme
                            .clone()
                            .build(prefs.style.color_theme),
                    )
                    .styles
                    .iter()
                    .map(|(tt, ts)| (tt.clone(), ts.clone()))
                    .collect(),
                );
            }
        }
    }

    pub fn show(&mut self, ctx: &egui::Context) {
        if !self.open {
            return;
        }
        let mut open = self.open;
        egui::Window::new("Preferences")
            .min_width(700.0)
            .min_height(400.0)
            .open(&mut open)
            .show(ctx, |ui| {
                egui::TopBottomPanel::top("preferences_top").show_inside(ui, |ui| {
                    ui.horizontal(|ui| {
                        if ui
                            .selectable_label(self.tab == PreferencesTab::Behavior, "Behavior")
                            .clicked()
                        {
                            self.tab = PreferencesTab::Behavior
                        }
                        if ui
                            .selectable_label(self.tab == PreferencesTab::Style, "Style")
                            .clicked()
                        {
                            self.tab = PreferencesTab::Style
                        }
                    });
                });
                let mut save = false;
                egui::TopBottomPanel::bottom("preferences_bottom").show_inside(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.add_enabled_ui(self.modified, |ui| {
                            save |= ui.button("Apply").clicked();
                            if ui.button("Save").clicked() {
                                save = true;
                                self.open = false;
                            }
                        });
                        if ui
                            .button(if self.modified { "Discard" } else { "Close" })
                            .clicked()
                        {
                            self.open = false;
                        }
                    });
                });
                if save {
                    self.modified = false;
                    if let SyntaxTheme::Custom(style) = &mut self.local_state.style.syntax_theme {
                        style.styles = self
                            .syntax_theme
                            .as_ref()
                            .unwrap()
                            .clone()
                            .into_iter()
                            .collect();
                    }
                    if let Ok(mut prefs) = PREFERENCES.lock() {
                        *prefs = self.local_state.clone();
                        prefs.save();
                    }
                    // update egui colors
                    ctx.set_visuals(self.local_state.style.color_theme.make_egui());
                }
                if let PreferencesTab::Style = self.tab {
                    egui::TopBottomPanel::top("prefs_style_sel").show_inside(ui, |ui| {
                        ui.horizontal(|ui| {
                            if ui
                                .selectable_label(
                                    matches!(self.style_section, StyleSection::General),
                                    "General",
                                )
                                .clicked()
                            {
                                self.style_section = StyleSection::General;
                            }
                            if ui
                                .selectable_label(
                                    matches!(self.style_section, StyleSection::CharEdit),
                                    "Character Editor",
                                )
                                .clicked()
                            {
                                self.style_section = StyleSection::CharEdit;
                            }
                            if ui
                                .selectable_label(
                                    matches!(self.style_section, StyleSection::Syntax),
                                    "Syntax Highlighting",
                                )
                                .clicked()
                            {
                                self.style_section = StyleSection::Syntax;
                            }
                        });
                    });
                }
                egui::CentralPanel::default().show_inside(ui, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        egui::Grid::new("id_salt")
                            .num_columns(2)
                            .show(ui, |ui| match self.tab {
                                PreferencesTab::Behavior => self.show_behavior(ui),
                                PreferencesTab::Style => match self.style_section {
                                    StyleSection::General => self.show_style_general(ui),
                                    StyleSection::Syntax => self.show_syntax(ui),
                                    StyleSection::CharEdit => self.show_editor(ui),
                                },
                            });
                    });
                });
            });
        self.open &= open;
    }

    fn show_behavior(&mut self, ui: &mut egui::Ui) {
        ui.label_with_info("Always Save to File", "If this setting is disabled, saving components such as characters and parsing rules does not automatically save the file");
        self.modified |= ui
            .checkbox(&mut self.local_state.behavior.always_save_to_file, "")
            .changed();
        ui.end_row();
        ui.label_with_info("Open in Window", "When enabled, the respective editor component opens a new window inside the editor instead of attaching a new tab to the tiling area");
        self.modified |= ui
            .checkbox(
                &mut self.local_state.behavior.open_in_window.char_edit,
                "Character Editor",
            )
            .changed();
        ui.end_row();
        ui.label("");
        self.modified |= ui
            .checkbox(
                &mut self.local_state.behavior.open_in_window.parser_edit,
                "Parser Editor",
            )
            .changed();
        ui.end_row();
        ui.label("");
        self.modified |= ui
            .checkbox(
                &mut self.local_state.behavior.open_in_window.typeset,
                "Typesetter",
            )
            .changed();
        ui.end_row();
        ui.label("");
        self.modified |= ui
            .checkbox(
                &mut self.local_state.behavior.open_in_window.chart,
                "Chart Editor",
            )
            .changed();
        ui.end_row();
        ui.label("");
        self.modified |= ui
            .checkbox(
                &mut self.local_state.behavior.open_in_window.settings,
                "Settings",
            )
            .changed();
        ui.end_row();
    }
}
