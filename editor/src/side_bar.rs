use graphemy::character::CharLibrary;

/// Command for opening a new character editor video created by the side bar
#[derive(Debug)]
pub enum OpenCharCmd {
    New,
    Existing(String),
    Copy(String),
    Delete(String),
}
pub struct SideBar {}

impl Default for SideBar {
    fn default() -> Self {
        SideBar {}
    }
}

impl SideBar {
    /// Renders the character selection side bar, returning a command if applicable
    pub fn update(
        &mut self,
        char_lib: &CharLibrary,
        ctx: &egui::Context,
        _frame: &mut eframe::Frame,
    ) -> Option<OpenCharCmd> {
        let mut ret = None;
        egui::SidePanel::right("char_selector")
            .resizable(true)
            .width_range(150.0..=400.0)
            .default_width(200.0)
            .show(ctx, |ui| {
                ui.label("Character Definitions");
                ui.separator();
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .max_width(ui.available_width())
                    .max_height(ui.available_height() - 50.0)
                    .show(ui, |ui| {
                        egui::Grid::new("char_selector")
                            .num_columns(1)
                            .striped(true)
                            .show(ui, |ui| {
                                let mut chars_sorted = char_lib
                                    .iter()
                                    .map(|(name, _)| name.clone())
                                    .collect::<Vec<_>>();
                                chars_sorted.sort();
                                for ref name in chars_sorted {
                                    let label = ui.add_sized(
                                        (ui.available_width(), 18.0),
                                        egui::SelectableLabel::new(false, name),
                                    );
                                    if label.clicked() {
                                        ret = Some(OpenCharCmd::Existing(name.clone()));
                                    }
                                    label.context_menu(|ui| {
                                        if ui.small_button("Duplicate").clicked() {
                                            ret = Some(OpenCharCmd::Copy(name.clone()));
                                            ui.close_menu();
                                        }
                                        if ui.small_button("Delete").clicked() {
                                            ret = Some(OpenCharCmd::Delete(name.clone()));
                                            ui.close_menu();
                                        }
                                    });
                                    ui.end_row();
                                }
                            });
                    });
                if ui
                    .add_sized([ui.available_width(), 15.0], egui::Button::new("➕"))
                    .clicked()
                {
                    ret = Some(OpenCharCmd::New);
                };
                ui.allocate_space(ui.available_size());
            });
        ret
    }
}
