use std::{
    collections::HashMap,
    sync::{mpsc, Arc, Mutex},
};

use egui_dock::{DockState, NodeIndex, SurfaceIndex, TabIndex};
use serde::{Deserialize, Serialize};

use crate::{
    file_handle::FileHandle,
    typeset_thread::{TypesetCache, TypesetTask},
    windows::{
        char_editor::CharEditor,
        chart_editor::ChartEditor,
        composer::CharComposer,
        parser_editor::ParserEditor,
        settings_window::SettingsWindow,
        tab::{GmyEditorTab, GmyEditorTabType, TabDummy},
        typeset_editor::{TypesetInput, TypesetPreview},
    },
};

#[derive(Debug, Clone, Serialize, Deserialize)]
/// The dock state converted to a storable form
pub struct StoredDockState {
    pub(super) surfaces: Vec<DockSurface>,
    pub(super) focused: (usize, usize),
}

/// State used when restoring tabs:
/// - shared data used by tabs
/// - paired tabs that have not yet been inserted
/// - editor id counter
pub(super) struct RestoreState {
    handle: FileHandle,
    typeset_tasks: mpsc::SyncSender<TypesetTask>,
    typeset_cache: Arc<Mutex<TypesetCache>>,
    previews: HashMap<usize, TypesetPreview>,
    typesetters: HashMap<usize, TypesetInput>,
    charts: HashMap<usize, ChartEditor>,
    composers: HashMap<String, CharComposer>,
    composer_previews: HashMap<String, TypesetPreview>,
    editor_id: usize,
    composer_id: usize,
}

impl From<&DockState<GmyEditorTab>> for StoredDockState {
    fn from(value: &DockState<GmyEditorTab>) -> Self {
        let focused = value
            .focused_leaf()
            .map(|(sid, nid)| (sid.0, nid.0))
            .unwrap_or((0, 0));
        Self {
            surfaces: value
                .iter_surfaces()
                .filter_map(|surf| match surf {
                    egui_dock::Surface::Empty => None,
                    egui_dock::Surface::Main(tree) => {
                        Some(DockSurface::Main(DockNode::store(tree, NodeIndex(0))))
                    }
                    egui_dock::Surface::Window(tree, state) => Some(DockSurface::Window(
                        DockNode::store(tree, NodeIndex(0)),
                        state.rect().into(),
                    )),
                })
                .collect(),
            focused,
        }
    }
}

