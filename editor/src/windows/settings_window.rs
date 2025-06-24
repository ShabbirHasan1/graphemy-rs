use graphemy::{
    character::{LineCap, LineJoin, PenStroke, RectanglePen, StrokeSettings},
    layout::linebreak::{LineSkip, LineWrapTrigger},
    save::{gui::EditorGuide, metadata::SaveMetadata},
    settings::{FileSettings, WritingDirection},
};

use crate::{
    file_handle::FileHandle,
    util::{self, CloseHandler},
};

/// The settings window state
pub struct SettingsWindow {
    /// Whether the window is focused
    pub focused: bool,
    /// The local copy of the settings
    local_state: FileSettings,
    /// The local copy of the metadata
    local_metadata: SaveMetadata,
    /// The local copy of the stroke settings
    strokes_local: Vec<(String, StrokeSettings)>,
    /// The local copy of the stroke settings
    pens_local: Vec<(String, PenStroke)>,
    /// A local copy of the line break trigger characters
    linebreak_allowed_local: String,
    /// The currently active tab
    active_tab: SettingsTab,
    /// Whether the local settings have been modified
    pub modified: bool,
    /// The save data to save to
    savefile: FileHandle,
    /// Handles closing the window
    try_close: CloseHandler,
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
    pub fn new(savefile: FileHandle) -> Self {
        Self {
            focused: false,
            local_state: savefile.borrow().settings.clone(),
            local_metadata: savefile.borrow().metadata.clone(),
            strokes_local: savefile
                .borrow()
                .settings
                .stroke_settings
                .iter()
                .map(|(name, stroke)| (name.clone(), stroke.clone()))
                .collect(),
            pens_local: savefile
                .borrow()
                .settings
                .pens
                .iter()
                .map(|(name, stroke)| (name.clone(), stroke.clone()))
                .collect(),
            linebreak_allowed_local: match &savefile.borrow().settings.line_wrap.trigger {
                LineWrapTrigger::AllowedChars(chars) => chars.join("\n"),
                _ => "".to_string(),
            },
            active_tab: SettingsTab::General,
            modified: false,
            savefile: savefile.clone(),
            try_close: CloseHandler::new(),
        }
    }

