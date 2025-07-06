use glam::f32::{Affine2, Vec2};
use graphemy::character::ResolverStateRef;

use crate::windows::char_editor::structure_edit::Selection;

use super::{
    preview::IgnoreSubChars, theme::CharEditTheme, CharPosition, CharPreview, PathSegment,
};

/// Sub-States of the path drawing state
enum PathDrawState {
    /// The base state, placing new nodes
    Place,
    /// Intermediate state entered when mouse buttons are held down to allow better handling of the immediate click position.
    /// Egui drag handling requires some minimum offset that results in nodes not getting placed where the user intends, so drag
    /// actions are instead handled manually using this state.
    Clicked(Vec2),
    /// Manipulates the control points of a bezier segment
    ExtendBezier(Vec2, Vec2),
    /// Final state once a node has been placed by a right click
    Done,
}

/// The state of path drawing
pub(super) struct PathDraw {
    state: PathDrawState,
    /// Internal path data which is instantiated into a new path component once the operation is completed
    path: Vec<PathSegment>,
}

impl PathDraw {
    /// Creates a new path drawing operation
    pub fn new() -> Self {
        Self {
            state: PathDrawState::Place,
            path: vec![PathSegment::Move(CharPosition::new(Vec2::ZERO))],
        }
    }

    /// Creates a path drawing operation initializes with the given path instead of a move segment
    pub fn initialized(path: Vec<PathSegment>) -> Self {
        Self {
            state: PathDrawState::Place,
            path,
        }
    }

    /// Shows and updates the drawn path
    pub fn show(
        &mut self,
        painter: &egui::Painter,
        transform: &Affine2,
        resolver: &ResolverStateRef,
        response: &egui::Response,
        position: Vec2,
        theme: &CharEditTheme,
    ) {
        let path_len = self.path.len();
        let prev_pos = if path_len >= 2 {
            if let Some(Some(pos)) = self.path.get(path_len - 2).map(|seg| seg.last_pos()) {
                pos.clone()
            } else {
                CharPosition::new(Vec2::ZERO)
            }
        } else {
            CharPosition::new(Vec2::ZERO)
        };

        let preview = CharPreview::from_path(&mut self.path, transform, resolver, &IgnoreSubChars);
        let sel = Selection::from_char(&preview);
        sel.draw_anchors(painter, &preview, theme);
        preview.draw(painter, theme);

        match self.state {
            PathDrawState::Place => {
                if let Some(last_pos) = self.path.last_mut().unwrap().last_pos_mut() {
                    let anchor_pos = last_pos
                        .resolve(&Affine2::IDENTITY, resolver, &IgnoreSubChars, true)
                        .unwrap();
                    last_pos.offset = position - anchor_pos;
                }
                if let Some(PathSegment::Bezier([_, pos, lastpos])) =
                    self.path.get_mut(path_len - 1)
                {
                    *pos = lastpos.clone();
                }
                if response.is_pointer_button_down_on() {
                    self.state = PathDrawState::Clicked(position)
                }
            }
            PathDrawState::Clicked(pos) => {
                if response.drag_started_by(egui::PointerButton::Primary)
                    || response.drag_started_by(egui::PointerButton::Secondary)
                {
                    if let Some(seg) = self.path.get_mut(path_len - 1) {
                        if let PathSegment::Line(_) = seg {
                            seg.to_bezier(prev_pos)
                        }
                        let last = match seg {
                            PathSegment::Bezier([_, _, last]) | PathSegment::Move(last) => last,
                            _ => unreachable!(),
                        };
                        let anchor = last
                            .resolve(&Affine2::IDENTITY, resolver, &IgnoreSubChars, true)
                            .unwrap();
                        self.state = PathDrawState::ExtendBezier(pos, anchor);
                    };
                } else if !response.is_pointer_button_down_on() {
                    if response.clicked_by(egui::PointerButton::Secondary) {
                        self.state = PathDrawState::Done
                    } else if response.clicked_by(egui::PointerButton::Primary) {
                        let pos = self.path.last_mut().unwrap().last_pos().cloned().unwrap();
                        self.path.push(PathSegment::Line(pos));
                        self.state = PathDrawState::Place
                    } else {
                        self.state = PathDrawState::Place
                    }
                }
            }
            PathDrawState::ExtendBezier(node_pos, anchor_pos) => {
                let node_pos_rel = node_pos - anchor_pos;
                let handle_pos_rel = position - anchor_pos;
                let vector = handle_pos_rel - node_pos_rel;
                let opposite_pos = node_pos_rel - vector;

                if let Some(PathSegment::Bezier([_, pos, _])) = self.path.get_mut(path_len - 1) {
                    pos.offset = opposite_pos;
                }
                if !response.is_pointer_button_down_on() {
                    if response.drag_stopped_by(egui::PointerButton::Secondary) {
                        self.state = PathDrawState::Done
                    } else {
                        let mut pos = match self.path.get_mut(path_len - 1) {
                            Some(PathSegment::Bezier([_, _, pos]))
                            | Some(PathSegment::Move(pos))
                            | Some(PathSegment::Line(pos)) => pos.clone(),
                            _ => unreachable!(),
                        };

                        pos.offset = handle_pos_rel;

                        let new_seg = PathSegment::Bezier([pos.clone(), pos.clone(), pos]);
                        self.path.push(new_seg);
                        self.state = PathDrawState::Place
                    }
                }
            }
            PathDrawState::Done => {}
        }
    }

    pub fn cur_pos_mut(&mut self) -> Option<&mut CharPosition> {
        if matches!(self.state, PathDrawState::Place) {
            self.path.last_mut().unwrap().last_pos_mut()
        } else {
            None
        }
    }

    /// Returns `true` if the state of the operation is [PathDrawState::Done]
    pub fn is_done(&self) -> bool {
        matches!(self.state, PathDrawState::Done)
    }

    /// Moves all the segments of the path being drawn out to be instantiated into a new path component
    pub fn finalize(&mut self) -> Vec<PathSegment> {
        self.path.drain(..).collect()
    }
}
