use egui::{Color32, DragAndDrop};
use graphemy::character::CharLibrary;

use crate::file_handle::FileHandle;

/// Command for opening a new character editor video created by the side bar
#[derive(Debug)]
pub enum OpenCharCmd {
    New,
    Existing(String),
    Copy(String),
    Delete(String),
    AddCategory(String),
    RemoveCategory(String),
    MoveToCategory {
        ch: String,
        old: Option<String>,
        new: Option<String>,
        idx: Option<usize>,
    },
    MoveCategory(String, usize),
}

/// Wrapper type for the data associated with a character selection element being dragged
struct DragChar(String, Option<String>, usize);

/// Data needed to render the sidebar
#[derive(Debug, Default)]
pub struct SideBar {
    category_names: Vec<String>,
    new_cat_name: String,
}

impl SideBar {
    /// Renders the character selection side bar, returning a command if applicable
    pub fn update(&mut self, savefile: &FileHandle, ctx: &egui::Context) -> Option<OpenCharCmd> {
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
                        let char_lib = &savefile.borrow().characters;
                        let (categories, uncategorized) = char_lib.list();
                        self.category_names = savefile
                            .borrow()
                            .characters
                            .categories()
                            .into_iter()
                            .map(|s| s.to_string())
                            .collect();
                        for (idx, (cat_name, items)) in categories.into_iter().enumerate() {
                            if let Some(cmd) = self.char_category(cat_name, idx, items, ui) {
                                ret = Some(cmd);
                            }
                        }
                        let num_uncat = uncategorized.len();
                        let uncat_label = ui.label(format!("Uncategorized ({num_uncat})"));
                        if let Some(_) = uncat_label.dnd_hover_payload::<DragChar>() {
                            ui.separator();
                        }
                        if let Some(dropped) = uncat_label.dnd_release_payload::<DragChar>() {
                            let DragChar(ch_name, src_cat, _) = dropped.as_ref();
                            ret = Some(OpenCharCmd::MoveToCategory {
                                ch: ch_name.clone(),
                                old: src_cat.clone(),
                                new: None,
                                idx: Some(0),
                            })
                        }
                        if let Some(cmd) = self.char_list(None, uncategorized, ui) {
                            ret = Some(cmd);
                        }
                    });
                ui.horizontal(|ui| {
                    if ui
                        .add_sized([ui.available_width() / 2.0, 18.0], egui::Button::new("➕"))
                        .clicked()
                    {
                        ret = Some(OpenCharCmd::New);
                    };
                    egui::menu::menu_custom_button(
                        ui,
                        egui::Button::new("🗀").min_size([ui.available_width(), 18.0].into()),
                        |ui| {
                            let textfield = ui.text_edit_singleline(&mut self.new_cat_name);
                            textfield.request_focus();
                            if (textfield.has_focus()
                                && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                                || ui.button("add").clicked()
                            {
                                ret = Some(OpenCharCmd::AddCategory(self.new_cat_name.to_string()));
                                self.new_cat_name = "".to_string();
                                ui.close_menu();
                            }
                        },
                    );
                });
                ui.allocate_space(ui.available_size());
            });
        ret
    }

    /// Renders a collapsible character category
    fn char_category(
        &self,
        name: &str,
        idx: usize,
        items: Vec<&str>,
        ui: &mut egui::Ui,
    ) -> Option<OpenCharCmd> {
        let mut ret = None;
        let bgcolor_light = ui.visuals().widgets.inactive.bg_fill;
        ui.visuals_mut().widgets.inactive.bg_fill = Color32::TRANSPARENT;
        let num_chars = items.len();
        let resp = egui::CollapsingHeader::new(format!("{name} ({num_chars})"))
            .default_open(true)
            .show_background(false)
            .show(ui, |ui| {
                ui.visuals_mut().widgets.inactive.bg_fill = bgcolor_light;
                // workaround: since the header seemingly doesn't like being dropped onto,
                // allocate a dummy thing to drop stuff on
                if items.is_empty() {
                    let blank = ui.add_sized(
                        [ui.available_width(), 15.0],
                        egui::Label::new(
                            egui::RichText::new("empty category")
                                .color(ui.visuals().faint_bg_color),
                        ),
                    );
                    if let Some(_) = blank.dnd_hover_payload::<DragChar>() {
                        ui.separator();
                    }
                    if let Some(dropped) = blank.dnd_release_payload::<DragChar>() {
                        let DragChar(ch_name, old_cat, _) = dropped.as_ref();
                        ret = Some(OpenCharCmd::MoveToCategory {
                            ch: ch_name.clone(),
                            old: old_cat.clone(),
                            new: Some(name.to_string()),
                            idx: Some(0),
                        })
                    }
                }
                if let Some(cmd) = self.char_list(Some(name), items, ui) {
                    ret = Some(cmd);
                }
            });
        ui.visuals_mut().widgets.inactive.bg_fill = bgcolor_light;
        resp.header_response.context_menu(|ui| {
            if ui.small_button("Move Up").clicked() {
                ret = Some(OpenCharCmd::MoveCategory(
                    name.to_string(),
                    if idx > 0 { idx - 1 } else { 0 },
                ));
                ui.close_menu();
            }
            if ui.small_button("Move Down").clicked() {
                ret = Some(OpenCharCmd::MoveCategory(name.to_string(), idx + 1));
                ui.close_menu();
            }
            if ui.small_button("Delete Category").clicked() {
                ret = Some(OpenCharCmd::RemoveCategory(name.to_string()));
                ui.close_menu();
            }
        });
        ret
    }

    /// Renders a list of characters
    fn char_list(
        &self,
        cat_name: Option<&str>,
        items: Vec<&str>,
        ui: &mut egui::Ui,
    ) -> Option<OpenCharCmd> {
        let mut ret = None;
        egui::Grid::new("char_selector")
            .num_columns(1)
            .striped(true)
            .show(ui, |ui| {
                for (idx, name) in items.iter().enumerate() {
                    if let Some(cmd) = self.char_item(cat_name, name, idx, ui) {
                        ret = Some(cmd);
                    }
                }
            });
        ret
    }

    /// Creates a single character selection item, including handling for drag and drop reordering
    fn char_item(
        &self,
        cat_name: Option<&str>,
        name: &str,
        idx: usize,
        ui: &mut egui::Ui,
    ) -> Option<OpenCharCmd> {
        let mut ret = None;
        let is_being_dragged = if let Some(payload) = DragAndDrop::payload::<DragChar>(ui.ctx()) {
            let DragChar(payload_name, _, _) = payload.as_ref();
            *name == *payload_name
        } else {
            false
        };
        let label = ui
            .vertical(|ui| {
                let label = ui
                    .add_sized(
                        (ui.available_width(), 18.0),
                        egui::SelectableLabel::new(is_being_dragged, name),
                    )
                    .interact(egui::Sense::click_and_drag());
                if let Some(_) = label.dnd_hover_payload::<DragChar>() {
                    ui.separator();
                }
                label
            })
            .inner;
        if label.clicked() {
            ret = Some(OpenCharCmd::Existing(name.to_string()));
        }
        if label.drag_started_by(egui::PointerButton::Primary) {
            label.dnd_set_drag_payload(DragChar(
                name.to_string(),
                cat_name.map(|c| c.to_string()),
                idx,
            ));
        }
        if let Some(name_arc) = label.dnd_release_payload::<DragChar>() {
            let DragChar(ch, cat, prev_idx) = name_arc.as_ref();
            let new_idx = if *cat == cat_name.map(|s| s.to_string()) && (*prev_idx < idx) {
                idx
            } else {
                idx + 1
            };
            ret = Some(OpenCharCmd::MoveToCategory {
                ch: ch.to_string(),
                old: cat.clone(),
                new: cat_name.map(|c| c.to_string()),
                idx: Some(new_idx),
            });
        }
        label.context_menu(|ui| {
            if ui.small_button("Duplicate").clicked() {
                ret = Some(OpenCharCmd::Copy(name.to_string()));
                ui.close_menu();
            }
            if ui.small_button("Delete").clicked() {
                ret = Some(OpenCharCmd::Delete(name.to_string()));
                ui.close_menu();
            }
            ui.menu_button("Move To...", |ui| {
                for cat in &self.category_names {
                    let this_cat = cat_name.map(|cname| *cname == *cat).unwrap_or(false);
                    if !this_cat && ui.small_button(cat).clicked() {
                        ret = Some(OpenCharCmd::MoveToCategory {
                            ch: name.to_string(),
                            old: cat_name.map(|s| s.to_string()),
                            new: Some(cat.to_string()),
                            idx: None,
                        });
                        ui.close_menu();
                    }
                }
                if cat_name.is_some() {
                    if ui.small_button("Uncategorized").clicked() {
                        ret = Some(OpenCharCmd::MoveToCategory {
                            ch: name.to_string(),
                            old: cat_name.map(|s| s.to_string()),
                            new: None,
                            idx: None,
                        });
                        ui.close_menu();
                    }
                }
            });
        });
        ui.end_row();
        ret
    }
}
