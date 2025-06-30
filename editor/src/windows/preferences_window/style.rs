use std::path::PathBuf;

use graphemy_syntax::TokenType;

use crate::{
    preferences::{
        BuiltinCharEditTheme, BuiltinSyntaxTheme, BuiltinTheme, BuiltinUiTheme, ColorTheme,
        SaveToToml, StructureTheme, SyntaxTheme, UiOverrides, UiTheme, WidgetTheme,
    },
    syntax::{HighlightingStyle, TokenStyle},
    util::{ColorSpec, GmyWidgets},
    windows::char_editor::theme::{
        CharEditNodeShape, CharEditNodeTheme, CharEditStroke, CharEditTheme,
    },
};

use super::PreferencesWindow;

/// Sub-sections within the style tab
pub(super) enum StyleSection {
    General,
    CharEdit,
    Syntax,
}

impl PreferencesWindow {
    /// Renders the general UI theme settings
    pub(super) fn show_style_general(&mut self, ui: &mut egui::Ui) {
        ui.label("UI Zoom");
        let mut cur_zoom = ui.ctx().zoom_factor();
        ui.add(
            egui::DragValue::new(&mut cur_zoom)
                .speed(0.1)
                .range(0.5..=2.0),
        );
        if cur_zoom != self.local_state.style.zoom {
            self.local_state.style.zoom = cur_zoom;
            ui.ctx().set_zoom_factor(cur_zoom);
            self.modified = true;
        }
        ui.end_row();
        ui.label("UI Color Theme");
        let mut theme_sel = match self.local_state.style.theme {
            UiTheme::Base(ColorTheme::Dark) => 0,
            UiTheme::Base(ColorTheme::Light) => 1,
            UiTheme::Builtin(_) => 2,
            UiTheme::File(_) => 3,
            UiTheme::Custom(_) => 4,
        };
        if egui::ComboBox::from_id_salt("prefs_color_theme")
            .show_index(ui, &mut theme_sel, 4, |idx| match idx {
                0 => "Dark",
                1 => "Light",
                2 => "Built-in",
                3 => "From File",
                4 => "Custom",
                _ => unreachable!(),
            })
            .changed()
        {
            self.modified = true;
            self.local_state.style.theme = match theme_sel {
                0 => UiTheme::Base(ColorTheme::Dark),
                1 => UiTheme::Base(ColorTheme::Light),
                2 => UiTheme::Builtin(BuiltinUiTheme::from_idx(0)),
                3 => UiTheme::File(
                    self.theme_files
                        .first()
                        .map(|(_, p)| p.clone())
                        .unwrap_or_default(),
                ),
                4 => UiTheme::Custom(UiOverrides::default()),
                _ => todo!(),
            }
        };
        ui.end_row();
        match &mut self.local_state.style.theme {
            UiTheme::Base(_) => {}
            UiTheme::Builtin(theme) => {
                self.modified |= builtin_theme_sel(theme, ui, "main_builtin_theme_sel");
            }
            UiTheme::File(path) => {
                self.modified |= theme_load(&self.theme_files, path, ui, "main_theme_sel");
            }
            UiTheme::Custom(theme) => {
                self.modified |= theme_save(theme, ui);
                ui.label("Base Theme");
                let mut base_sel = match theme.base {
                    ColorTheme::Dark => 0,
                    ColorTheme::Light => 1,
                };
                if egui::ComboBox::from_id_salt("main_theme_base_sel")
                    .show_index(ui, &mut base_sel, 2, |idx| match idx {
                        0 => "Dark",
                        1 => "Light",
                        _ => unreachable!(),
                    })
                    .changed()
                {
                    self.modified = true;
                    theme.base = match base_sel {
                        0 => ColorTheme::Dark,
                        1 => ColorTheme::Light,
                        _ => unreachable!(),
                    }
                };
                ui.end_row();
                let label_width = 85.0;
                ui.label("Background");
                ui.horizontal(|ui| {
                    self.modified |=
                        toggle_color(&mut theme.extreme_bg, "extreme", label_width, ui);
                    self.modified |= toggle_color(&mut theme.faint_bg, "faint", label_width, ui);
                    self.modified |= toggle_color(&mut theme.code_bg, "code", label_width, ui);
                });
                ui.end_row();
                ui.label("Foreground");
                ui.horizontal(|ui| {
                    self.modified |= toggle_color(&mut theme.warn_fg, "warn", label_width, ui);
                    self.modified |= toggle_color(&mut theme.error_fg, "error", label_width, ui);
                    self.modified |= toggle_color(&mut theme.link, "link", label_width, ui);
                });
                ui.end_row();
                ui.label("Windows");
                ui.horizontal(|ui| {
                    self.modified |= toggle_color(&mut theme.window_fill, "fill", label_width, ui);
                    self.modified |=
                        toggle_color(&mut theme.window_stroke, "stroke", label_width, ui);
                });
                ui.end_row();
                ui.label("Panels");
                self.modified |= toggle_color(&mut theme.panel_fill, "fill", label_width, ui);
                ui.end_row();
                ui.label("Selections");
                ui.horizontal(|ui| {
                    self.modified |= toggle_color(&mut theme.sel_bg, "background", label_width, ui);
                    self.modified |= toggle_color(&mut theme.sel_fg, "foreground", label_width, ui);
                });
                ui.end_row();
                ui.label("Widgets");
                ui.end_row();
                ui.label("Noninteractive");
                self.modified |= widget_theme(&mut theme.widget_noninteractive, ui);
                ui.end_row();
                ui.label("Inactive");
                self.modified |= widget_theme(&mut theme.widget_inactive, ui);
                ui.end_row();
                ui.label("Active");
                self.modified |= widget_theme(&mut theme.widget_active, ui);
                ui.end_row();
                ui.label("Hovered");
                self.modified |= widget_theme(&mut theme.widget_hovered, ui);
                ui.end_row();
                ui.label("Open");
                self.modified |= widget_theme(&mut theme.widget_open, ui);
                ui.end_row();
            }
        }
    }

