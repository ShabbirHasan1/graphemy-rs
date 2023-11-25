use std::collections::HashMap;

use crate::character::CharLibrary;

#[derive(Debug)]
pub enum OpenCharCmd {
    New,
    Existing(String),
}

pub struct SideBar {
    selected: HashMap<String, bool>,
}

impl Default for SideBar {
    fn default() -> Self {
        SideBar {
            selected: HashMap::new(),
        }
    }
}

impl SideBar {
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
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let table = egui_extras::TableBuilder::new(ui)
                        .striped(true)
                        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                        .column(egui_extras::Column::auto())
                        .column(egui_extras::Column::remainder().clip(true));

                    let mut hovered = None;

                    table.body(|mut body| {
                        let mut keys = char_lib.keys().collect::<Vec<_>>();
                        keys.sort();
                        for name in keys {
                            let mut checked: bool = *self.selected.get(name).unwrap_or(&false);
                            body.row(15.0, |mut row| {
                                row.col(|ui| {
                                    ui.checkbox(&mut checked, "");
                                });
                                let mut label_resp = None;
                                let col_resp = row
                                    .col(|ui| {
                                        label_resp = Some(ui.label(name));
                                    })
                                    .1;
                                if col_resp.hovered() {
                                    hovered = Some((col_resp, name));
                                    label_resp.unwrap().highlight();
                                };
                            });
                            self.selected.insert(name.to_string(), checked);
                        }
                    });

                    if let Some((col_resp, name)) = hovered {
                        if ui
                            .interact_with_hovered(
                                col_resp.rect,
                                true,
                                egui::Id::new("char_sel_interact"),
                                egui::Sense::click(),
                            )
                            .clicked()
                        {
                            ret = Some(OpenCharCmd::Existing(name.to_string()))
                        }
                    }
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
