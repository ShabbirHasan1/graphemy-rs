use crate::{
    character::{LineCap, LineJoin, StrokeSettings},
    settings::{FileSettings, WritingDirection},
};

/// The settings window state
pub struct SettingsWindow {
    /// Whether the window is open
    open: bool,
    /// The local copy of the settings
    local_state: Option<FileSettings>,
    /// The local copy of the stroke settings
    strokes_local: Vec<(String, StrokeSettings)>,
    /// The currently active tab
    active_tab: SettingsTab,
}

/// The available tabs in the settings window
enum SettingsTab {
    General,
    Stroke,
}

impl SettingsTab {
    /// Returns `true` if the general tab is selected
    pub fn is_general(&self) -> bool {
        match self {
            Self::General => true,
            _ => false,
        }
    }

    /// Returns `true` if the stroke tab is selected
    pub fn is_stroke(&self) -> bool {
        match self {
            Self::Stroke => true,
            _ => false,
        }
    }
}

impl SettingsWindow {
    /// Creates the settings window
    pub fn new() -> Self {
        Self {
            open: false,
            local_state: None,
            strokes_local: Vec::new(),
            active_tab: SettingsTab::General,
        }
    }

    /// Opens the settings window
    pub fn open(&mut self, settings: &FileSettings) {
        self.open = true;
        self.local_state = Some(settings.clone());
        self.strokes_local = settings
            .stroke_settings
            .iter()
            .map(|(name, stroke)| (name.clone(), stroke.clone()))
            .collect();
    }

    /// Closes the settings window
    pub fn close(&mut self) {
        self.open = false;
    }

    /// Renders the settings window
    pub fn show(&mut self, ctx: &egui::Context, settings: &mut FileSettings, modified: &mut bool) {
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
                            .selectable_label(self.active_tab.is_general(), "General")
                            .clicked()
                        {
                            self.active_tab = SettingsTab::General;
                        }
                        if ui
                            .selectable_label(self.active_tab.is_stroke(), "Stroke")
                            .clicked()
                        {
                            self.active_tab = SettingsTab::Stroke;
                        }
                    })
                });

                // the bottom button panel
                egui::TopBottomPanel::bottom("settings_bottom_panel").show_inside(ui, |ui| {
                    ui.horizontal_centered(|ui| {
                        if ui.button("Apply").clicked() {
                            self.save(settings, modified);
                        }
                        if ui.button("Save").clicked() {
                            self.save(settings, modified);
                            open = false;
                        }
                        if ui.button("Discard").clicked() {
                            open = false;
                        }
                    })
                });
                match self.active_tab {
                    SettingsTab::General => self.show_general(ui),
                    SettingsTab::Stroke => self.show_stroke(ui),
                }
            });
        self.open = open & open_window;
    }

    /// Copies the local copy of the settings back to the main save data
    fn save(&mut self, settings: &mut FileSettings, modified: &mut bool) {
        *settings = self.local_state.as_ref().unwrap().clone();
        settings.stroke_settings = self.strokes_local.clone().into_iter().collect();
        *modified = true;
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
                ui.label("Grid Size");
                ui.add_sized(
                    (40.0, 18.0),
                    egui::DragValue::new(&mut local_state_int.grid_size),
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
            });
    }

    /// Renders the stroke settings tab
    fn show_stroke(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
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
            ui.allocate_space(ui.available_size());
        });
    }
}
