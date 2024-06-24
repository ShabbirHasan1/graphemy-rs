use super::cond_panel;
use crate::character::*;

/// Renders the variant options panel
pub(super) fn show(ui: &mut egui::Ui, variant: &mut CharVariant, id: i32) {
    ui.horizontal(|ui| {
        ui.label("Variant:");
        ui.text_edit_singleline(&mut variant.tag);
    });
    cond_panel::show(ui, &mut variant.conditions, &format!("variant_{id}"))
}