    /// Renders the settings window
    pub fn show(&mut self, ui: &mut egui::Ui) {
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
                    .selectable_label(self.active_tab == SettingsTab::Typeset, "Typesetting")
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
                ui.add_enabled_ui(self.modified, |ui| {
                    if ui.button("Apply").clicked() {
                        self.save();
                    }
                    if ui.button("Save").clicked() {
                        self.save();
                        self.try_close.force_close();
                    }
                });
                if ui
                    .button(if self.modified { "Discard" } else { "Close" })
                    .clicked()
                {
                    self.try_close.force_close();
                }
            })
        });
        egui::CentralPanel::default().show_inside(ui, |ui| match self.active_tab {
            SettingsTab::Metadata => self.show_metadata(ui),
            SettingsTab::General => self.show_general(ui),
            SettingsTab::Stroke => self.show_stroke(ui),
            SettingsTab::Typeset => self.show_typeset(ui),
            SettingsTab::Editor => self.show_editor(ui),
        });
        if self.try_close.update(ui, "Settings", true) {
            self.save();
        }
    }

    /// Copies the local copy of the settings back to the main save data
    fn save(&mut self) {
        self.savefile.modify(|sf| {
            sf.settings = self.local_state.clone();
            sf.metadata = self.local_metadata.clone();
            sf.settings.stroke_settings = self.strokes_local.clone().into_iter().collect();
            sf.settings.pens = self.pens_local.clone().into_iter().collect();
        });
        self.modified = false;
    }

    fn show_metadata(&mut self, ui: &mut egui::Ui) {
        egui::Grid::new("settings_panel")
            .num_columns(2)
            .show(ui, |ui| {
                ui.label("Script Name");
                self.modified |= ui
                    .text_edit_singleline(&mut self.local_metadata.name)
                    .changed();
                ui.end_row();
                ui.label("Native Name")
                    .on_hover_text("displayed in the writing system");
                self.modified |= ui
                    .text_edit_singleline(&mut self.local_metadata.native_name)
                    .changed();
                ui.end_row();
                ui.label("Designed By").on_hover_text(
                    "intended for use if you implemented the script in \
                        graphemy but are not the original designer",
                );
                self.modified |= ui
                    .text_edit_singleline(&mut self.local_metadata.designer)
                    .changed();
                ui.end_row();
                ui.label("License");
                self.modified |= ui
                    .text_edit_singleline(&mut self.local_metadata.license)
                    .changed();
                ui.end_row();
                ui.label("Description").on_hover_text("markdown allowed");
                egui::ScrollArea::vertical()
                    .max_height(ui.available_height())
                    .min_scrolled_height(150.0)
                    .show(ui, |ui| {
                        self.modified |= ui
                            .add_sized(
                                ui.available_size(),
                                egui::TextEdit::multiline(&mut self.local_metadata.description),
                            )
                            .changed();
                    });
                ui.end_row();
            });
    }

    /// Renders the general tab
    fn show_general(&mut self, ui: &mut egui::Ui) {
        egui::Grid::new("settings_panel")
            .num_columns(2)
            .show(ui, |ui| {
                ui.label("Character Size");
                self.modified |= ui
                    .add_sized(
                        (40.0, 18.0),
                        egui::DragValue::new(&mut self.local_state.char_size),
                    )
                    .changed();
                ui.end_row();
                ui.label("Writing Direction");
                let mut dir_sel = self.local_state.main_direction.list_index();
                if egui::ComboBox::new("settings_writing_dir", "")
                    .show_index(ui, &mut dir_sel, 5, |idx| match idx {
                        0 => "Left to Right",
                        1 => "Right to Left",
                        2 => "Top Down",
                        3 => "Bottom Up",
                        4 => "Custom",
                        _ => "???",
                    })
                    .changed()
                {
                    self.local_state.main_direction = WritingDirection::from_index(dir_sel);
                    self.modified = true;
                }
                ui.end_row();
                ui.label("Boustrophedon Mode");
                self.modified |= ui
                    .checkbox(&mut self.local_state.boustrophedon, "")
                    .changed();
                ui.end_row();
            });
    }

    /// Renders the stroke settings tab
    fn show_stroke(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Uniform Strokes");
            egui::Grid::new("settings_stroke_list")
                .min_col_width(10.0)
                .max_col_width(75.0)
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
                        if ui
                            .add(egui::Button::new("-").min_size((18.0, 18.0).into()))
                            .clicked()
                        {
                            queue_delete = Some(idx);
                        };
                        self.modified |= ui
                            .add(egui::TextEdit::singleline(name).desired_width(75.0))
                            .changed();
                        let mut cap_idx = stroke.cap as usize;
                        if egui::ComboBox::new(format!("settings_stroke_{name}_cap"), "")
                            .width(75.0)
                            .show_index(ui, &mut cap_idx, 3, |idx| match idx {
                                0 => "Butt",
                                1 => "Round",
                                2 => "Square",
                                _ => unreachable!(),
                            })
                            .changed()
                        {
                            self.modified = true;
                            stroke.cap = match cap_idx {
                                0 => LineCap::Butt,
                                1 => LineCap::Round,
                                2 => LineCap::Square,
                                _ => unreachable!(),
                            };
                        };
                        let mut join_idx = stroke.join as usize;
                        if egui::ComboBox::new(format!("settings_stroke_{name}_join"), "")
                            .width(75.0)
                            .show_index(ui, &mut join_idx, 3, |idx| match idx {
                                0 => "Miter",
                                1 => "Round",
                                2 => "Bevel",
                                _ => unreachable!(),
                            })
                            .changed()
                        {
                            self.modified = true;
                            stroke.join = match join_idx {
                                0 => LineJoin::Miter,
                                1 => LineJoin::Round,
                                2 => LineJoin::Bevel,
                                _ => unreachable!(),
                            };
                        };
                        self.modified |= ui
                            .add_sized(
                                (50.0, 18.0),
                                egui::DragValue::new(&mut stroke.width).speed(0.05),
                            )
                            .changed();
                        ui.end_row();
                    }
                    if let Some(idx) = queue_delete {
                        self.strokes_local.remove(idx);
                        self.modified = true;
                    }
                    if ui
                        .add(egui::Button::new("+").min_size((15.0, 15.0).into()))
                        .clicked()
                    {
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
                        self.modified = true;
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
                        self.modified |= ui
                            .add_sized((100.0, 18.0), egui::TextEdit::singleline(name))
                            .changed();
                        match pen {
                            PenStroke::Rect(rect) => {
                                ui.label("rectangle");
                                ui.menu_button("settings", |ui| {
                                    ui.horizontal(|ui| {
                                        self.modified |= ui
                                            .add(egui::DragValue::new(&mut rect.height))
                                            .changed();
                                        self.modified |=
                                            ui.add(egui::DragValue::new(&mut rect.width)).changed();
                                        self.modified |= ui.drag_angle(&mut rect.angle).changed();
                                    });
                                });
                            }
                        }
                        ui.end_row();
                    }
                    if let Some(idx) = queue_delete {
                        self.pens_local.remove(idx);
                        self.modified = true;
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
                        self.modified = true;
                    };
                });
            ui.allocate_space(ui.available_size());
        });
    }

    /// Shows the line break settings tab
    fn show_typeset(&mut self, ui: &mut egui::Ui) {
        egui::Grid::new("settings_typeset")
            .num_columns(2)
            .min_col_width(150.0)
            .show(ui, |ui| {
                ui.label("Line Break Trigger");
                let mut trig_selected = self.local_state.line_wrap.trigger.to_index();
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
                    self.local_state.line_wrap.trigger = LineWrapTrigger::from_index(trig_selected);
                    if let LineWrapTrigger::AllowedChars(chars) =
                        &self.local_state.line_wrap.trigger
                    {
                        self.linebreak_allowed_local = chars.join("\n");
                    }
                    self.modified = true;
                }
                ui.end_row();
                if let LineWrapTrigger::AllowedChars(chars) =
                    &mut self.local_state.line_wrap.trigger
                {
                    ui.label("");
                    if ui
                        .text_edit_multiline(&mut self.linebreak_allowed_local)
                        .changed()
                    {
                        *chars = self
                            .linebreak_allowed_local
                            .split_whitespace()
                            .map(|s| s.to_string())
                            .collect();
                        self.modified = true;
                    };
                    ui.end_row();
                }
                ui.label("Line Break Offset");
                let mut skip_selected = self.local_state.line_wrap.skip.to_index();
                if egui::ComboBox::new("settings_linebreak_offset", "")
                    .show_index(ui, &mut skip_selected, 2, |idx| match idx {
                        0 => "Static",
                        1 => "Dynamic",
                        _ => "???",
                    })
                    .changed()
                {
                    self.local_state.line_wrap.skip = LineSkip::from_index(skip_selected);
                    self.modified = true;
                }
                ui.end_row();
                ui.label("");
                match &mut self.local_state.line_wrap.skip {
                    LineSkip::Static(v) => {
                        ui.horizontal(|ui| {
                            self.modified |= ui
                                .add(egui::DragValue::new(&mut v.x).prefix("x "))
                                .changed();
                            self.modified |= ui
                                .add(egui::DragValue::new(&mut v.y).prefix("y "))
                                .changed();
                        });
                    }
                    LineSkip::Auto(dir, offset) => {
                        let mut dir_sel = dir.list_index();
                        ui.horizontal(|ui| {
                            if egui::ComboBox::new("settings_writing_dir", "")
                                .show_index(ui, &mut dir_sel, 5, |idx| match idx {
                                    0 => "Left to Right",
                                    1 => "Right to Left",
                                    2 => "Top Down",
                                    3 => "Bottom Up",
                                    4 => "Custom",
                                    _ => "???",
                                })
                                .changed()
                            {
                                *dir = WritingDirection::from_index(dir_sel);
                                self.modified = true;
                            }
                            self.modified |= ui
                                .add(egui::DragValue::new(offset).prefix("offset "))
                                .changed();
                        });
                    }
                }
                ui.end_row();
                ui.label("Space Width");
                ui.horizontal(|ui| {
                    self.modified |= ui
                        .add(
                            egui::DragValue::new(&mut self.local_state.justify.min_space)
                                .speed(0.1)
                                .prefix("min ")
                                .range(0.0..=self.local_state.justify.default_space),
                        )
                        .changed();
                    self.modified |= ui
                        .add(
                            egui::DragValue::new(&mut self.local_state.justify.default_space)
                                .speed(0.1)
                                .range(self.local_state.justify.min_space..=f32::INFINITY),
                        )
                        .changed();
                    self.modified |= ui
                        .add(
                            egui::DragValue::new(&mut self.local_state.justify.max_space)
                                .speed(0.1)
                                .prefix("max ")
                                .range(self.local_state.justify.default_space..=f32::INFINITY),
                        )
                        .changed();
                });
                ui.end_row();
            });
        ui.separator();
        ui.heading("Default Typeset Settings");
        self.modified |= util::show_typeset_settings(
            "settings_typeset_settings",
            &mut self.local_state.typeset,
            ui,
        );
    }

    fn show_editor(&mut self, ui: &mut egui::Ui) {
        egui::Grid::new("editor_settings")
            .num_columns(2)
            .show(ui, |ui| {
                ui.label("Grid Size");
                self.modified |= ui
                    .add_sized(
                        (40.0, 18.0),
                        egui::DragValue::new(&mut self.local_state.grid_size),
                    )
                    .changed();
                ui.end_row();
                ui.label("Show Default Grid");
                self.modified |= ui
                    .checkbox(&mut self.local_state.editor.default_grid, "")
                    .changed();
                ui.end_row();
            });
        ui.separator();
        ui.label("Editor Guides");
        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Grid::new("settings_stroke_list")
                .min_col_width(18.0)
                .num_columns(4)
                .show(ui, |ui| {
                    let mut queue_delete = None;

                    for (idx, guide) in self.local_state.editor.guides.iter_mut().enumerate() {
                        if ui
                            .add(egui::Button::new("-").min_size((18.0, 18.0).into()))
                            .clicked()
                        {
                            queue_delete = Some(idx);
                        };
                        self.modified |= ui
                            .add(
                                egui::DragValue::new(&mut guide.origin.x)
                                    .speed(0.1)
                                    .prefix("x "),
                            )
                            .changed();
                        self.modified |= ui
                            .add(
                                egui::DragValue::new(&mut guide.origin.y)
                                    .speed(0.1)
                                    .prefix("y "),
                            )
                            .changed();
                        self.modified |= ui.drag_angle(&mut guide.angle).changed();
                        ui.end_row();
                    }

                    if let Some(idx) = queue_delete {
                        self.local_state.editor.guides.remove(idx);
                        self.modified = true;
                    }
                    if ui
                        .add(egui::Button::new("+").min_size((18.0, 18.0).into()))
                        .clicked()
                    {
                        self.local_state.editor.guides.push(EditorGuide::default());
                        self.modified = true;
                    };
                });
        });
    }

    /// Starts the closing sequence
    pub fn try_close(&mut self) {
        self.try_close.try_close(self.modified);
    }

    /// Returns `true` if the window should close
    pub fn should_close(&mut self) -> bool {
        self.try_close.should_close(false)
    }
}
