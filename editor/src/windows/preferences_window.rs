use std::{io::Read, path::PathBuf};

use graphemy_syntax::TokenType;

use crate::{
    preferences::{ColorTheme, Preferences, SyntaxTheme, PREFERENCES},
    syntax::{HighlightingStyle, TokenStyle},
    util::{ColorSpec, GmyWidgets},
};

pub struct PreferencesWindow {
    open: bool,
    local_state: Preferences,
    tab: PreferencesTab,
    modified: bool,
    syntax_theme: Option<Vec<(TokenType, TokenStyle)>>,
}

#[derive(Debug, PartialEq, Eq)]
enum PreferencesTab {
    Behavior,
    Style,
}

impl PreferencesWindow {
    pub fn new() -> Self {
        Self {
            open: false,
            local_state: Preferences::default(),
            tab: PreferencesTab::Behavior,
            modified: false,
            syntax_theme: None,
        }
    }

    pub fn open(&mut self) {
        if !self.open {
            if let Ok(prefs) = PREFERENCES.lock() {
                self.open = true;
                self.local_state = prefs.clone();
                self.modified = false;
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
                )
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
                egui::CentralPanel::default().show_inside(ui, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        egui::Grid::new("id_salt")
                            .num_columns(2)
                            .show(ui, |ui| match self.tab {
                                PreferencesTab::Behavior => self.show_behavior(ui),
                                PreferencesTab::Style => self.show_style(ui),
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

    fn show_style(&mut self, ui: &mut egui::Ui) {
        ui.label("UI Color Theme");
        let mut theme_sel = match self.local_state.style.color_theme {
            ColorTheme::Dark => 0,
            ColorTheme::Light => 1,
        };
        if egui::ComboBox::from_id_salt("prefs_color_theme")
            .show_index(ui, &mut theme_sel, 2, |idx| match idx {
                0 => "Dark",
                1 => "Light",
                _ => "???",
            })
            .changed()
        {
            self.modified = true;
            self.local_state.style.color_theme = match theme_sel {
                0 => ColorTheme::Dark,
                1 => ColorTheme::Light,
                _ => ColorTheme::Dark,
            }
        };
        ui.end_row();
        ui.separator();
        ui.separator();
        ui.end_row();
        ui.label("Code Font Size");
        self.modified |= ui
            .add(egui::DragValue::new(
                &mut self.local_state.style.code_font_size,
            ))
            .changed();
        ui.end_row();
        ui.label("Syntax Theme");
        let mut sel = match self.local_state.style.syntax_theme {
            SyntaxTheme::Default => 0,
            SyntaxTheme::File(_) => 1,
            SyntaxTheme::Custom(_) => 2,
        };
        if egui::ComboBox::new("prefs_syntax_theme", "")
            .show_index(ui, &mut sel, 3, |idx| match idx {
                0 => "Default",
                1 => "From File",
                2 => "Custom",
                _ => unreachable!(),
            })
            .changed()
        {
            self.modified = true;
            self.local_state.style.syntax_theme = match sel {
                1 => SyntaxTheme::File(PathBuf::new()),
                2 => SyntaxTheme::Custom(HighlightingStyle::default(
                    self.local_state.style.color_theme,
                )),
                _ => SyntaxTheme::Default,
            };
            self.syntax_theme = Some(
                HighlightingStyle::from(
                    self.local_state
                        .style
                        .syntax_theme
                        .clone()
                        .build(self.local_state.style.color_theme),
                )
                .styles
                .iter()
                .map(|(tt, ts)| (tt.clone(), ts.clone()))
                .collect(),
            )
        }
        ui.end_row();
        match &mut self.local_state.style.syntax_theme {
            SyntaxTheme::Default => {}
            SyntaxTheme::File(path) => {
                ui.label("Theme File");
                ui.horizontal(|ui| {
                    if !path.exists() {
                        ui.label(
                            egui::RichText::new(format!("⚠️ {}", path.to_string_lossy()))
                                .color(egui::Color32::RED),
                        );
                    } else {
                        ui.label(
                            egui::RichText::new(
                                path.file_name()
                                    .map(|f| f.to_string_lossy())
                                    .unwrap_or_default(),
                            )
                            .color(ui.style().visuals.weak_text_color()),
                        );
                        let mut stringbuf = String::new();
                        if let Ok(Ok(_)) =
                            std::fs::File::open(path).map(|mut f| f.read_to_string(&mut stringbuf))
                        {
                            match toml::de::from_str::<HighlightingStyle>(&stringbuf) {
                                Ok(style) => {
                                    ui.label(style.name);
                                }
                                Err(e) => {
                                    ui.label(
                                        egui::RichText::new(format!("⚠️ {e}"))
                                            .color(egui::Color32::RED),
                                    );
                                }
                            }
                        }
                    }
                    ui.button("🔎")
                    // todo: file selection
                });
                ui.end_row();
            }
            SyntaxTheme::Custom(theme) => {
                ui.label_with_info("Theme Name", "Will be included when exporting");
                self.modified |= ui.text_edit_singleline(&mut theme.name).changed();
                ui.end_row();
                ui.label_with_info(
                    "Default Style",
                    "The styling used for elements not specified below",
                );
                self.modified |= token_style_edit(&mut theme.default_style, ui);
                ui.end_row();
                if let Some(tokens) = &mut self.syntax_theme {
                    let mut delete_idx = None;
                    for (idx, (token_type, token_style)) in tokens.iter_mut().enumerate() {
                        let (modified, delete) = token_type_sel(idx, token_type, ui);
                        self.modified |= modified;
                        if delete {
                            delete_idx = Some(idx)
                        }
                        self.modified |= token_style_edit(token_style, ui);
                        ui.end_row();
                    }
                    if let Some(idx) = delete_idx {
                        tokens.remove(idx);
                        self.modified = true;
                    }
                    if ui.add_sized((18.0, 18.0), egui::Button::new("+")).clicked() {
                        tokens.push((TokenType::Default, TokenStyle::from(ColorSpec::white())));
                        self.modified = true;
                    }
                }
            }
        }
    }
}

fn token_style_edit(style: &mut TokenStyle, ui: &mut egui::Ui) -> bool {
    let mut modified = false;
    ui.horizontal(|ui| {
        let mut color = style.color.to_f32_array();
        if ui.color_edit_button_rgb(&mut color).changed() {
            modified = true;
            style.color = color.into();
        }
        let bg_change = if let Some(bg) = &mut style.bgcolor {
            let disable = ui.selectable_label(true, "background:").clicked();
            let mut bgcol = bg.to_f32_array();
            if ui.color_edit_button_rgb(&mut bgcol).changed() {
                modified = true;
                *bg = bgcol.into();
            };
            if disable {
                Some(false)
            } else {
                None
            }
        } else {
            let enable = ui.selectable_label(false, "background:").clicked();
            ui.add_enabled_ui(false, |ui| {
                ui.color_edit_button_rgb(&mut [0.0, 0.0, 0.0]);
            });
            if enable {
                Some(true)
            } else {
                None
            }
        };
        if let Some(new_state) = bg_change {
            modified = true;
            if new_state {
                style.bgcolor = Some(ColorSpec::black());
            } else {
                style.bgcolor = None;
            }
        }
        if ui.selectable_label(style.bold, "bold").clicked() {
            style.bold = !style.bold;
            modified = true;
        }
        if ui.selectable_label(style.italic, "italic").clicked() {
            style.italic = !style.italic;
            modified = true;
        }
        if ui.selectable_label(style.underlined, "underline").clicked() {
            style.underlined = !style.underlined;
            modified = true;
        }
    });
    modified
}

fn token_type_sel(idx: usize, token_type: &mut TokenType, ui: &mut egui::Ui) -> (bool, bool) {
    let mut delete = false;
    let mut modified = false;
    ui.horizontal(|ui| {
        delete = ui.add_sized((18.0, 18.0), egui::Button::new("-")).clicked();
        let mut type_sel = match token_type {
            TokenType::Default => 0,
            TokenType::Variable => 1,
            TokenType::Immediate => 2,
            TokenType::String => 3,
            TokenType::Function => 4,
            TokenType::Operator => 5,
            TokenType::Keyword => 6,
            TokenType::Scope(_) => 7,
            TokenType::Comment => 8,
            TokenType::Error => 9,
        };
        if egui::ComboBox::from_id_salt(format!("token_type_sel_{idx}"))
            .show_index(ui, &mut type_sel, 10, |idx| match idx {
                0 => "None",
                1 => "Variable",
                2 => "Immediate",
                3 => "String",
                4 => "Function",
                5 => "Operator",
                6 => "Keyword",
                7 => "Scope",
                8 => "Comment",
                9 => "Error",
                _ => unreachable!(),
            })
            .changed()
        {
            *token_type = match type_sel {
                0 => TokenType::Default,
                1 => TokenType::Variable,
                2 => TokenType::Immediate,
                3 => TokenType::String,
                4 => TokenType::Function,
                5 => TokenType::Operator,
                6 => TokenType::Keyword,
                7 => TokenType::Scope(0),
                8 => TokenType::Comment,
                9 => TokenType::Error,
                _ => unreachable!(),
            };
            modified = true;
        }
        if let TokenType::Scope(level) = token_type {
            ui.add(egui::DragValue::new(level));
        }
    });
    (modified, delete)
}
