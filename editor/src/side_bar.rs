use egui_ltreeview::{Action, DragAndDrop, NodeBuilder, TreeView, TreeViewBuilder};
use graphemy::character::{CharLibNode, CharLibrary};

use crate::file_handle::FileHandle;

/// Command for opening a new character editor video created by the side bar
pub enum OpenCharCmd {
    NewChar(Vec<String>),
    NewCompound(Vec<String>),
    Open(Vec<String>),
    Copy(Vec<String>),
    Delete(Vec<String>),
    NewCategory(Vec<String>),
    RenameCategory(Vec<String>, String),
    Drag(DragAndDrop<Vec<String>>),
}

/// Data needed to render the sidebar
#[derive(Debug, Default)]
pub struct SideBar {
    rename_cat: Option<(Vec<String>, String, bool)>,
}

impl SideBar {
    /// Renders the character selection side bar, returning a command if applicable
    pub fn update(&mut self, savefile: &FileHandle, ctx: &egui::Context) -> Vec<OpenCharCmd> {
        let mut ret = Vec::new();
        egui::SidePanel::right("char_selector")
            .resizable(true)
            .width_range(200.0..=400.0)
            .default_width(200.0)
            .show(ctx, |ui| {
                egui::ScrollArea::both()
                    .auto_shrink([false, false])
                    .max_width(ui.available_width())
                    .max_height(ui.available_height() - 50.0)
                    .show(ui, |ui| {
                        let library = &savefile.borrow().characters;
                        let (_, actions) =
                            TreeView::new(egui::Id::new("side_bar_tree")).show(ui, |builder| {
                                builder.node(
                                    NodeBuilder::dir(Vec::new())
                                        .activatable(false)
                                        .label("Character Definitions"),
                                );
                                for node in &library.tree {
                                    show_node(
                                        &Vec::new(),
                                        &node,
                                        builder,
                                        &mut ret,
                                        &mut self.rename_cat,
                                    );
                                }
                                builder.close_dir();
                            });
                        for action in actions {
                            ret.append(&mut handle_action(action, library));
                        }
                    });
                ui.horizontal(|ui| {
                    if ui.button("+🅰️").clicked() {
                        ret.push(OpenCharCmd::NewChar(Vec::new()));
                    };
                    if ui.button("+🔠").clicked() {
                        ret.push(OpenCharCmd::NewCompound(Vec::new()));
                    };
                    if ui.button("+🗀").clicked() {
                        ret.push(OpenCharCmd::NewCategory(Vec::new()));
                    };
                });
                ui.allocate_space(ui.available_size());
            });
        ret
    }
}

fn handle_action(action: Action<Vec<String>>, library: &CharLibrary) -> Vec<OpenCharCmd> {
    match action {
        Action::Activate(activate) => activate
            .selected
            .iter()
            .filter_map(|path| match library.get_path(path.into()) {
                Some(CharLibNode::Character(_)) => Some(OpenCharCmd::Open(path.clone())),
                Some(CharLibNode::Compound(_)) => Some(OpenCharCmd::Open(path.clone())),
                _ => None,
            })
            .collect(),
        Action::Move(drag) => vec![OpenCharCmd::Drag(drag)],
        _ => Vec::new(),
    }
}

fn show_node(
    path: &Vec<String>,
    node: &CharLibNode,
    builder: &mut TreeViewBuilder<Vec<String>>,
    cmd: &mut Vec<OpenCharCmd>,
    rename_cat: &mut Option<(Vec<String>, String, bool)>,
) {
    let node_path = path
        .iter()
        .map(|s| s.as_str())
        .chain(std::iter::once(node.name()))
        .map(|s| s.to_string())
        .collect::<Vec<_>>();
    match node {
        CharLibNode::Category(name, content) => {
            let mut set_rename_cat = None;
            let mut clear_rename_cat = false;
            let mut rename_result = None;
            let node_base = NodeBuilder::dir(node_path.clone())
                .activatable(false)
                .icon(|ui| {
                    ui.label("🗀");
                })
                .context_menu(|ui| {
                    if ui.small_button("New Character").clicked() {
                        cmd.push(OpenCharCmd::NewChar(node_path.clone()));
                    }
                    if ui.small_button("New Compound").clicked() {
                        cmd.push(OpenCharCmd::NewCompound(node_path.clone()));
                    }
                    if ui.small_button("New Category").clicked() {
                        cmd.push(OpenCharCmd::NewCategory(node_path.clone()));
                    }
                    if ui.small_button("Rename Category").clicked() {
                        set_rename_cat = Some((node_path.clone(), name.clone(), true))
                    }
                    if ui.small_button("Delete Category").clicked() {
                        cmd.push(OpenCharCmd::Delete(node_path.clone()));
                    }
                });
            let node = match rename_cat {
                Some((path, name, first_frame)) if *path == node_path => node_base.label_ui(|ui| {
                    let resp = ui.text_edit_singleline(name);
                    if *first_frame {
                        resp.request_focus();
                        *first_frame = false;
                    }
                    if resp.lost_focus() {
                        if !ui.input(|i| i.key_down(egui::Key::Escape)) {
                            rename_result =
                                Some(OpenCharCmd::RenameCategory(node_path.clone(), name.clone()));
                        }
                        clear_rename_cat = true;
                    }
                }),
                _ => node_base.label(name),
            };
            builder.node(node);
            if set_rename_cat.is_some() {
                *rename_cat = set_rename_cat;
            }
            if clear_rename_cat {
                *rename_cat = None;
            }
            if let Some(rename) = rename_result {
                cmd.push(rename);
            }
            for child in &*content {
                show_node(&node_path, child, builder, cmd, rename_cat);
            }
            builder.close_dir();
        }
        CharLibNode::Character(name) => {
            let node = NodeBuilder::leaf(node_path.clone())
                .activatable(true)
                .label(name)
                .icon(|ui| {
                    ui.label("🅰️");
                })
                .context_menu(|ui| {
                    if ui.small_button("Duplicate").clicked() {
                        cmd.push(OpenCharCmd::Copy(node_path.clone()));
                    }
                    if ui.small_button("Delete Character").clicked() {
                        cmd.push(OpenCharCmd::Delete(node_path.clone()));
                    }
                });
            builder.node(node);
        }
        CharLibNode::Compound(name) => {
            let node = NodeBuilder::leaf(node_path.clone())
                .activatable(true)
                .label(name)
                .icon(|ui| {
                    ui.label("🔠");
                })
                .context_menu(|ui| {
                    if ui.small_button("Duplicate").clicked() {
                        cmd.push(OpenCharCmd::Copy(node_path.clone()));
                    }
                    if ui.small_button("Delete Compound").clicked() {
                        cmd.push(OpenCharCmd::Delete(node_path.clone()));
                    }
                });
            builder.node(node);
        }
    }
}
