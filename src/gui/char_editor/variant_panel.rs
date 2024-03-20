use crate::character::*;

pub(super) fn show (ui: &mut egui::Ui, variant: &mut CharVariant, id: i32) {
    ui.horizontal(|ui| {
        ui.label("Variant:");
        ui.text_edit_singleline(&mut variant.tag);
    });
    ui.horizontal(|ui| {
        if ui.button("+").clicked() {
            variant.conditions.push(CharCondition::TopLevel);
        }
        if variant.conditions.is_empty() {
            ui.label("No conditions");
        } else {
            ui.label("Conditions");
        }
    });
    egui::Grid::new(format!("char_variant_settings_{id}"))
        .striped(true)
        .show(ui, |ui| {
            let mut delete_queued = None;
            for (idx, cond) in variant.conditions.iter_mut().enumerate() {
                if ui.button("-").clicked() {delete_queued = Some(idx)}
                ui.menu_button(match cond {
                    CharCondition::TopLevel => "Top Level",
                    CharCondition::ContainerName(_) => "Container Name",
                    CharCondition::ContainerPos(_) => "Position in Container",
                    CharCondition::ContainerDepth(_) => "Hierarchy Depth"
                }, |ui| {
                    if ui.selectable_label(false, "Top Level").clicked() {*cond = CharCondition::TopLevel}
                    if ui.selectable_label(false, "Container Name").clicked() {*cond = CharCondition::ContainerName("".to_string())}
                    if ui.selectable_label(false, "Position in Container").clicked() {*cond = CharCondition::ContainerPos(0)}
                    if ui.selectable_label(false, "Hierarchy Depth").clicked() {*cond = CharCondition::ContainerDepth(0)}
                });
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
                variant.conditions.remove(idx);
            }
        });
}