use crate::util::ColorSpec;

use super::SelComponent;
use glam::f32::Vec2;

use super::{
    theme::CharEditTheme, BezierMoveMode, CharPreview, ComponentPreview, GlamToEgui, PathSegPreview,
};

/// Representation of a selection
///
/// All selection methods work with resolved screen positions unless otherwise noted
#[derive(Debug, Clone)]
pub(super) struct Selection {
    pub points: Vec<SelectPos>,
}

impl From<&CharPreview<'_>> for Selection {
    fn from(value: &CharPreview) -> Self {
        Self::from_char(value)
    }
}

impl Selection {
    /// Creates a new empty selection
    pub fn empty() -> Self {
        Self { points: Vec::new() }
    }

    /// Creates a selection from a character preview
    pub fn from_char(char_preview: &CharPreview) -> Self {
        let points = char_preview
            .components
            .iter()
            .enumerate()
            .flat_map(|(idx, comp)| Self::from_comp(comp, idx).points)
            .collect();
        Self { points }
    }

    /// Creates a selection from a single character component preview
    pub fn from_comp(component: &ComponentPreview, idx: usize) -> Self {
        match component {
            ComponentPreview::Reference(ppos, _, _) => Self {
                points: vec![SelectPos::reference(ppos.resolved_pos, idx)],
            },
            ComponentPreview::Container(ppos, _, _) => Self {
                points: vec![SelectPos::container(ppos.resolved_pos, idx)],
            },
            ComponentPreview::Next(ppos) => Self {
                points: vec![SelectPos::next(ppos.resolved_pos, idx)],
            },
            ComponentPreview::Path(segs) => {
                let points = segs
                    .iter()
                    .enumerate()
                    .flat_map(|(sidx, seg)| Self::from_path_seg(seg, idx, sidx).points)
                    .collect();
                Self { points }
            }
        }
    }

    /// Creates a selection from a path segment preview
    fn from_path_seg(seg: &PathSegPreview, cidx: usize, sidx: usize) -> Self {
        match seg {
            PathSegPreview::Move(ppos) | PathSegPreview::Line(ppos) => Self {
                points: vec![SelectPos::path(ppos.resolved_pos, cidx, sidx)],
            },
            PathSegPreview::Bezier(ppos) => Self {
                points: vec![
                    SelectPos::bezier(ppos[0].resolved_pos, cidx, sidx, 0),
                    SelectPos::bezier(ppos[1].resolved_pos, cidx, sidx, 1),
                    SelectPos::bezier(ppos[2].resolved_pos, cidx, sidx, 2),
                ],
            },
            PathSegPreview::Close(_) => Self { points: vec![] },
        }
    }

    /// Returns the number of points in the selection
    pub fn size(&self) -> usize {
        self.points.len()
    }

    /// Updates the resolved positions of the selection, discarding points which don't match the expected format to prevent
    /// selections changing more than expected
    pub fn update(&mut self, char_preview: &CharPreview) {
        self.points.retain_mut(|sel| sel.update(char_preview))
    }

    /// Clears the selection
    pub fn clear(&mut self) {
        self.points.clear()
    }

    /// Checks if `pos` is in the selection
    pub fn contains(&mut self, pos: &SelectPos) -> bool {
        self.points.contains(pos)
    }

    /// Discards all points in the selection except the one nearest to `target_pos`
    pub fn keep_nearest(&mut self, target_pos: Vec2) {
        self.sort_nearest(target_pos);
        self.points.truncate(1);
    }

