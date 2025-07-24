use egui_ltreeview::{Action, CloserState, DragAndDrop, NodeBuilder, TreeView, TreeViewBuilder, TreeViewState};
use graphemy::character::{CharLibNode, CharLibrary};

use crate::file_handle::FileHandle;

/// Command for opening a new character editor video created by the side bar
pub enum OpenCharCmd {
    NewChar(Vec<String>),
    NewCompound(Vec<String>),
    Open(Vec<String>),
    Copy(Vec<String>),
    Delete(Vec<String>),
    NewCategory(String),
    Drag(DragAndDrop<Vec<String>>),
}

/// Data needed to render the sidebar
#[derive(Debug, Default)]
pub struct SideBar {
    new_cat_name: String,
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
                                builder.node(NodeBuilder::dir(Vec::new()).activatable(false).label("Character Definitions"));
                                for node in &library.tree {
                                    show_node(&Vec::new(), node, builder, &mut ret);
                                }
                                builder.close_dir();
                            });
                        for action in actions {
                            ret.append(&mut handle_action(action, library));
                        }
                    });
                ui.horizontal(|ui| {
                    if ui
                        .add_sized([ui.available_width() / 2.0, 18.0], egui::Button::new("➕"))
                        .clicked()
                    {
                        ret.push(OpenCharCmd::NewChar(Vec::new()));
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
                                ret.push(OpenCharCmd::NewCategory(self.new_cat_name.to_string()));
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
}

fn handle_action(action: Action<Vec<String>>, library: &CharLibrary) -> Vec<OpenCharCmd> {
    match action {
        Action::Activate(activate) => activate
            .selected
            .iter()
            .filter_map(|path| match library.get_path(path.into()) {
                Some(CharLibNode::Character(_)) => Some(OpenCharCmd::Open(path.clone())),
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
) {
    let node_path = path
        .iter()
        .map(|s| s.as_str())
        .chain(std::iter::once(node.name()))
        .map(|s| s.to_string())
        .collect::<Vec<_>>();
    match node {
        CharLibNode::Category(name, content) => {
            let node = NodeBuilder::dir(node_path.clone())
                .label(name)
                .activatable(false)
                .icon(|ui| {
                    ui.label("🗀");
                })
                .context_menu(|ui| {
                    if ui.small_button("New Character").clicked() {
                        cmd.push(OpenCharCmd::NewChar(node_path.clone()));
                    }
                    if ui.small_button("Delete Category").clicked() {
                        cmd.push(OpenCharCmd::Delete(node_path.clone()))
                    }
                });
            builder.node(node);
            for child in content {
                show_node(&node_path, child, builder, cmd);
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
            let node = NodeBuilder::leaf(node_path)
                .activatable(true)
                .label(name)
                .icon(|ui| {
                    ui.label("🔠");
                });
            builder.node(node);
        }
    }
}
