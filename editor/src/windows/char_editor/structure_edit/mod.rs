use egui::{CornerRadius, OutputCommand};
use glam::f32::{Affine2, Vec2};

use graphemy::character::*;
use graphemy::settings::FileSettings;

use crate::{
    preferences::PREFERENCES,
    util::{unique_name, ColorSpec},
    windows::char_editor::CopyComponent,
};

use super::{
    comp_panel::{CompPanelCommand, CreateCommand},
    details_panel::PathAppendCommand,
    SelComponent,
};

mod grid;
use grid::*;
pub mod preview;
use preview::*;
mod selection;
use selection::*;
mod path_draw;
use path_draw::*;
pub mod theme;
use theme::*;
mod anchor;
use anchor::*;

/// The behavioral state of the character structure editor
enum EditState {
    /// Idle, allows moving to any of the other states
    Idle,
    /// Selecting a rectangle area
    AreaSelect(Vec2),
    /// Dragging a point or selection
    Drag(DragAction),
    /// Placing a new component
    PlaceComponent(CharComponentSpec, AnchorSelector),
    /// Placing a new next character position
    PlaceNext(CharPosition, AnchorSelector),
    /// Drawing a new path
    DrawPath(PathDraw, AnchorSelector),
    /// Appending to a path
    AppendPath(PathDraw, usize, AnchorSelector),
    /// Pasting copied components
    Paste(Vec<CopyComponent>),
}

impl EditState {
    pub fn anchor_sel_mut(&mut self) -> Option<&mut AnchorSelector> {
        match self {
            Self::PlaceComponent(_, sel) => Some(sel),
            Self::PlaceNext(_, sel) => Some(sel),
            Self::DrawPath(_, sel) => Some(sel),
            Self::AppendPath(_, _, sel) => Some(sel),
            _ => None,
        }
    }

    pub fn cur_pos_mut(&mut self) -> Option<&mut CharPosition> {
        match self {
            Self::PlaceComponent(comp, _) => Some(&mut comp.pos),
            Self::PlaceNext(pos, _) => Some(pos),
            Self::DrawPath(draw, _) => draw.cur_pos_mut(),
            Self::AppendPath(draw, _, _) => draw.cur_pos_mut(),
            _ => None,
        }
    }
}

/// The internal data of the structure editor
pub(super) struct StructureEditor {
    edit_state: EditState,
    view: BoundingBox,
    selection: Selection,
    snap_increment: f32,
}

impl StructureEditor {
    /// Initializes the internal data
    pub fn new(bb: BoundingBox) -> Self {
        Self {
            edit_state: EditState::Idle,
            view: bb,
            selection: Selection::empty(),
            snap_increment: 1.0,
        }
    }

    /// Gets the snap increment, used by the details panel to adjust the adjustment speed
    pub fn snap_increment(&self) -> f32 {
        self.snap_increment
    }

