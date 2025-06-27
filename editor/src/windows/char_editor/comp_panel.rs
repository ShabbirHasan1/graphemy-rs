use crate::util::GmyWidgets;

use super::SelComponent;
use graphemy::character::*;

#[derive(Debug, Clone)]
/// A command spawned by the components panel
pub(super) enum CompPanelCommand {
    /// Command to select a component, with the second parameter specifying whether to merge with the pre-existing selection
    Select(SelComponent, bool),
    /// Command to create a new component
    Create(CreateCommand),
    /// Copy a component
    Copy(SelComponent),
}

#[derive(Debug, Clone)]
/// Which type of component to create
pub(super) enum CreateCommand {
    Reference,
    Container,
    Path,
    Next,
}

/// Shows the component selection panel, returning a command if an action that requires external handling was performed
pub(super) fn show(
    ui: &mut egui::Ui,
    active_structure: &mut CharStructure,
    id: usize,
    sel_component: &mut Option<SelComponent>,
    modified: &mut bool,
    compact: bool,
) -> Option<CompPanelCommand> {
    let mut ret = None;
    let min_width = if compact { 35.0 } else { 115.0 };
    let max_width = if compact { 35.0 } else { 200.0 };
    egui::SidePanel::right(format!("editor_side_panel_{}", id))
        .resizable(true)
        .min_width(min_width)
        .max_width(max_width)
        .default_width(min_width)
        .show_inside(ui, |ui| {
            if !compact {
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
                                    let label = ui
                                        .with_layout(
                                            egui::Layout::top_down_justified(egui::Align::Min),
                                            |ui| {
                                                ui.selectable_label(
                                                    *sel_component
                                                        == Some(SelComponent::Component(idx)),
                                                    &comp.tag,
                                                )
                                            },
                                        )
                                        .inner;
                                    if label.clicked() {
                                        *sel_component = Some(SelComponent::Component(idx));
                                        ret = Some(CompPanelCommand::Select(
                                            SelComponent::Component(idx),
                                            ui.input(|i| {
                                                i.modifiers
                                                    .matches_logically(egui::Modifiers::SHIFT)
                                            }),
                                        ));
                                    }
                                    label.context_menu(|ui| {
                                        if ui.button("Delete").clicked() {
                                            schedule_delete = Some(SelComponent::Component(idx));
                                            ui.close_menu();
                                            *modified = true;
                                        }
                                        if ui.button("Copy").clicked() {
                                            ret = Some(CompPanelCommand::Copy(
                                                SelComponent::Component(idx),
                                            ));
                                            ui.close_menu();
                                        }
                                    });
                                    ui.end_row();
                                }
                            });
                        ui.separator();
                        ui.end_row();
                        egui::Grid::new(format!("editor_next_{}", id))
                            .striped(true)
                            .num_columns(1)
                            .max_col_width(ui.available_width())
                            .show(ui, |ui| {
                                let num_next = active_structure.next.len();
                                for (idx, _) in active_structure.next.iter().enumerate() {
                                    let label = ui
                                        .with_layout(
                                            egui::Layout::top_down_justified(egui::Align::Min),
                                            |ui| {
                                                ui.selectable_label(
                                                    *sel_component == Some(SelComponent::Next(idx)),
                                                    format!("next{}", idx),
                                                )
                                            },
                                        )
                                        .inner;
                                    if label.clicked() {
                                        *sel_component = Some(SelComponent::Next(idx));
                                        ret = Some(CompPanelCommand::Select(
                                            SelComponent::Next(idx),
                                            ui.input(|i| {
                                                i.modifiers
                                                    .matches_logically(egui::Modifiers::SHIFT)
                                            }),
                                        ));
                                    }
                                    label.context_menu(|ui| {
                                        if ui
                                            .add_enabled(num_next > 1, egui::Button::new("Delete"))
                                            .clicked()
                                        {
                                            schedule_delete = Some(SelComponent::Next(idx));
                                            ui.close_menu();
                                            *modified = true;
                                        }
                                        if ui.button("Copy").clicked() {
                                            ret = Some(CompPanelCommand::Copy(SelComponent::Next(
                                                idx,
                                            )));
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
            }
            let layout = if compact {
                egui::Layout::bottom_up(egui::Align::Center)
            } else {
                egui::Layout::left_to_right(egui::Align::Center)
            };
            ui.with_layout(layout, |ui| {
                if ui
                    .square_button(egui::RichText::new("☡").size(11.0))
                    .on_hover_text("add new path")
                    .clicked()
                {
                    ret = Some(CompPanelCommand::Create(CreateCommand::Path));
                };
                if ui
                    .square_button(egui::RichText::new("◫").size(10.0))
                    .on_hover_text("add new container")
                    .clicked()
                {
                    ret = Some(CompPanelCommand::Create(CreateCommand::Container));
                };
                if ui
                    .square_button(egui::RichText::new("◻").size(11.0))
                    .on_hover_text("add new reference")
                    .clicked()
                {
                    ret = Some(CompPanelCommand::Create(CreateCommand::Reference));
                };
                if ui
                    .square_button(egui::RichText::new("→").size(11.0))
                    .on_hover_text("add new next position")
                    .clicked()
                {
                    ret = Some(CompPanelCommand::Create(CreateCommand::Next));
                };
            });
        });
    ret
}