    /// Renders syntax highlighting theme settings
    pub(super) fn show_syntax(&mut self, ui: &mut egui::Ui) {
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
            SyntaxTheme::Builtin(_) => 1,
            SyntaxTheme::File(_) => 2,
            SyntaxTheme::Custom(_) => 3,
        };
        if egui::ComboBox::new("prefs_syntax_theme", "")
            .show_index(ui, &mut sel, 4, |idx| match idx {
                0 => "Default",
                1 => "Built-in",
                2 => "From File",
                3 => "Custom",
                _ => unreachable!(),
            })
            .changed()
        {
            self.modified = true;
            self.local_state.style.syntax_theme = match sel {
                1 => SyntaxTheme::Builtin(BuiltinSyntaxTheme::from_idx(0)),
                2 => SyntaxTheme::File(
                    self.syntax_theme_files
                        .first()
                        .map(|(_, p)| p.clone())
                        .unwrap_or_default(),
                ),
                3 => SyntaxTheme::Custom(HighlightingStyle::default(
                    self.local_state.style.theme_base(),
                )),
                _ => SyntaxTheme::Default,
            };
            self.syntax_theme = Some(
                HighlightingStyle::from(
                    self.local_state
                        .style
                        .syntax_theme
                        .clone()
                        .build(self.local_state.style.theme_base()),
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
            SyntaxTheme::Builtin(theme) => {
                self.modified |= builtin_theme_sel(theme, ui, "builtin_syntax_theme_sel");
            }
            SyntaxTheme::File(path) => {
                self.modified |= theme_load(&self.syntax_theme_files, path, ui, "syntax_theme_sel");
            }
            SyntaxTheme::Custom(theme) => {
                self.modified |= theme_save(theme, ui);
                ui.label("Background Color");
                ui.color_spec_edit(&mut theme.editor_bg);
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
                    if ui.square_button("+").clicked() {
                        tokens.push((TokenType::Default, TokenStyle::from(ColorSpec::white())));
                        self.modified = true;
                    }
                }
            }
        }
    }