    /// Draws the structure editor and handles inputs
    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        command: &Option<CompPanelCommand>,
        path_command: Option<PathAppendCommand>,
        structure: &mut CharStructure,
        sel_component: &mut Option<super::SelComponent>,
        settings: &FileSettings,
        modified: &mut bool,
    ) -> bool {
        let theme = PREFERENCES
            .read()
            .map(|prefs| prefs.get_char_edit_theme().clone())
            .unwrap_or(CharEditTheme::new(crate::preferences::ColorTheme::Dark));

        let (response, painter) =
            ui.allocate_painter(ui.available_size(), egui::Sense::click_and_drag());
        painter.rect_filled(
            painter.clip_rect(),
            egui::epaint::CornerRadius::ZERO,
            theme.bg,
        );
        if response.clicked() || response.drag_started() {
            response.request_focus();
        }
        let focused = response.has_focus();

        let num_comp = structure.components.len();

        // resolve the character for preview
        let preview_resolution = match UnresolvedChar::from(&*structure)
            .resolve(structure.preview_bb.as_ref().cloned())
        {
            Ok(ch) => ch,
            Err(err) => {
                let error_str = err
                    .iter()
                    .map(|e| format!("{e}"))
                    .collect::<Vec<_>>()
                    .join("\n");
                painter.text(
                    painter.clip_rect().min,
                    egui::Align2::LEFT_TOP,
                    format!("Error resolving character:\n{error_str}"),
                    egui::FontId::default(),
                    egui::Color32::RED,
                );
                return false;
            }
        };

        // compute transforms
        let bb = preview_resolution.get_bb();
        let size = self.view.size();
        let clip_rect = painter.clip_rect();
        let scale = (clip_rect.size().x / size.0).min(clip_rect.size().y / size.1);
        self.snap_increment = get_grid_size(10.0 / scale, settings.grid_size);
        let xcenter = (clip_rect.size().x - (scale * size.0)) * 0.5;
        let ycenter = (clip_rect.size().y - (scale * size.1)) * 0.5;
        let offset = Vec2::from((
            clip_rect.min.x - scale * self.view.left,
            clip_rect.min.y - scale * self.view.top,
        ));

        let transform = Affine2::from_translation(offset)
            * Affine2::from_translation((xcenter, ycenter).into())
            * Affine2::from_scale((scale, scale).into());
        let tf_inv = transform.inverse();

        draw_grid(&painter, &transform, settings, &theme);

        let bbox_min = transform.transform_point2((bb.left, bb.top).into());
        let bbox_max = transform.transform_point2((bb.right, bb.bottom).into());
        painter.rect_stroke(
            egui::Rect {
                min: (bbox_min.x, bbox_min.y).into(),
                max: (bbox_max.x, bbox_max.y).into(),
            },
            egui::CornerRadius::ZERO,
            egui::Stroke::new(1.0, egui::Color32::GRAY),
            egui::StrokeKind::Middle,
        );

        let snapped_hover_pos = response.hover_pos().map(|pos| {
            round_vec_to(
                self.snap_increment,
                tf_inv.transform_point2((pos.x, pos.y).into()),
            )
        });
        let resolver = preview_resolution.resolve_res().to_owned();

        // generate preview
        let mut preview =
            preview::CharPreview::from_char(structure, &transform, &resolver.as_ref());
        self.selection.update(&preview);
        self.selection.draw_anchors(&painter, &preview, &theme);
        preview.draw(&painter, &theme);
        self.selection.draw(&painter, theme.selection, &theme);
        let mut selectable_positions = Selection::from(&preview);

        // handle create component shortcuts
        let mut command_int = command.clone();
        if focused && command_int.is_none() {
            if ui.input_mut(|i| {
                i.consume_shortcut(&egui::KeyboardShortcut::new(
                    egui::Modifiers::COMMAND,
                    egui::Key::Num1,
                ))
            }) {
                command_int = Some(CompPanelCommand::Create(CreateCommand::Path));
            }
            if ui.input_mut(|i| {
                i.consume_shortcut(&egui::KeyboardShortcut::new(
                    egui::Modifiers::COMMAND,
                    egui::Key::Num2,
                ))
            }) {
                command_int = Some(CompPanelCommand::Create(CreateCommand::Container));
            }
            if ui.input_mut(|i| {
                i.consume_shortcut(&egui::KeyboardShortcut::new(
                    egui::Modifiers::COMMAND,
                    egui::Key::Num3,
                ))
            }) {
                command_int = Some(CompPanelCommand::Create(CreateCommand::Reference));
            }
            if ui.input_mut(|i| {
                i.consume_shortcut(&egui::KeyboardShortcut::new(
                    egui::Modifiers::COMMAND,
                    egui::Key::Num4,
                ))
            }) {
                command_int = Some(CompPanelCommand::Create(CreateCommand::Next));
            }
        }

        let mut add_undo_state = false;

        match &mut self.edit_state {
            EditState::Idle => {
                // respond to commands from the component panel or shortcuts
                match &command_int {
                    Some(CompPanelCommand::Create(create_type)) => {
                        response.request_focus();
                        add_undo_state = true;
                        match create_type {
                            CreateCommand::Reference => {
                                let names = structure
                                    .components
                                    .iter()
                                    .map(|comp| comp.tag.clone())
                                    .collect::<Vec<_>>();
                                let name =
                                    unique_name("ref", |name| !names.iter().any(|s| *s == *name));
                                self.edit_state = EditState::PlaceComponent(
                                    CharComponentSpec::new_ref(name),
                                    AnchorSelector::default(),
                                );
                            }
                            CreateCommand::Container => {
                                let names = structure
                                    .components
                                    .iter()
                                    .map(|comp| comp.tag.clone())
                                    .collect::<Vec<_>>();
                                let name =
                                    unique_name("con", |name| !names.iter().any(|s| *s == *name));
                                self.edit_state = EditState::PlaceComponent(
                                    CharComponentSpec::new_container(
                                        name,
                                        CharContainerLayout::Auto,
                                    ),
                                    AnchorSelector::default(),
                                );
                            }
                            CreateCommand::Next => {
                                self.edit_state = EditState::PlaceNext(
                                    CharPosition::new(Vec2::ZERO),
                                    AnchorSelector::default(),
                                );
                            }
                            CreateCommand::Path => {
                                self.edit_state =
                                    EditState::DrawPath(PathDraw::new(), AnchorSelector::default());
                            }
                        }
                    }
                    Some(CompPanelCommand::Select(sel_comp, merge)) => {
                        let new_sel = match sel_comp {
                            SelComponent::Component(idx) => {
                                Selection::from_comp(&preview.components[*idx], *idx)
                            }
                            SelComponent::Next(idx) => Selection::from_comp(
                                &preview.components[idx + num_comp],
                                idx + num_comp,
                            ),
                        };
                        if *merge {
                            self.selection.merge(new_sel);
                        } else {
                            self.selection = new_sel;
                        }
                    }
                    _ => {}
                }
                // respond to commands issued from the path details panel
                match path_command {
                    Some(PathAppendCommand::Extend(idx)) => {
                        let prev_pos = structure
                            .components
                            .get(idx)
                            .and_then(|spec| match &spec.comp {
                                CharComponent::Path {
                                    segments,
                                    fill: _,
                                    stroke: _,
                                } => segments.last().map(|seg| seg.last_pos().cloned()),
                                _ => None,
                            })
                            .flatten()
                            .unwrap_or_default();
                        let path = vec![
                            PathSegment::Move(prev_pos.clone()),
                            PathSegment::Line(prev_pos),
                        ];
                        add_undo_state = true;
                        self.edit_state = EditState::AppendPath(
                            PathDraw::initialized(path),
                            idx,
                            AnchorSelector::default(),
                        )
                    }
                    Some(PathAppendCommand::NewComponent(idx)) => {
                        add_undo_state = true;
                        self.edit_state =
                            EditState::AppendPath(PathDraw::new(), idx, AnchorSelector::default())
                    }
                    _ => {}
                }

                // clear selection when escape is pressed
                if focused
                    && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
                {
                    self.selection.clear()
                }

                // handle hovered position
                let screen_pos = response.hover_pos().unwrap_or_default();
                let logical_pos = snapped_hover_pos.unwrap_or_default();
                selectable_positions.filter_near(screen_pos.to_glam(), 5.0);
                let add_when_selected = selectable_positions.clone();
                selectable_positions.filter_bezier(
                    ui.input(|i| i.modifiers.matches_logically(egui::Modifiers::COMMAND)),
                );
                selectable_positions.keep_nearest(screen_pos.to_glam());
                selectable_positions.draw(&painter, theme.hover, &theme);

                // drag and area select
                if selectable_positions.size() == 0
                    && response.is_pointer_button_down_on()
                    && ui.input(|i| i.pointer.primary_down())
                {
                    self.edit_state = EditState::AreaSelect(screen_pos.to_glam())
                } else if selectable_positions.size() > 0
                    && response.is_pointer_button_down_on()
                    && ui.input(|i| i.pointer.primary_down())
                {
                    *sel_component = selectable_positions.comp_id(num_comp);
                    if ui.input(|i| i.modifiers.matches_logically(egui::Modifiers::SHIFT)) {
                        self.selection.merge(add_when_selected)
                    } else {
                        add_undo_state = true;
                        // set the drag point if we start a drag action
                        if self
                            .selection
                            .contains(selectable_positions.points.first().unwrap())
                        {
                            self.edit_state = EditState::Drag(DragAction {
                                prev_pos: logical_pos,
                                selection: self.selection.clone(),
                            });
                        } else {
                            self.selection = selectable_positions.clone();
                            self.edit_state = EditState::Drag(DragAction {
                                prev_pos: logical_pos,
                                selection: selectable_positions,
                            });
                        }
                    }
                }
            }
            EditState::AreaSelect(startpos) => {
                let endpos = response.hover_pos().unwrap_or_default();
                let min = (startpos.x.min(endpos.x), startpos.y.min(endpos.y));
                let max = (startpos.x.max(endpos.x), startpos.y.max(endpos.y));
                painter.rect_stroke(
                    egui::Rect::from_min_max((min.0, min.1).into(), (max.0, max.1).into()),
                    egui::CornerRadius::ZERO,
                    egui::Stroke::new(1.0, egui::Color32::GRAY),
                    egui::StrokeKind::Middle,
                );
                if !response.is_pointer_button_down_on() {
                    selectable_positions.filter_within(min.0, min.1, max.0, max.1);
                    if ui.input(|i| i.modifiers.matches_logically(egui::Modifiers::SHIFT)) {
                        self.selection.merge(selectable_positions)
                    } else {
                        self.selection = selectable_positions
                    }
                    self.edit_state = EditState::Idle
                }
            }
            EditState::Drag(DragAction {
                ref mut prev_pos,
                ref mut selection,
            }) => {
                selection.update(&preview);
                selection.draw(&painter, theme.selection, &theme);
                if let Some(new_pos) = snapped_hover_pos {
                    let drag_amt = new_pos - *prev_pos;
                    let bezier_mode = if selection.size() > 1 {
                        BezierMoveMode::Basic
                    } else if ui.input(|i| i.modifiers.matches_logically(egui::Modifiers::COMMAND))
                    {
                        BezierMoveMode::MoveOpposite
                    } else {
                        BezierMoveMode::MoveControl
                    };
                    selection.move_by(&mut preview, drag_amt, &bezier_mode);
                    *prev_pos = new_pos;
                }
                if !response.is_pointer_button_down_on() {
                    self.edit_state = EditState::Idle;
                    *modified = true;
                }
            }
            EditState::PlaceComponent(comp, _) => {
                let mut preview =
                    CharPreview::from_comp(comp, &transform, &resolver.as_ref(), &IgnoreSubChars);
                preview.draw(&painter, &theme);
                let mut comp_selection = Selection::from_char(&preview);
                comp_selection.draw_anchors(&painter, &preview, &theme);
                let anchor = match preview.components.first().unwrap() {
                    ComponentPreview::Container(ppos, _, _)
                    | ComponentPreview::Reference(ppos, _, _) => ppos
                        .anchor
                        .map(|anch| tf_inv.transform_point2(anch))
                        .unwrap_or_default(),
                    _ => unreachable!(),
                };
                if let Some(new_pos) = snapped_hover_pos {
                    let rel_pos = new_pos - anchor;
                    comp_selection.move_to(&mut preview, rel_pos);
                }
                if response.clicked() {
                    structure.components.push(comp.clone());
                    self.edit_state = EditState::Idle;
                    *modified = true;
                } else if focused
                    && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
                {
                    self.edit_state = EditState::Idle;
                }
            }
            EditState::PlaceNext(pos, _) => {
                let mut preview =
                    CharPreview::from_next(pos, &transform, &resolver.as_ref(), &IgnoreSubChars);
                preview.draw(&painter, &theme);
                let mut comp_selection = Selection::from_char(&preview);
                comp_selection.draw_anchors(&painter, &preview, &theme);
                let anchor = match preview.components.first().unwrap() {
                    ComponentPreview::Next(ppos) => ppos
                        .anchor
                        .map(|anch| tf_inv.transform_point2(anch))
                        .unwrap_or_default(),
                    _ => unreachable!(),
                };
                if let Some(new_pos) = snapped_hover_pos {
                    let rel_pos = new_pos - anchor;
                    comp_selection.move_to(&mut preview, rel_pos);
                }
                if response.clicked() {
                    structure.next.push((pos.clone(), Vec::new()));
                    self.edit_state = EditState::Idle;
                    *modified = true;
                } else if focused
                    && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
                {
                    self.edit_state = EditState::Idle;
                }
            }
            EditState::DrawPath(path_draw, _) => {
                path_draw.show(
                    &painter,
                    &transform,
                    &resolver.as_ref(),
                    &response,
                    snapped_hover_pos.unwrap_or_default(),
                    &theme,
                );
                if path_draw.is_done() {
                    let names = structure
                        .components
                        .iter()
                        .map(|comp| comp.tag.clone())
                        .collect::<Vec<_>>();
                    let name = unique_name("path", |name| !names.iter().any(|s| *s == *name));
                    let new_path = CharComponentSpec::new_path(name, path_draw.finalize());
                    structure.components.push(new_path);
                    self.edit_state = EditState::Idle;
                    *modified = true;
                } else if focused
                    && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
                {
                    self.edit_state = EditState::Idle;
                }
            }
            EditState::AppendPath(path_draw, idx, _) => {
                path_draw.show(
                    &painter,
                    &transform,
                    &resolver.as_ref(),
                    &response,
                    snapped_hover_pos.unwrap_or_default(),
                    &theme,
                );
                if path_draw.is_done() {
                    if let Some(comp) = structure.components.get_mut(*idx) {
                        if let CharComponent::Path {
                            segments,
                            fill: _,
                            stroke: _,
                        } = &mut comp.comp
                        {
                            merge_paths(segments, path_draw.finalize());
                        }
                    };
                    self.edit_state = EditState::Idle;
                    *modified = true;
                } else if focused
                    && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
                {
                    self.edit_state = EditState::Idle;
                };
            }
            EditState::Paste(components) => {
                if let Some(offset) = snapped_hover_pos {
                    let first_pos = components
                        .first()
                        .map(|comp| comp.first_pos())
                        .unwrap_or_default();
                    let mut instance: Vec<_> = components
                        .iter()
                        .filter_map(|comp| comp.restore_as_comp(&(offset - first_pos)))
                        .collect();
                    let mut inst_next: Vec<_> = components
                        .iter()
                        .filter_map(|comp| comp.restore_as_next(&(offset - first_pos)))
                        .collect();
                    let previews = instance.iter_mut().map(|comp| {
                        CharPreview::from_comp(
                            comp,
                            &transform,
                            &resolver.as_ref(),
                            &IgnoreSubChars,
                        )
                    });
                    let previews_next = inst_next.iter_mut().map(|(comp, _)| {
                        CharPreview::from_next(
                            comp,
                            &transform,
                            &resolver.as_ref(),
                            &IgnoreSubChars,
                        )
                    });
                    for preview in previews {
                        preview.draw(&painter, &theme);
                    }
                    for preview in previews_next {
                        preview.draw(&painter, &theme);
                    }
                    if response.clicked() {
                        let names = structure
                            .components
                            .iter()
                            .map(|comp| comp.tag.clone())
                            .collect::<Vec<_>>();
                        for mut comp in instance {
                            let name =
                                unique_name(&comp.tag, |name| !names.iter().any(|s| *s == *name));
                            comp.tag = name;
                            structure.components.push(comp);
                        }
                        structure.next.append(&mut inst_next);
                        self.edit_state = EditState::Idle;
                        *modified = true;
                    } else if focused
                        && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
                    {
                        self.edit_state = EditState::Idle;
                    }
                }
            }
        };
        // handle middle mouse to pan
        if response.dragged_by(egui::PointerButton::Middle) {
            self.view.translate((response.drag_delta() / -scale).into());
        }
        if response.hovered() {
            // handle scroll to zoomdialog
            ui.input(|input| {
                let scroll = -input.raw_scroll_delta.y;
                if scroll != 0.0 {
                    let size = self.view.size();
                    self.view = self
                        .view
                        .expand_xy(size.0 * scroll * 0.002, size.1 * scroll * 0.002);
                }
            });
        }
        if focused {
            let mut copy = false;
            ui.input(|input| {
                for evt in &input.events {
                    match evt {
                        egui::Event::Paste(val) => {
                            self.paste(val);
                        }
                        egui::Event::Copy => {
                            copy = true;
                        }
                        _ => {}
                    }
                }
            });
            if copy {
                let mut components = Vec::new();
                for pt in &self.selection.points {
                    let comp_ref = match pt.reference {
                        SelectPosRef::Reference(idx) | SelectPosRef::Container(idx) => {
                            SelComponent::Component(idx)
                        }
                        SelectPosRef::Path { comp, seg: _ }
                        | SelectPosRef::Bezier {
                            comp,
                            seg: _,
                            point: _,
                        } => SelComponent::Component(comp),
                        SelectPosRef::Next(idx) => SelComponent::Next(idx),
                    };
                    if !components.contains(&comp_ref) {
                        components.push(comp_ref);
                    }
                }
                let copy = components
                    .into_iter()
                    .filter_map(|comp| {
                        CopyComponent::new(comp, &structure, &SubCharCounter::from(&*structure))
                            .ok()
                    })
                    .collect::<Vec<_>>();
                if let Ok(copy_str) = ron::ser::to_string(&copy) {
                    ui.output_mut(|o| o.commands.push(OutputCommand::CopyText(copy_str)));
                }
            }
        }

        // handle anchor editing updates
        let update_pos = if let Some(anchor) = self.edit_state.anchor_sel_mut() {
            painter.text(
                painter.clip_rect().left_bottom(),
                egui::Align2::LEFT_BOTTOM,
                format!("anchor: {}", anchor.label(structure)),
                egui::FontId::monospace(15.0),
                PREFERENCES
                    .read()
                    .map(|prefs| {
                        prefs
                            .style
                            .char_edit_theme_built
                            .as_ref()
                            .map(|theme| theme.anchor_line.color)
                    })
                    .ok()
                    .flatten()
                    .unwrap_or(ColorSpec::white())
                    .into(),
            );
            if ui.input_mut(|i| {
                i.consume_shortcut(&egui::KeyboardShortcut::new(
                    egui::Modifiers::SHIFT.plus(egui::Modifiers::COMMAND),
                    egui::Key::A,
                ))
            }) {
                anchor.advance_dir_mode();
                let gen_pos = snapped_hover_pos.unwrap_or_default();
                Some(anchor.generate(&gen_pos, structure, &resolver.as_ref()))
            } else if ui.input_mut(|i| {
                i.consume_shortcut(&egui::KeyboardShortcut::new(
                    egui::Modifiers::SHIFT,
                    egui::Key::A,
                ))
            }) {
                let gen_pos = snapped_hover_pos.unwrap_or_default();
                Some(anchor.generate(&gen_pos, structure, &resolver.as_ref()))
            } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::A)) {
                anchor.advance(structure.components.len());
                let gen_pos = snapped_hover_pos.unwrap_or_default();
                Some(anchor.generate(&gen_pos, structure, &resolver.as_ref()))
            } else {
                None
            }
        } else {
            None
        };
        if let Some(anchored_pos) = update_pos {
            self.edit_state.cur_pos_mut().map(|pos| *pos = anchored_pos);
        };

        // draw outline if the editor has focus
        if focused {
            painter.rect_stroke(
                painter.clip_rect(),
                CornerRadius::ZERO,
                egui::Stroke::new(
                    1.0,
                    PREFERENCES
                        .read()
                        .map(|prefs| {
                            prefs
                                .style
                                .overrides
                                .as_ref()
                                .unwrap()
                                .widget_active
                                .fg_stroke
                        })
                        .ok()
                        .flatten()
                        .unwrap_or(ColorSpec::white()),
                ),
                egui::StrokeKind::Inside,
            );
        }

        add_undo_state
    }

    fn paste(&mut self, val: &str) {
        if let Ok(comps) = ron::de::from_str(val) {
            self.edit_state = EditState::Paste(comps)
        }
    }

    pub fn is_idle(&self) -> bool {
        matches!(self.edit_state, EditState::Idle)
    }
}

/// How to handle moving bezier nodes
enum BezierMoveMode {
    /// Only move the points in the selection, used when multiple points are selected
    Basic,
    /// Move control points along the main node, the default mode
    MoveControl,
    /// Move opposite control nodes when dragging control nodes, used when control is held
    MoveOpposite,
}

/// The internal data used by a dragging action
#[derive(Debug)]
pub struct DragAction {
    prev_pos: Vec2,
    selection: Selection,
}

/// Trait to allow easily converting [glam] vectors to [egui::Pos2]
pub(super) trait GlamToEgui {
    fn to_egui(&self) -> egui::Pos2;
}

impl GlamToEgui for Vec2 {
    fn to_egui(&self) -> egui::Pos2 {
        egui::pos2(self.x, self.y)
    }
}

/// Trait to allow easily converting [egui] vectors to [glam::f32::Vec2]
pub(super) trait EguiToGlam {
    fn to_glam(&self) -> Vec2;
}

impl EguiToGlam for egui::Pos2 {
    fn to_glam(&self) -> Vec2 {
        Vec2::new(self.x, self.y)
    }
}

impl EguiToGlam for egui::Vec2 {
    fn to_glam(&self) -> Vec2 {
        Vec2::new(self.x, self.y)
    }
}
