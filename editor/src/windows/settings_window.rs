use graphemy::{
    character::{LineCap, LineJoin, PenStroke, RectanglePen, StrokeSettings},
    layout::linebreak::{LineSkip, LineWrapTrigger},
    save::{gui::EditorGuide, metadata::SaveMetadata},
    settings::{FileSettings, WritingDirection},
};

use crate::util;

/// The settings window state
pub struct SettingsWindow {
    /// Whether the window is open
    open: bool,
    /// The local copy of the settings
    local_state: Option<FileSettings>,
    /// The local copy of the metadata
    local_metadata: Option<SaveMetadata>,
    /// The local copy of the stroke settings
    strokes_local: Vec<(String, StrokeSettings)>,
    /// The local copy of the stroke settings
    pens_local: Vec<(String, PenStroke)>,
    /// A local copy of the line break trigger characters
    linebreak_allowed_local: String,
    /// The currently active tab
    active_tab: SettingsTab,
}

#[derive(Debug, PartialEq)]
/// The available tabs in the settings window
enum SettingsTab {
    Metadata,
    General,
    Stroke,
    Typeset,
    Editor,
}

impl SettingsWindow {
    /// Creates the settings window
    pub fn new() -> Self {
        Self {
            open: false,
            local_state: None,
            local_metadata: None,
            strokes_local: Vec::new(),
            pens_local: Vec::new(),
            linebreak_allowed_local: "".to_string(),
            active_tab: SettingsTab::General,
        }
    }

    /// Opens the settings window
    pub fn open(&mut self, settings: &FileSettings, metadata: &SaveMetadata) {
        self.open = true;
        self.local_state = Some(settings.clone());
        self.local_metadata = Some(metadata.clone());
        self.strokes_local = settings
            .stroke_settings
            .iter()
            .map(|(name, stroke)| (name.clone(), stroke.clone()))
            .collect();
        self.pens_local = settings
            .pens
            .iter()
            .map(|(name, stroke)| (name.clone(), stroke.clone()))
            .collect();
        self.linebreak_allowed_local = match &settings.line_wrap.trigger {
            LineWrapTrigger::AllowedChars(chars) => chars.join("\n"),
            _ => "".to_string(),
        }
    }

    /// Closes the settings window
    pub fn close(&mut self) {
        self.open = false;
    }