    /// Sorts the selection by distance to `target_pos`
    pub fn sort_nearest(&mut self, target_pos: Vec2) {
        self.points.sort_by(|a, b| {
            a.pos
                .distance(target_pos)
                .partial_cmp(&b.pos.distance(target_pos))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
    }

    /// Discards all points in the selection further than `distance` from `target_pos`
    pub fn filter_near(&mut self, target_pos: Vec2, distance: f32) {
        self.points
            .retain(|SelectPos { pos, reference: _ }| pos.distance(target_pos) < distance)
    }

    /// Discards all points outside the rectangle
    pub fn filter_within(&mut self, xmin: f32, ymin: f32, xmax: f32, ymax: f32) {
        self.points.retain(|SelectPos { pos, reference: _ }| {
            pos.x >= xmin && pos.x <= xmax && pos.y >= ymin && pos.y <= ymax
        })
    }

    /// Filters the points in the selection according to the specified mode:
    ///
    /// - If `prefer_control == true`, discard base nodes if there are any control nodes in the selection
    /// - If `prefer_control == false`, discard control nodes if there are any base nodes or non-bezier points in the selection
    pub fn filter_bezier(&mut self, prefer_control: bool) {
        let mut has_control = false;
        let mut has_node = false;
        let mut has_other = false;
        for pt in &self.points {
            match pt.reference {
                SelectPosRef::Bezier {
                    comp: _,
                    seg: _,
                    point,
                } => {
                    if point == 2 {
                        has_node = true;
                    } else {
                        has_control = true;
                    }
                }
                _ => has_other = true,
            }
        }
        let has_both = (has_node || has_other) && has_control;
        let keep_control = !has_both || prefer_control;
        let keep_node = !has_both || !prefer_control;
        self.points
            .retain(|SelectPos { pos: _, reference }| match reference {
                SelectPosRef::Bezier {
                    comp: _,
                    seg: _,
                    point,
                } => (keep_control && *point < 2) || (keep_node && *point == 2),
                _ => keep_node,
            })
    }

    /// Draws the selection (circles at every point) in the given `color`
    pub fn draw(&self, painter: &egui::Painter, color: ColorSpec, theme: &CharEditTheme) {
        for pos in &self.points {
            match pos.reference {
                SelectPosRef::Bezier {
                    comp: _,
                    seg: _,
                    point: 2,
                }
                | SelectPosRef::Path { comp: _, seg: _ } => {
                    theme
                        .path_node_major
                        .draw_selection(painter, pos.pos.to_egui(), color)
                }
                SelectPosRef::Bezier {
                    comp: _,
                    seg: _,
                    point: _,
                } => theme
                    .path_node_handle
                    .draw_selection(painter, pos.pos.to_egui(), color),
                SelectPosRef::Reference(_) => {
                    theme
                        .reference_pos
                        .draw_selection(painter, pos.pos.to_egui(), color)
                }
                SelectPosRef::Container(_) => {
                    theme
                        .container_pos
                        .draw_selection(painter, pos.pos.to_egui(), color)
                }
                SelectPosRef::Next(_) => {
                    theme
                        .nextpos
                        .draw_selection(painter, pos.pos.to_egui(), color)
                }
            }
        }
    }

    /// Draws anchor positions for every point in the selection where applicable
    pub fn draw_anchors(
        &self,
        painter: &egui::Painter,
        preview: &CharPreview,
        theme: &CharEditTheme,
    ) {
        for pos in &self.points {
            preview.draw_anchor(painter, &pos.reference, theme);
        }
    }

    /// Gets the component id of the selected object, if applicable
    pub fn comp_id(&self, num_components: usize) -> Option<SelComponent> {
        let comp = self.points.first()?;
        match comp.reference {
            SelectPosRef::Container(idx)
            | SelectPosRef::Reference(idx)
            | SelectPosRef::Path { comp: idx, seg: _ }
            | SelectPosRef::Bezier {
                comp: idx,
                seg: _,
                point: _,
            } => Some(SelComponent::Component(idx)),
            SelectPosRef::Next(idx) => Some(SelComponent::Next(idx - num_components)),
        }
    }

    /// Moves the selection by the given `amount` in the character coordinate space.
    pub fn move_by(
        &mut self,
        preview: &mut CharPreview,
        amount: Vec2,
        bezier_move: &BezierMoveMode,
    ) {
        for pos in &self.points {
            preview.move_pos(pos, amount, bezier_move)
        }
    }

    /// Moves all points in the selection to the given position in the character coordinate space.
    pub fn move_to(&mut self, preview: &mut CharPreview, new_pos: Vec2) {
        for pos in &self.points {
            preview.move_pos_to(pos, new_pos)
        }
    }

    /// Merges two selections
    pub fn merge(&mut self, other: Selection) {
        let mut filtered = other
            .points
            .into_iter()
            .filter(|pt| !self.contains(pt))
            .collect();
        self.points.append(&mut filtered);
    }
}

/// An position within a selection
#[derive(Debug, Clone)]
pub struct SelectPos {
    /// The resolved screen space position
    pub(super) pos: Vec2,
    /// Index reference to the selected points
    pub(super) reference: SelectPosRef,
}

impl PartialEq for SelectPos {
    fn eq(&self, other: &Self) -> bool {
        self.reference.eq(&other.reference)
    }
}

impl SelectPos {
    /// Creates a selection position referring to a component
    pub fn reference(pos: Vec2, idx: usize) -> Self {
        Self {
            pos,
            reference: SelectPosRef::Reference(idx),
        }
    }
    /// Creates a selection position referring to a component
    pub fn container(pos: Vec2, idx: usize) -> Self {
        Self {
            pos,
            reference: SelectPosRef::Container(idx),
        }
    }

    /// Creates a selection position referring to a path node
    pub fn path(pos: Vec2, cidx: usize, sidx: usize) -> Self {
        Self {
            pos,
            reference: SelectPosRef::Path {
                comp: cidx,
                seg: sidx,
            },
        }
    }

    /// Creates a selection position referring to a bezier node
    pub fn bezier(pos: Vec2, cidx: usize, sidx: usize, pidx: usize) -> Self {
        Self {
            pos,
            reference: SelectPosRef::Bezier {
                comp: cidx,
                seg: sidx,
                point: pidx,
            },
        }
    }

    /// Creates a selection position referring to a next character position
    pub fn next(pos: Vec2, idx: usize) -> Self {
        Self {
            pos,
            reference: SelectPosRef::Next(idx),
        }
    }

    /// Updates the position to follow any changes to `char_preview`. If there is no matching point in the preview, `false` is returned
    fn update(&mut self, char_preview: &CharPreview) -> bool {
        if let Some(new_pos) = match self.reference {
            SelectPosRef::Bezier { comp, seg, point } => {
                char_preview.get_path_pos(comp, seg, point)
            }
            SelectPosRef::Path { comp, seg } => char_preview.get_path_pos(comp, seg, 0),
            SelectPosRef::Reference(idx) => char_preview.get_comp_pos(idx),
            SelectPosRef::Container(idx) => char_preview.get_comp_pos(idx),
            SelectPosRef::Next(idx) => char_preview.get_next_pos(idx),
        } {
            self.pos = new_pos;
            true
        } else {
            false
        }
    }
}

/// The source object reference in a selected position
#[derive(Debug, Clone, PartialEq)]
pub enum SelectPosRef {
    /// A selected component
    Reference(usize),
    Container(usize),
    /// A selected path node
    Path {
        comp: usize,
        seg: usize,
    },
    /// A selected bezier node
    Bezier {
        comp: usize,
        seg: usize,
        point: usize,
    },
    /// A selected next character position
    Next(usize),
}
