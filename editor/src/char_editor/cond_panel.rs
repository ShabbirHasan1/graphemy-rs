use graphemy::character::*;

/// Shows the condition editing panel
pub(super) fn show(
    ui: &mut egui::Ui,
    conditions: &mut Vec<CharCondition>,
    id: &str,
    modified: &mut bool,
) {
    ui.horizontal(|ui| {
        if ui.button("+").clicked() {
            conditions.push(CharCondition::TopLevel);
            *modified = true;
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
                    delete_queued = Some(idx);
                    *modified = true;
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
                            *cond = CharCondition::TopLevel;
                            *modified = true;
                        }
                        if ui.selectable_label(false, "Container Name").clicked() {
                            *cond = CharCondition::ContainerName("".to_string());
                            *modified = true;
                        }
                        if ui
                            .selectable_label(false, "Position in Container")
                            .clicked()
                        {
                            *cond = CharCondition::ContainerPos(0);
                            *modified = true;
                        }
                        if ui.selectable_label(false, "Hierarchy Depth").clicked() {
                            *cond = CharCondition::ContainerDepth(0);
                            *modified = true;
                        }
                    },
                );
                match cond {
                    CharCondition::TopLevel => {}
                    CharCondition::ContainerName(name) => {
                        if ui.text_edit_singleline(name).changed() {
                            *modified = true;
                        };
                    }
                    CharCondition::ContainerPos(pos) => {
                        if ui.add(egui::DragValue::new(pos)).changed() {
                            *modified = true;
                        };
                    }
                    CharCondition::ContainerDepth(depth) => {
                        if ui.add(egui::DragValue::new(depth)).changed() {
                            *modified = true;
                        };
                    }
                }
                ui.end_row();
            }
            if let Some(idx) = delete_queued {
                conditions.remove(idx);
            }
        });
}
