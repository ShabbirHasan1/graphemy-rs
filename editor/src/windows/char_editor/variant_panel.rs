use super::cond_panel;
use egui::Widget;
use graphemy::character::*;

/// Renders the variant options panel
pub(super) fn show_options(
    ui: &mut egui::Ui,
    variant: &mut CharVariant,
    id: usize,
    modified: &mut bool,
) {
    ui.horizontal(|ui| {
        ui.label("Variant:");
        if ui.text_edit_singleline(&mut variant.tag).changed() {
            *modified = true;
        };
    });
    ui.horizontal(|ui| {
        let bb = &mut variant.structure.preview_bb;
        if ui
            .selectable_label(bb.is_some(), "override preview bounding box")
            .clicked()
        {
            if bb.is_some() {
                *bb = None;
            } else {
                *bb = Some(BoundingBox::ZERO);
            }
        };
        ui.add_enabled_ui(bb.is_some(), |ui| {
            let mut dummy_bb = BoundingBox::ZERO;
            let bb = match bb {
                Some(bb) => bb,
                None => &mut dummy_bb,
            };
            *modified |= egui::DragValue::new(&mut bb.top)
                .range(-f32::INFINITY..=bb.bottom)
                .prefix("top ")
                .speed(0.1)
                .ui(ui)
                .changed();
            *modified |= egui::DragValue::new(&mut bb.bottom)
                .range(bb.top..=f32::INFINITY)
                .prefix("bottom ")
                .speed(0.1)
                .ui(ui)
                .changed();
            *modified |= egui::DragValue::new(&mut bb.left)
                .range(-f32::INFINITY..=bb.right)
                .prefix("left ")
                .speed(0.1)
                .ui(ui)
                .changed();
            *modified |= egui::DragValue::new(&mut bb.right)
                .range(bb.left..=f32::INFINITY)
                .prefix("right ")
                .speed(0.1)
                .ui(ui)
                .changed();
        })
    });
    cond_panel::show(
        ui,
        &mut variant.conditions,
        &format!("variant_{id}"),
        modified,
        &mut false,
    )
}

/// Shows the variant selector
pub(super) fn show_selector(
    ui: &mut egui::Ui,
    variants: &mut Vec<CharVariant>,
    sel_variant: &mut usize,
    focused: &mut bool,
    id: usize,
) {
    let mut swap = None;
    let mut delete = None;
    ui.menu_button(variants.get(*sel_variant).unwrap().tag.as_str(), |ui| {
        let num_variants = variants.len();
        egui::Grid::new(format!("variant_selector_{}", id))
            .num_columns(4)
            .min_col_width(20.0)
            .show(ui, |ui| {
                *focused = false;
                for (idx, var) in variants.iter().enumerate() {
                    let first = idx == 0;
                    let last = idx == num_variants - 1;
                    if ui.add_enabled(!first, egui::Button::new("▲")).clicked() {
                        swap = Some((idx, idx - 1));
                    }
                    if ui.add_enabled(!last, egui::Button::new("▼")).clicked() {
                        swap = Some((idx, idx + 1));
                    }
                    if ui
                        .add_enabled(num_variants > 1, egui::Button::new("🗑"))
                        .clicked()
                    {
                        delete = Some(idx);
                    }
                    if ui.selectable_label(idx == *sel_variant, &var.tag).clicked() {
                        *sel_variant = idx;
                    }
                    ui.end_row();
                }
            });
    });
    if let Some((a, b)) = swap {
        variants.swap(a, b);
        if *sel_variant == a {
            *sel_variant = b;
        } else if *sel_variant == b {
            *sel_variant = a;
        }
    }
    if let Some(idx) = delete {
        variants.remove(idx);
        if *sel_variant >= idx {
            *sel_variant -= 1;
        }
    }
}
