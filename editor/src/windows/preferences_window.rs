use crate::{
    preferences::{ColorTheme, Preferences, PREFERENCES},
    util::GmyWidgets,
};

pub struct PreferencesWindow {
    open: bool,
    local_state: Preferences,
    tab: PreferencesTab,
    modified: bool,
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
        }
    }

    pub fn open(&mut self) {
        if !self.open {
            if let Ok(prefs) = PREFERENCES.lock() {
                self.open = true;
                self.local_state = prefs.clone();
                self.modified = false;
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
                    if let Ok(mut prefs) = PREFERENCES.lock() {
                        *prefs = self.local_state.clone();
                        prefs.save();
                    }
                    // update egui colors
                    ctx.set_visuals(self.local_state.style.color_theme.make_egui());
                }
                egui::CentralPanel::default().show_inside(ui, |ui| {
                    egui::Grid::new("id_salt")
                        .num_columns(2)
                        .show(ui, |ui| match self.tab {
                            PreferencesTab::Behavior => self.show_behavior(ui),
                            PreferencesTab::Style => self.show_style(ui),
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
        ui.label("Syntax Theme");
        ui.label("coming eventually");
        ui.end_row();
    }
}
