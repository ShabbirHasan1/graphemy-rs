use crate::character::*;

/// Shows the condition editing panel
pub(super) fn show(ui: &mut egui::Ui, conditions: &mut Vec<CharCondition>, id: &str) {
    ui.horizontal(|ui| {
        if ui.button("+").clicked() {
            conditions.push(CharCondition::TopLevel);
        }
        if conditions.is_empty() {
            ui.label("No conditions");
        } else {
            ui.label("Conditions");
        }
    });
    egui::Grid::new(format!("char_cond_panel_{id}"))
        .striped(true)
        .min_col_width(15.0)
        .max_col_width(200.0)
        .show(ui, |ui| {
            let mut delete_queued = None;
            for (idx, cond) in conditions.iter_mut().enumerate() {
                if ui.button("-").clicked() {
                    delete_queued = Some(idx)
                }
                ui.menu_button(
                    match cond {
                        CharCondition::TopLevel => "Top Level",
                        CharCondition::ContainerName(_) => "Container Name",
                        CharCondition::ContainerPos(_) => "Position in Container",
                        CharCondition::ContainerDepth(_) => "Hierarchy Depth",
                    },
                    |ui| {
                        if ui.selectable_label(false, "Top Level").clicked() {
                            *cond = CharCondition::TopLevel
                        }
                        if ui.selectable_label(false, "Container Name").clicked() {
                            *cond = CharCondition::ContainerName("".to_string())
                        }
                        if ui
                            .selectable_label(false, "Position in Container")
                            .clicked()
                        {
                            *cond = CharCondition::ContainerPos(0)
                        }
                        if ui.selectable_label(false, "Hierarchy Depth").clicked() {
                            *cond = CharCondition::ContainerDepth(0)
                        }
                    },
                );
                match cond {
                    CharCondition::TopLevel => {}
                    CharCondition::ContainerName(name) => {
                        ui.text_edit_singleline(name);
                    }
                    CharCondition::ContainerPos(pos) => {
                        ui.add(egui::DragValue::new(pos));
                    }
                    CharCondition::ContainerDepth(depth) => {
                        ui.add(egui::DragValue::new(depth));
                    }
                }
                ui.end_row();
            }
            if let Some(idx) = delete_queued {
                conditions.remove(idx);
            }
        });
}