impl StoredDockState {
    /// Creates a new dock state based on the stored data
    pub fn restore(
        &self,
        handle: FileHandle,
        typeset_tasks: mpsc::SyncSender<TypesetTask>,
        typeset_cache: Arc<Mutex<TypesetCache>>,
    ) -> (DockState<GmyEditorTab>, usize, usize) {
        let mut dock_state = DockState::new(Vec::new());
        let mut state = RestoreState {
            handle,
            typeset_tasks,
            typeset_cache,
            previews: HashMap::new(),
            typesetters: HashMap::new(),
            charts: HashMap::new(),
            composers: HashMap::new(),
            composer_previews: HashMap::new(),
            editor_id: 0,
            composer_id: 0,
        };

        self.surfaces.iter().for_each(|surf| match surf {
            DockSurface::Main(root) => {
                let tabs = root.get_left_tabs(&mut state);
                dock_state = DockState::new(tabs);
                root.restore(dock_state.main_surface_mut(), NodeIndex(0), &mut state);
            }
            DockSurface::Window(root, pos) => {
                let tabs = root.get_left_tabs(&mut state);
                let window = dock_state.add_window(tabs);
                match dock_state.get_surface_mut(window).unwrap() {
                    egui_dock::Surface::Window(tree, window_state) => {
                        window_state.set_position((pos.x, pos.y).into());
                        window_state.set_size((pos.w, pos.h).into());
                        root.restore(tree, NodeIndex(0), &mut state);
                    }
                    _ => {}
                }
            }
        });
        dock_state.set_focused_node_and_surface((
            SurfaceIndex(self.focused.0),
            NodeIndex(self.focused.1),
        ));

        // if there are orphaned typeset/chart/preview windows, insert them somewhere
        // (this should only happen if something went wrong with the save but better to have it)
        for (_, tp) in state.previews.drain() {
            dock_state.push_to_focused_leaf(GmyEditorTab::TypesetPreview(tp));
        }
        for (_, ti) in state.typesetters.drain() {
            dock_state.push_to_focused_leaf(GmyEditorTab::TypesetInput(ti));
        }
        for (_, ce) in state.charts.drain() {
            dock_state.push_to_focused_leaf(GmyEditorTab::ChartEditor(ce));
        }

        (dock_state, state.editor_id, state.composer_id)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
/// A stored window position and size
pub(super) struct WindowPos {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl From<egui::Rect> for WindowPos {
    fn from(value: egui::Rect) -> Self {
        if value.is_finite() {
            let size = value.size();
            Self {
                x: value.min.x,
                y: value.min.y,
                w: size.x,
                h: size.y,
            }
        } else {
            Self {
                x: 40.0,
                y: 40.0,
                w: 500.0,
                h: 500.0,
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
/// A stored dock surface
pub(super) enum DockSurface {
    Main(DockNode),
    Window(DockNode, WindowPos),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
/// A stored dock node
pub(super) enum DockNode {
    Empty,
    Leaf {
        tabs: Vec<TabDummy>,
        active_tab: usize,
        collapsed: bool,
    },
    Vertical {
        top: Box<DockNode>,
        bottom: Box<DockNode>,
        ratio: f32,
        collapsed: bool,
    },
    Horizontal {
        left: Box<DockNode>,
        right: Box<DockNode>,
        ratio: f32,
        collapsed: bool,
    },
}

impl DockNode {
    /// Converts the given node into a storable format
    pub fn store(tree: &egui_dock::Tree<GmyEditorTab>, idx: NodeIndex) -> Self {
        match &tree[idx] {
            egui_dock::Node::Empty => Self::Empty,
            egui_dock::Node::Leaf(node) => Self::Leaf {
                tabs: node.tabs.iter().map(|tab| tab.into()).collect(),
                active_tab: node.active.0,
                collapsed: node.collapsed,
            },
            egui_dock::Node::Horizontal(node) => Self::Horizontal {
                left: Box::new(Self::store(tree, idx.left())),
                right: Box::new(Self::store(tree, idx.right())),
                ratio: node.fraction,
                collapsed: node.fully_collapsed,
            },
            egui_dock::Node::Vertical(node) => Self::Vertical {
                top: Box::new(Self::store(tree, idx.left())),
                bottom: Box::new(Self::store(tree, idx.right())),
                ratio: node.fraction,
                collapsed: node.fully_collapsed,
            },
        }
    }

    /// Restores the dock state for the given node
    pub fn restore(
        &self,
        tree: &mut egui_dock::Tree<GmyEditorTab>,
        idx: NodeIndex,
        state: &mut RestoreState,
    ) {
        match self {
            DockNode::Empty => {}
            DockNode::Leaf {
                tabs: _,
                active_tab,
                collapsed,
            } => {
                tree[idx].set_collapsed(*collapsed);
                tree.set_active_tab(idx, TabIndex(*active_tab));
            }
            DockNode::Horizontal {
                left,
                right,
                ratio,
                collapsed,
            } => {
                let tabs = right.get_left_tabs(state);
                if tabs.len() == 0 {
                    // if there are no tabs to add,
                    right.restore(tree, idx, state)
                } else {
                    let [lidx, ridx] = tree.split_right(idx, *ratio, tabs);
                    left.restore(tree, lidx, state);
                    right.restore(tree, ridx, state);
                }
                tree[idx].set_collapsed(*collapsed);
            }
            DockNode::Vertical {
                top,
                bottom,
                ratio,
                collapsed,
            } => {
                let tabs = bottom.get_left_tabs(state);
                if tabs.len() == 0 {
                    // if there are no tabs to add,
                    bottom.restore(tree, idx, state)
                } else {
                    let [tidx, bidx] = tree.split_below(idx, *ratio, tabs);
                    top.restore(tree, tidx, state);
                    bottom.restore(tree, bidx, state);
                }
                tree[idx].set_collapsed(*collapsed);
            }
        }
    }

    /// Gets the tabs of the first leaf node encountered by always descending the left side of the tree
    pub fn get_left_tabs(&self, state: &mut RestoreState) -> Vec<GmyEditorTab> {
        match self {
            Self::Empty => Vec::new(),
            Self::Leaf {
                tabs,
                active_tab: _,
                collapsed: _,
            } => tabs
                .iter()
                .filter_map(|dummy| Self::restore_tab(dummy, state))
                .collect(),
            Self::Horizontal {
                left,
                right: _,
                ratio: _,
                collapsed: _,
            } => left.get_left_tabs(state),
            Self::Vertical {
                top,
                bottom: _,
                ratio: _,
                collapsed: _,
            } => top.get_left_tabs(state),
        }
    }

    /// Restores a tab from the stored dummy data, returning `None` if a tab cannot be restored
    /// (which should not happen with data stored from the actual file but i don't trust my code enough)
    pub fn restore_tab(tab: &TabDummy, state: &mut RestoreState) -> Option<GmyEditorTab> {
        match tab.tab_type {
            GmyEditorTabType::CharEditor => {
                let new_tab =
                    CharEditor::with_char(&tab.reference, state.editor_id, state.handle.clone());
                state.editor_id += 1;
                new_tab.map(|ce| GmyEditorTab::CharEditor(ce))
            }
            GmyEditorTabType::ParserEditor => Some(GmyEditorTab::ParserEditor(ParserEditor::new(
                state.handle.clone(),
            ))),
            GmyEditorTabType::Settings => Some(GmyEditorTab::Settings(SettingsWindow::new(
                state.handle.clone(),
            ))),
            GmyEditorTabType::TypesetInput => {
                let id = tab.reference.parse().unwrap();
                state
                    .typesetters
                    .remove(&id)
                    .or_else(|| {
                        let (input, preview) = TypesetInput::new(
                            id,
                            state.typeset_tasks.clone(),
                            state.typeset_cache.clone(),
                            &state.handle.borrow().settings,
                        );
                        state.previews.insert(id, preview);
                        Some(input)
                    })
                    .map(|input| GmyEditorTab::TypesetInput(input))
            }
            GmyEditorTabType::TypesetPreview => {
                if let Ok(id) = tab.reference.parse() {
                    state
                        .previews
                        .remove(&id)
                        .or_else(|| {
                            if id < ChartEditor::ID_OFFSET {
                                let (input, preview) = TypesetInput::new(
                                    id,
                                    state.typeset_tasks.clone(),
                                    state.typeset_cache.clone(),
                                    &state.handle.borrow().settings,
                                );
                                state.typesetters.insert(id, input);
                                Some(preview)
                            } else if id < CharComposer::ID_OFFSET {
                                let (name, chart) = state
                                    .handle
                                    .borrow()
                                    .charts
                                    .get(id - ChartEditor::ID_OFFSET)?
                                    .clone();
                                let (ce, preview) = ChartEditor::new(
                                    id,
                                    chart,
                                    name,
                                    state.typeset_tasks.clone(),
                                    state.typeset_cache.clone(),
                                    state.handle.clone(),
                                );
                                state.charts.insert(id, ce);
                                Some(preview)
                            } else {
                                None
                            }
                        })
                        .map(|preview| GmyEditorTab::TypesetPreview(preview))
                } else if let Some((_, name_str)) = tab.reference.split_once(':') {
                    let name = name_str.to_string();
                    state
                        .composer_previews
                        .remove(&name)
                        .or_else(|| {
                            let (cmp, preview) = CharComposer::open(
                                state.composer_id,
                                name.clone(),
                                state.handle.clone(),
                                state.typeset_tasks.clone(),
                                state.typeset_cache.clone(),
                            )?;
                            state.composer_id += 1;
                            state.composers.insert(name, cmp);
                            Some(preview)
                        })
                        .map(|preview| GmyEditorTab::TypesetPreview(preview))
                } else {
                    None
                }
            }
            GmyEditorTabType::ChartEditor => {
                let id = tab.reference.parse().unwrap();
                state
                    .charts
                    .remove(&id)
                    .or_else(|| {
                        let (name, chart) = state
                            .handle
                            .borrow()
                            .charts
                            .get(id - ChartEditor::ID_OFFSET)?
                            .clone();
                        let (ce, preview) = ChartEditor::new(
                            id,
                            chart,
                            name,
                            state.typeset_tasks.clone(),
                            state.typeset_cache.clone(),
                            state.handle.clone(),
                        );
                        state.previews.insert(id, preview);
                        Some(ce)
                    })
                    .map(|ce| GmyEditorTab::ChartEditor(ce))
            }
            GmyEditorTabType::Composer => {
                let name = tab
                    .reference
                    .split_once(':')
                    .map(|(_, name_str)| name_str.to_string())?;
                state
                    .composers
                    .remove(&name)
                    .or_else(|| {
                        let (cmp, preview) = CharComposer::open(
                            state.composer_id,
                            name.clone(),
                            state.handle.clone(),
                            state.typeset_tasks.clone(),
                            state.typeset_cache.clone(),
                        )?;
                        state.composer_previews.insert(name, preview);
                        Some(cmp)
                    })
                    .map(|cmp| GmyEditorTab::Composer(cmp))
            }
        }
    }
}
