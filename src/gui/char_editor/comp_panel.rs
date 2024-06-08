use super::SelComponent;
use crate::character::*;

pub(super) fn show(
    ui: &mut egui::Ui,
    active_structure: &mut CharStructure,
    id: i32,
    sel_component: &mut Option<SelComponent>,
    edit_state: &mut super::EditState,
) {
    egui::SidePanel::right(format!("editor_side_panel_{}", id))
        .resizable(true)
        .min_width(100.0)
        .max_width(200.0)
        .default_width(100.0)
        .show_inside(ui, |ui| {
            let mut schedule_delete = None;
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .max_width(ui.available_width())
                .max_height(ui.available_height() - 40.0)
                .show(ui, |ui| {
                    egui::Grid::new(format!("editor_components_{}", id))
                        .striped(true)
                        .num_columns(1)
                        .max_col_width(ui.available_width())
                        .show(ui, |ui| {
                            for (idx, comp) in active_structure.components.iter().enumerate() {
                                let label = ui.add_sized(
                                    (ui.available_width(), 18.0),
                                    egui::SelectableLabel::new(
                                        *sel_component == Some(SelComponent::Component(idx)),
                                        &comp.tag,
                                    ),
                                );
                                if label.clicked() {
                                    *sel_component = Some(SelComponent::Component(idx));
                                }
                                label.context_menu(|ui| {
                                    if ui.button("Delete").clicked() {
                                        schedule_delete = Some(SelComponent::Component(idx));
                                        ui.close_menu();
                                    }
                                });
                                ui.end_row();
                            }
                            let num_next = active_structure.next.len();
                            for (idx, _) in active_structure.next.iter().enumerate() {
                                let label = ui.add_sized(
                                    (ui.available_width(), 18.0),
                                    egui::SelectableLabel::new(
                                        *sel_component == Some(SelComponent::Next(idx)),
                                        format!("next{}", idx),
                                    ),
                                );
                                if label.clicked() {
                                    *sel_component = Some(SelComponent::Next(idx));
                                }
                                label.context_menu(|ui| {
                                    if ui
                                        .add_enabled(num_next > 1, egui::Button::new("Delete"))
                                        .clicked()
                                    {
                                        schedule_delete = Some(SelComponent::Next(idx));
                                        ui.close_menu();
                                    }
                                });
                                ui.end_row();
                            }
                        });
                });
            match schedule_delete {
                Some(SelComponent::Component(idx)) => {
                    active_structure.components.remove(idx);
                    if let Some(SelComponent::Component(sel_idx)) = sel_component {
                        if *sel_idx == idx {
                            *sel_component = None;
                        } else if *sel_idx > idx {
                            *sel_component = Some(SelComponent::Component(*sel_idx - 1));
                        }
                    }
                }
                Some(SelComponent::Next(idx)) => {
                    active_structure.next.remove(idx);
                    if let Some(SelComponent::Next(sel_idx)) = sel_component {
                        if *sel_idx == idx {
                            *sel_component = None;
                        } else if *sel_idx > idx {
                            *sel_component = Some(SelComponent::Next(*sel_idx - 1));
                        }
                    }
                }
                None => {}
            };
            ui.horizontal(|ui| {
                let num_comp = active_structure.components.len();
                if ui.button("p").on_hover_text("add new path").clicked() {
                    active_structure
                        .components
                        .push(CharComponentSpec::new_path(format!("path{}", num_comp + 1)));
                    *edit_state = super::EditState::PlaceComponent;
                    *sel_component = Some(SelComponent::Component(
                        active_structure.components.len() - 1,
                    ));
                };
                if ui.button("c").on_hover_text("add new container").clicked() {
                    active_structure
                        .components
                        .push(CharComponentSpec::new_container(
                            format!("con{}", num_comp + 1),
                            CharContainerLayout::Auto,
                        ));
                    *edit_state = super::EditState::PlaceComponent;
                    *sel_component = Some(SelComponent::Component(
                        active_structure.components.len() - 1,
                    ));
                };
                if ui.button("r").on_hover_text("add new reference").clicked() {
                    active_structure
                        .components
                        .push(CharComponentSpec::new_ref(format!("ref{}", num_comp + 1)));
                    *edit_state = super::EditState::PlaceComponent;
                    *sel_component = Some(SelComponent::Component(
                        active_structure.components.len() - 1,
                    ));
                };
                if ui
                    .button("n")
                    .on_hover_text("add new next position")
                    .clicked()
                {
                    active_structure
                        .next
                        .push((CharPosition::new((0.0, 0.0)), Vec::new()));
                    *sel_component = Some(SelComponent::Next(active_structure.next.len() - 1));
                };
            });
        });
}