    /// Renders the settings window
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        settings: &mut FileSettings,
        metadata: &mut SaveMetadata,
        modified: &mut bool,
    ) {
        if !self.open {
            return;
        }
        let mut open = self.open;
        let mut open_window = self.open;
        egui::Window::new("Settings")
            .min_width(500.0)
            .min_height(400.0)
            .open(&mut open_window)
            .show(ctx, |ui| {
                // the top tab panel
                egui::TopBottomPanel::top("settings_tab_panel").show_inside(ui, |ui| {
                    ui.horizontal(|ui| {
                        if ui
                            .selectable_label(self.active_tab == SettingsTab::Metadata, "Metadata")
                            .clicked()
                        {
                            self.active_tab = SettingsTab::Metadata;
                        }
                        if ui
                            .selectable_label(self.active_tab == SettingsTab::General, "General")
                            .clicked()
                        {
                            self.active_tab = SettingsTab::General;
                        }
                        if ui
                            .selectable_label(self.active_tab == SettingsTab::Stroke, "Stroke")
                            .clicked()
                        {
                            self.active_tab = SettingsTab::Stroke;
                        }
                        if ui
                            .selectable_label(
                                self.active_tab == SettingsTab::Typeset,
                                "Typesetting",
                            )
                            .clicked()
                        {
                            self.active_tab = SettingsTab::Typeset;
                        }
                        if ui
                            .selectable_label(self.active_tab == SettingsTab::Editor, "Editor")
                            .clicked()
                        {
                            self.active_tab = SettingsTab::Editor;
                        }
                    })
                });

                // the bottom button panel
                egui::TopBottomPanel::bottom("settings_bottom_panel").show_inside(ui, |ui| {
                    ui.horizontal_centered(|ui| {
                        if ui.button("Apply").clicked() {
                            self.save(settings, metadata, modified);
                        }
                        if ui.button("Save").clicked() {
                            self.save(settings, metadata, modified);
                            open = false;
                        }
                        if ui.button("Discard").clicked() {
                            open = false;
                        }
                    })
                });
                match self.active_tab {
                    SettingsTab::Metadata => self.show_metadata(ui),
                    SettingsTab::General => self.show_general(ui),
                    SettingsTab::Stroke => self.show_stroke(ui),
                    SettingsTab::Typeset => self.show_typeset(ui),
                    SettingsTab::Editor => self.show_editor(ui),
                }
            });
        self.open = open & open_window;
    }

    /// Copies the local copy of the settings back to the main save data
    fn save(
        &mut self,
        settings: &mut FileSettings,
        metadata: &mut SaveMetadata,
        modified: &mut bool,
    ) {
        *settings = self.local_state.as_ref().unwrap().clone();
        *metadata = self.local_metadata.as_ref().unwrap().clone();
        settings.stroke_settings = self.strokes_local.clone().into_iter().collect();
        settings.pens = self.pens_local.clone().into_iter().collect();
        *modified = true;
    }

    fn show_metadata(&mut self, ui: &mut egui::Ui) {
        egui::Grid::new("settings_panel")
            .num_columns(2)
            .show(ui, |ui| {
                let metadata_int = self.local_metadata.as_mut().unwrap();
                ui.label("Script Name");
                ui.text_edit_singleline(&mut metadata_int.name);
                ui.end_row();
                ui.label("Native Name")
                    .on_hover_text("displayed in the writing system");
                ui.text_edit_singleline(&mut metadata_int.native_name);
                ui.end_row();
                ui.label("Designed By").on_hover_text(
                    "intended for use if you implemented the script in \
                        graphemy but are not the original designer",
                );
                ui.text_edit_singleline(&mut metadata_int.designer);
                ui.end_row();
                ui.label("License");
                ui.text_edit_singleline(&mut metadata_int.license);
                ui.end_row();
                ui.label("Description").on_hover_text("markdown allowed");
                egui::ScrollArea::vertical()
                    .max_height(ui.available_height())
                    .min_scrolled_height(250.0)
                    .show(ui, |ui| {
                        ui.add_sized(
                            ui.available_size(),
                            egui::TextEdit::multiline(&mut metadata_int.description),
                        )
                    });
                ui.end_row();
            });
    }

    /// Renders the general tab
    fn show_general(&mut self, ui: &mut egui::Ui) {
        egui::Grid::new("settings_panel")
            .num_columns(2)
            .show(ui, |ui| {
                let local_state_int = self.local_state.as_mut().unwrap();
                ui.label("Character Size");
                ui.add_sized(
                    (40.0, 18.0),
                    egui::DragValue::new(&mut local_state_int.char_size),
                );
                ui.end_row();
                ui.label("Writing Direction");
                let mut dir_sel = local_state_int.main_direction.list_index();
                egui::ComboBox::new("settings_writing_dir", "").show_index(
                    ui,
                    &mut dir_sel,
                    5,
                    |idx| match idx {
                        0 => "Left to Right",
                        1 => "Right to Left",
                        2 => "Top Down",
                        3 => "Bottom Up",
                        4 => "Custom",
                        _ => "???",
                    },
                );
                if dir_sel != local_state_int.main_direction.list_index() {
                    local_state_int.main_direction = WritingDirection::from_index(dir_sel);
                }
                ui.end_row();
                ui.label("Boustrophedon Mode");
                ui.checkbox(&mut local_state_int.boustrophedon, "");
                ui.end_row();
            });
    }

    /// Renders the stroke settings tab
    fn show_stroke(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Uniform Strokes");
            egui::Grid::new("settings_stroke_list")
                .num_columns(5)
                .striped(true)
                .show(ui, |ui| {
                    ui.label("");
                    ui.label("Name");
                    ui.label("Cap");
                    ui.label("Join");
                    ui.label("Width");
                    ui.end_row();
                    let mut queue_delete = None;
                    for (idx, (name, stroke)) in &mut self.strokes_local.iter_mut().enumerate() {
                        if ui.button("-").clicked() {
                            queue_delete = Some(idx);
                        };
                        ui.add_sized((100.0, 18.0), egui::TextEdit::singleline(name));
                        let mut cap_idx = stroke.cap as usize;
                        egui::ComboBox::new(format!("settings_stroke_{name}_cap"), "").show_index(
                            ui,
                            &mut cap_idx,
                            3,
                            |idx| match idx {
                                0 => "Butt",
                                1 => "Round",
                                2 => "Square",
                                _ => unreachable!(),
                            },
                        );
                        stroke.cap = match cap_idx {
                            0 => LineCap::Butt,
                            1 => LineCap::Round,
                            2 => LineCap::Square,
                            _ => unreachable!(),
                        };
                        let mut join_idx = stroke.join as usize;
                        egui::ComboBox::new(format!("settings_stroke_{name}_join"), "").show_index(
                            ui,
                            &mut join_idx,
                            3,
                            |idx| match idx {
                                0 => "Miter",
                                1 => "Round",
                                2 => "Bevel",
                                _ => unreachable!(),
                            },
                        );
                        stroke.join = match join_idx {
                            0 => LineJoin::Miter,
                            1 => LineJoin::Round,
                            2 => LineJoin::Bevel,
                            _ => unreachable!(),
                        };
                        ui.add_sized(
                            (50.0, 18.0),
                            egui::DragValue::new(&mut stroke.width).speed(0.05),
                        );
                        ui.end_row();
                    }
                    if let Some(idx) = queue_delete {
                        self.strokes_local.remove(idx);
                    }
                    if ui.button("+").clicked() {
                        let mut name = "new".to_string();
                        let mut count = 1;
                        while self
                            .strokes_local
                            .iter()
                            .map(|(sn, _)| *sn == name)
                            .reduce(|a, b| a | b)
                            .unwrap()
                        {
                            name = format!("new {count}");
                            count += 1;
                        }
                        self.strokes_local.push((name, StrokeSettings::default()));
                    };
                });
            ui.separator();
            ui.heading("Pens");
            egui::Grid::new("settings_pen_list")
                .num_columns(4)
                .striped(true)
                .show(ui, |ui| {
                    let mut queue_delete = None;
                    for (idx, (name, pen)) in &mut self.pens_local.iter_mut().enumerate() {
                        if ui.button("-").clicked() {
                            queue_delete = Some(idx);
                        };
                        ui.add_sized((100.0, 18.0), egui::TextEdit::singleline(name));
                        match pen {
                            PenStroke::Rect(rect) => {
                                ui.label("rectangle");
                                ui.menu_button("settings", |ui| {
                                    ui.horizontal(|ui| {
                                        ui.add(egui::DragValue::new(&mut rect.height));
                                        ui.add(egui::DragValue::new(&mut rect.width));
                                        ui.drag_angle(&mut rect.angle);
                                    });
                                });
                            }
                        }
                        ui.end_row();
                    }
                    if let Some(idx) = queue_delete {
                        self.pens_local.remove(idx);
                    }
                    if ui.button("+").clicked() {
                        let mut name = "new".to_string();
                        let mut count = 1;
                        while self
                            .pens_local
                            .iter()
                            .map(|(sn, _)| *sn == name)
                            .reduce(|a, b| a | b)
                            .unwrap_or(false)
                        {
                            name = format!("new {count}");
                            count += 1;
                        }
                        self.pens_local
                            .push((name, PenStroke::Rect(RectanglePen::default())));
                    };
                });
            ui.allocate_space(ui.available_size());
        });
    }

    /// Shows the line break settings tab
    fn show_typeset(&mut self, ui: &mut egui::Ui) {
        let local_state_int = self.local_state.as_mut().unwrap();
        let halfwidth = ui.available_width() / 2.0;
        ui.horizontal(|ui| {
            ui.label("Line Break Trigger");
            ui.allocate_space(((ui.available_width() - halfwidth).max(0.0), 0.0).into());
            let mut trig_selected = local_state_int.line_wrap.trigger.to_index();
            if egui::ComboBox::new("settings_linebreak_trig", "")
                .show_index(ui, &mut trig_selected, 4, |idx| match idx {
                    0 => "Disabled",
                    1 => "Manual",
                    2 => "Automatic",
                    3 => "On Characters",
                    _ => "???",
                })
                .changed()
            {
                local_state_int.line_wrap.trigger = LineWrapTrigger::from_index(trig_selected);
                if let LineWrapTrigger::AllowedChars(chars) = &local_state_int.line_wrap.trigger {
                    self.linebreak_allowed_local = chars.join("\n");
                }
            }
        });
        if let LineWrapTrigger::AllowedChars(chars) = &mut local_state_int.line_wrap.trigger {
            ui.horizontal(|ui| {
                ui.allocate_space(((ui.available_width() - halfwidth).max(0.0), 0.0).into());
                if ui
                    .text_edit_multiline(&mut self.linebreak_allowed_local)
                    .changed()
                {
                    *chars = self
                        .linebreak_allowed_local
                        .split_whitespace()
                        .map(|s| s.to_string())
                        .collect();
                };
            });
        }
        ui.horizontal(|ui| {
            ui.label("Line Break Offset");
            ui.allocate_space(((ui.available_width() - halfwidth).max(0.0), 0.0).into());
            let mut skip_selected = local_state_int.line_wrap.skip.to_index();
            if egui::ComboBox::new("settings_linebreak_offset", "")
                .show_index(ui, &mut skip_selected, 2, |idx| match idx {
                    0 => "Static",
                    1 => "Dynamic",
                    _ => "???",
                })
                .changed()
            {
                local_state_int.line_wrap.skip = LineSkip::from_index(skip_selected);
            }
        });
        ui.horizontal(|ui| {
            ui.allocate_space(((ui.available_width() - halfwidth).max(0.0), 0.0).into());
            match &mut local_state_int.line_wrap.skip {
                LineSkip::Static(v) => {
                    ui.add(egui::DragValue::new(&mut v.x).prefix("x "));
                    ui.add(egui::DragValue::new(&mut v.y).prefix("y "));
                }
                LineSkip::Auto(dir, offset) => {
                    let mut dir_sel = dir.list_index();
                    egui::ComboBox::new("settings_writing_dir", "").show_index(
                        ui,
                        &mut dir_sel,
                        5,
                        |idx| match idx {
                            0 => "Left to Right",
                            1 => "Right to Left",
                            2 => "Top Down",
                            3 => "Bottom Up",
                            4 => "Custom",
                            _ => "???",
                        },
                    );
                    if dir_sel != dir.list_index() {
                        *dir = WritingDirection::from_index(dir_sel);
                    }
                    ui.add(egui::DragValue::new(offset).prefix("offset "));
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label("Space Width");
            ui.allocate_space(((ui.available_width() - halfwidth).max(0.0), 0.0).into());
            ui.add(
                egui::DragValue::new(&mut local_state_int.justify.min_space)
                    .speed(0.1)
                    .prefix("min ")
                    .range(0.0..=local_state_int.justify.default_space),
            );
            ui.add(
                egui::DragValue::new(&mut local_state_int.justify.default_space)
                    .speed(0.1)
                    .prefix("default ")
                    .range(local_state_int.justify.min_space..=f32::INFINITY),
            );
            ui.add(
                egui::DragValue::new(&mut local_state_int.justify.max_space)
                    .speed(0.1)
                    .prefix("max ")
                    .range(local_state_int.justify.default_space..=f32::INFINITY),
            );
        });
        ui.separator();
        ui.heading("Default Typeset Settings");
        util::show_typeset_settings(
            "settings_typeset_settings",
            &mut local_state_int.typeset,
            ui,
        );
    }

    fn show_editor(&mut self, ui: &mut egui::Ui) {
        let local_state_int = self.local_state.as_mut().unwrap();
        egui::Grid::new("editor_settings")
            .num_columns(2)
            .show(ui, |ui| {
                ui.label("Grid Size");
                ui.add_sized(
                    (40.0, 18.0),
                    egui::DragValue::new(&mut local_state_int.grid_size),
                );
                ui.end_row();
                ui.label("Show Default Grid");
                ui.checkbox(&mut local_state_int.editor.default_grid, "");
                ui.end_row();
            });
        ui.separator();
        ui.label("Editor Guides");
        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Grid::new("settings_stroke_list")
                .num_columns(4)
                .show(ui, |ui| {
                    let mut queue_delete = None;

                    for (idx, guide) in local_state_int.editor.guides.iter_mut().enumerate() {
                        if ui.button("-").clicked() {
                            queue_delete = Some(idx);
                        };
                        ui.add(
                            egui::DragValue::new(&mut guide.origin.x)
                                .speed(0.1)
                                .prefix("x "),
                        );
                        ui.add(
                            egui::DragValue::new(&mut guide.origin.y)
                                .speed(0.1)
                                .prefix("y "),
                        );
                        ui.drag_angle(&mut guide.angle);
                        ui.end_row();
                    }

                    if let Some(idx) = queue_delete {
                        local_state_int.editor.guides.remove(idx);
                    }
                    if ui.button("+").clicked() {
                        local_state_int.editor.guides.push(EditorGuide::default());
                    };
                });
        });
    }
}