    /// Renders character editor theme settings
    pub(super) fn show_editor(&mut self, ui: &mut egui::Ui) {
        ui.label("Editor Theme");
        let mut sel = match self.local_state.style.char_edit_theme {
            StructureTheme::Default => 0,
            StructureTheme::Builtin(_) => 1,
            StructureTheme::File(_) => 2,
            StructureTheme::Custom(_) => 3,
        };
        if egui::ComboBox::new("prefs_char_edit_theme", "")
            .show_index(ui, &mut sel, 4, |idx| match idx {
                0 => "Default",
                1 => "Built-in",
                2 => "From File",
                3 => "Custom",
                _ => unreachable!(),
            })
            .changed()
        {
            self.modified = true;
            self.local_state.style.char_edit_theme = match sel {
                1 => StructureTheme::Builtin(BuiltinCharEditTheme::from_idx(0)),
                2 => StructureTheme::File(
                    self.char_edit_theme_files
                        .first()
                        .map(|(_, p)| p.clone())
                        .unwrap_or_default(),
                ),
                3 => {
                    StructureTheme::Custom(CharEditTheme::new(self.local_state.style.theme_base()))
                }
                _ => StructureTheme::Default,
            };
        }
        ui.end_row();
        match &mut self.local_state.style.char_edit_theme {
            StructureTheme::Default => {}
            StructureTheme::Builtin(theme) => {
                self.modified |= builtin_theme_sel(theme, ui, "char_edit_builtin_theme_sel");
            }
            StructureTheme::File(path) => {
                self.modified |=
                    theme_load(&self.char_edit_theme_files, path, ui, "char_edit_theme_sel");
            }
            StructureTheme::Custom(theme) => {
                self.modified |= theme_save(theme, ui);
                ui.label("Background Color");
                self.modified |= ui.color_spec_edit(&mut theme.bg).changed();
                ui.end_row();
                ui.label("Grid Lines");
                ui.horizontal(|ui| {
                    ui.fixed_width_label("Outline", 133.0);
                    self.modified |= stroke_style_edit(&mut theme.grid_major, ui);
                    ui.fixed_width_label("Grid", 133.0);
                    self.modified |= stroke_style_edit(&mut theme.grid_minor, ui);
                });
                ui.end_row();
                ui.label("");
                ui.horizontal(|ui| {
                    ui.fixed_width_label("Custom Guide", 133.0);
                    self.modified |= stroke_style_edit(&mut theme.guide, ui);
                });
                ui.end_row();
                ui.label("Bounding Boxes");
                ui.horizontal(|ui| {
                    ui.fixed_width_label("Reference", 133.0);
                    self.modified |= stroke_style_edit(&mut theme.reference_outline, ui);
                    ui.fixed_width_label("Container", 133.0);
                    self.modified |= stroke_style_edit(&mut theme.container_outline, ui);
                });
                ui.end_row();
                ui.label("");
                ui.horizontal(|ui| {
                    ui.fixed_width_label("Character", 133.0);
                    self.modified |= stroke_style_edit(&mut theme.bounding_box, ui);
                });
                ui.end_row();
                ui.label("Paths");
                ui.horizontal(|ui| {
                    ui.fixed_width_label("Main", 133.0);
                    self.modified |= stroke_style_edit(&mut theme.path_major, ui);
                    ui.fixed_width_label("Handle", 133.0);
                    self.modified |= stroke_style_edit(&mut theme.path_handle, ui);
                });
                ui.end_row();
                ui.label("Origin Marker");
                self.modified |=
                    node_style_edit(&mut theme.origin, ui, "prefs_charedit_origin_node");
                ui.end_row();
                ui.label("Reference");
                self.modified |=
                    node_style_edit(&mut theme.reference_pos, ui, "prefs_charedit_ref_node");
                ui.end_row();
                ui.label("Container");
                self.modified |= node_style_edit(
                    &mut theme.container_pos,
                    ui,
                    "prefs_charedit_container_node",
                );
                ui.end_row();
                ui.label("Path Nodes");
                self.modified |=
                    node_style_edit(&mut theme.path_node_major, ui, "prefs_charedit_path_node");
                ui.end_row();
                ui.label("Path Handles");
                self.modified |= node_style_edit(
                    &mut theme.path_node_handle,
                    ui,
                    "prefs_charedit_path_handle_node",
                );
                ui.end_row();
                ui.label("Anchor Positions");
                self.modified |=
                    node_style_edit(&mut theme.anchor_node, ui, "prefs_charedit_anchor_node");
                ui.end_row();
                ui.label("Anchor Reference");
                self.modified |= stroke_style_edit(&mut theme.anchor_line, ui);
                ui.end_row();
                ui.label("Selections");
                ui.horizontal(|ui| {
                    ui.fixed_width_label("Selected", 181.0);
                    ui.color_spec_edit(&mut theme.selection);
                    ui.fixed_width_label("Hovered", 181.0);
                    ui.color_spec_edit(&mut theme.hover);
                });
            }
        }
    }
}

