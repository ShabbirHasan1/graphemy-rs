use crate::settings::{FileSettings, WritingDirection};

pub struct SettingsWindow {
    open: bool,
    local_state: Option<FileSettings>,
}

impl SettingsWindow {
    pub fn new() -> Self {
        Self {
            open: false,
            local_state: None,
        }
    }

    pub fn open(&mut self, settings: &FileSettings) {
        self.open = true;
        self.local_state = Some(settings.clone());
    }

    pub fn show(&mut self, ctx: &egui::Context, settings: &mut FileSettings) {
        egui::Window::new("Settings")
            .min_width(430.0)
            .open(&mut self.open)
            .show(ctx, |ui| {
                if ui.button("Save").clicked() {
                    *settings = self.local_state.as_ref().unwrap().clone();
                }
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
                        egui::ComboBox::new(
                            "settings_writing_dir",
                            local_state_int.main_direction.to_string(),
                        )
                        .show_index(ui, &mut dir_sel, 5, |idx| match idx {
                            0 => "Left to Right",
                            1 => "Right to Left",
                            2 => "Top Down",
                            3 => "Bottom Up",
                            4 => "Custom",
                            _ => "???",
                        });
                        if dir_sel != local_state_int.main_direction.list_index() {
                            local_state_int.main_direction = WritingDirection::from_index(dir_sel);
                        }
                    })
            });
    }
}