/// Renders a theme file select dropdown
fn theme_load(
    files: &Vec<(String, PathBuf)>,
    path: &mut PathBuf,
    ui: &mut egui::Ui,
    id: &str,
) -> bool {
    let mut modified = false;
    ui.label("Theme File");
    ui.horizontal(|ui| {
        if files.len() == 0 {
            ui.add_enabled_ui(false, |ui| {
                egui::ComboBox::from_id_salt(id).show_index(ui, &mut 0, 1, |_| "no themes found")
            });
        } else {
            let mut sel_id = files.iter().position(|(_, p)| path == p).unwrap_or(0);
            if egui::ComboBox::from_id_salt(id)
                .show_index(ui, &mut sel_id, files.len(), |idx| &files[idx].0)
                .changed()
            {
                *path = files[sel_id].1.clone();
                modified = true;
            };
        }
        if !path.exists() {
            ui.label(egui::RichText::new("⚠️ invalid file").color(egui::Color32::RED));
        }
    });
    ui.end_row();
    modified
}

/// Renders a theme save textbox
fn theme_save(theme: &mut impl SaveToToml, ui: &mut egui::Ui) -> bool {
    let mut modified = false;
    ui.label("Theme Name");
    ui.horizontal(|ui| {
        modified |= ui.text_edit_singleline(theme.name_mut()).changed();
        if ui.button("Save").clicked() {
            theme.save();
        };
        ui.info_tooltip("Theme files are stored in the graphemy preferences folder");
    });
    ui.end_row();
    modified
}

/// Generates a dropdown for selecting from built in themes
fn builtin_theme_sel<T: BuiltinTheme>(theme: &mut T, ui: &mut egui::Ui, id: &str) -> bool {
    let mut modified = false;
    ui.label("Theme");
    let mut sel_id = theme.to_idx();
    if egui::ComboBox::from_id_salt(id)
        .show_index(ui, &mut sel_id, T::num_options(), |idx| {
            T::from_idx(idx).name()
        })
        .changed()
    {
        *theme = T::from_idx(sel_id);
        modified = true;
    };
    ui.end_row();
    modified
}

/// Renders a togglable color selector
fn toggle_color(
    color: &mut Option<ColorSpec>,
    name: &str,
    label_size: f32,
    ui: &mut egui::Ui,
) -> bool {
    let mut modified = false;
    ui.horizontal(|ui| {
        let resp = ui.selectable_label(color.is_some(), name);
        ui.allocate_space(((label_size - resp.rect.size().x).max(0.0), 0.0).into());
        if resp.clicked() {
            modified = true;
            *color = match color {
                Some(_) => None,
                None => Some(ColorSpec::white()),
            }
        }
        modified |= ui.color_spec_edit_opt(color.as_mut()).changed();
    });
    modified
}

/// Renders a set of togglable color selectors for a [WidgetTheme]
fn widget_theme(style: &mut WidgetTheme, ui: &mut egui::Ui) -> bool {
    let mut modified = false;
    ui.horizontal(|ui| {
        modified |= toggle_color(&mut style.bg_fill, "background", 85.0, ui);
        modified |= toggle_color(&mut style.weak_bg_fill, "weak bg", 85.0, ui);
        modified |= toggle_color(&mut style.bg_stroke, "bg stroke", 85.0, ui);
        modified |= toggle_color(&mut style.fg_stroke, "foreground", 85.0, ui);
    });
    modified
}

/// Renders customization settings for a [TokenStyle]
fn token_style_edit(style: &mut TokenStyle, ui: &mut egui::Ui) -> bool {
    let mut modified = false;
    ui.horizontal(|ui| {
        modified |= ui.color_spec_edit(&mut style.color).changed();
        let bg_change = if let Some(bg) = &mut style.bgcolor {
            let disable = ui.selectable_label(true, "background:").clicked();
            modified |= ui.color_spec_edit(bg).changed();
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

/// Renders a [TokenType] selector dropdown
fn token_type_sel(idx: usize, token_type: &mut TokenType, ui: &mut egui::Ui) -> (bool, bool) {
    let mut delete = false;
    let mut modified = false;
    ui.horizontal(|ui| {
        delete = ui.square_button("-").clicked();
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

/// Renders [CharEditStroke] customization settings
fn stroke_style_edit(stroke: &mut CharEditStroke, ui: &mut egui::Ui) -> bool {
    let mut modified = false;
    ui.horizontal(|ui| {
        modified |= ui
            .add(egui::DragValue::new(&mut stroke.width).speed(0.1))
            .changed();
        modified |= ui.color_spec_edit(&mut stroke.color).changed();
    });
    modified
}

/// Renders [CharEditNodeTheme] customization settings
fn node_style_edit(node: &mut CharEditNodeTheme, ui: &mut egui::Ui, id: &str) -> bool {
    let mut modified = false;
    ui.horizontal(|ui| {
        let mut sel_shape = match node.shape {
            CharEditNodeShape::Round => 0,
            CharEditNodeShape::Square => 1,
        };
        if egui::ComboBox::new(id, "")
            .show_index(ui, &mut sel_shape, 2, |idx| match idx {
                0 => "Circle",
                1 => "Square",
                _ => unreachable!(),
            })
            .changed()
        {
            modified = true;
            node.shape = match sel_shape {
                0 => CharEditNodeShape::Round,
                1 => CharEditNodeShape::Square,
                _ => unreachable!(),
            }
        };
        modified |= ui
            .add(egui::DragValue::new(&mut node.size).speed(0.1))
            .changed();
        if ui.selectable_label(node.fill.is_some(), "fill:").clicked() {
            modified = true;
            if node.fill.is_some() {
                node.fill = None;
            } else {
                node.fill = Some(ColorSpec::white())
            }
        }
        modified |= ui.color_spec_edit_opt(node.fill.as_mut()).changed();
        if ui
            .selectable_label(node.outline.is_some(), "outline:")
            .clicked()
        {
            modified = true;
            if node.outline.is_some() {
                node.outline = None;
            } else {
                node.outline = Some(ColorSpec::white().into())
            }
        }
        if let Some(outline) = &mut node.outline {
            modified |= stroke_style_edit(outline, ui);
        } else {
            ui.add_enabled_ui(false, |ui| {
                stroke_style_edit(&mut ColorSpec::black().into(), ui)
            });
        }
    });
    modified
}
