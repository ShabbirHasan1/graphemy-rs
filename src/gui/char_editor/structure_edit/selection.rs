use crate::gui::char_editor::SelComponent;

use super::{BezierMoveMode, CharPreview, ComponentPreview, PathSegPreview};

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
    pub fn empty() -> Self {
        Self { points: Vec::new() }
    }

    pub fn from_char(char_preview: &CharPreview) -> Self {
        let points = char_preview
            .components
            .iter()
            .enumerate()
            .flat_map(|(idx, comp)| Self::from_comp(comp, idx).points)
            .collect();
        Self { points }
    }

    pub fn from_comp(component: &ComponentPreview, idx: usize) -> Self {
        match component {
            ComponentPreview::Reference {
                resolved_pos,
                source: _,
            }
            | ComponentPreview::Container {
                resolved_pos,
                source: _,
            } => Self {
                points: vec![SelectPos::comp(*resolved_pos, idx)],
            },
            ComponentPreview::Next {
                resolved_pos,
                source: _,
            } => Self {
                points: vec![SelectPos::next(*resolved_pos, idx)],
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

    fn from_path_seg(seg: &PathSegPreview, cidx: usize, sidx: usize) -> Self {
        match seg {
            PathSegPreview::Move {
                resolved_pos,
                source: _,
            }
            | PathSegPreview::Line {
                resolved_pos,
                source: _,
            } => Self {
                points: vec![SelectPos::path(*resolved_pos, cidx, sidx)],
            },
            PathSegPreview::Bezier {
                resolved_pos,
                source: _,
            } => Self {
                points: vec![
                    SelectPos::bezier(resolved_pos[0], cidx, sidx, 0),
                    SelectPos::bezier(resolved_pos[1], cidx, sidx, 1),
                    SelectPos::bezier(resolved_pos[2], cidx, sidx, 2),
                ],
            },
        }
    }

    pub fn size(&self) -> usize {
        self.points.len()
    }

    pub fn update(&mut self, char_preview: &CharPreview) {
        self.points.retain_mut(|sel| sel.update(char_preview))
    }

    pub fn clear(&mut self) {
        self.points.clear()
    }

    pub fn contains(&mut self, pos: &SelectPos) -> bool {
        self.points.contains(&pos)
    }

    pub fn keep_nearest(&mut self, target_pos: (f32, f32)) {
        self.sort_nearest(target_pos);
        self.points.truncate(1);
    }

    pub fn sort_nearest(&mut self, target_pos: (f32, f32)) {
        self.points.sort_by(
            |SelectPos {
                 pos: a,
                 reference: _,
             },
             SelectPos {
                 pos: b,
                 reference: _,
             }| {
                egui::pos2(a.0, a.1)
                    .distance(target_pos.into())
                    .partial_cmp(&egui::pos2(b.0, b.1).distance(target_pos.into()))
                    .unwrap_or(std::cmp::Ordering::Greater)
            },
        )
    }

    pub fn filter_near(&mut self, target_pos: (f32, f32), distance: f32) {
        self.points.retain(|SelectPos { pos, reference: _ }| {
            egui::pos2(pos.0, pos.1).distance(target_pos.into()) < distance
        })
    }

    pub fn filter_within(&mut self, xmin: f32, ymin: f32, xmax: f32, ymax: f32) {
        self.points.retain(|SelectPos { pos, reference: _ }| {
            pos.0 >= xmin && pos.0 <= xmax && pos.1 >= ymin && pos.1 <= ymax
        })
    }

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

    pub fn draw(&self, painter: &egui::Painter, color: egui::Color32) {
        for pos in &self.points {
            painter.circle_stroke(pos.pos.into(), 6.0, egui::Stroke::new(2.0, color));
        }
    }

    pub fn comp_id(&self, num_components: usize) -> Option<SelComponent> {
        let comp = self.points.first()?;
        match comp.reference {
            SelectPosRef::Component(idx)
            | SelectPosRef::Path { comp: idx, seg: _ }
            | SelectPosRef::Bezier {
                comp: idx,
                seg: _,
                point: _,
            } => Some(SelComponent::Component(idx)),
            SelectPosRef::Next(idx) => Some(SelComponent::Next(idx - num_components)),
        }
    }

    pub fn move_by(
        &mut self,
        preview: &mut CharPreview,
        amount: (f32, f32),
        bezier_move: &BezierMoveMode,
    ) {
        for pos in &self.points {
            preview.move_pos(&pos, amount, bezier_move)
        }
    }

    pub fn move_to(&mut self, preview: &mut CharPreview, new_pos: (f32, f32)) {
        for pos in &self.points {
            preview.move_pos_to(&pos, new_pos)
        }
    }

    pub fn merge(&mut self, other: Selection) {
        let mut filtered = other
            .points
            .into_iter()
            .filter(|pt| !self.contains(pt))
            .collect();
        self.points.append(&mut filtered);
    }
}

#[derive(Debug, Clone)]
pub struct SelectPos {
    pub(super) pos: (f32, f32),
    pub(super) reference: SelectPosRef,
}

impl PartialEq for SelectPos {
    fn eq(&self, other: &Self) -> bool {
        self.reference.eq(&other.reference)
    }
}

impl SelectPos {
    pub fn comp(pos: (f32, f32), idx: usize) -> Self {
        Self {
            pos,
            reference: SelectPosRef::Component(idx),
        }
    }

    pub fn path(pos: (f32, f32), cidx: usize, sidx: usize) -> Self {
        Self {
            pos,
            reference: SelectPosRef::Path {
                comp: cidx,
                seg: sidx,
            },
        }
    }

    pub fn bezier(pos: (f32, f32), cidx: usize, sidx: usize, pidx: usize) -> Self {
        Self {
            pos,
            reference: SelectPosRef::Bezier {
                comp: cidx,
                seg: sidx,
                point: pidx,
            },
        }
    }

    pub fn next(pos: (f32, f32), idx: usize) -> Self {
        Self {
            pos,
            reference: SelectPosRef::Next(idx),
        }
    }

    fn update(&mut self, char_preview: &CharPreview) -> bool {
        if let Some(new_pos) = match self.reference {
            SelectPosRef::Bezier { comp, seg, point } => {
                char_preview.get_path_pos(comp, seg, point)
            }
            SelectPosRef::Path { comp, seg } => char_preview.get_path_pos(comp, seg, 0),
            SelectPosRef::Component(idx) => char_preview.get_comp_pos(idx),
            SelectPosRef::Next(idx) => char_preview.get_next_pos(idx),
        } {
            self.pos = new_pos;
            true
        } else {
            false
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum SelectPosRef {
    Component(usize),
    Path {
        comp: usize,
        seg: usize,
    },
    Bezier {
        comp: usize,
        seg: usize,
        point: usize,
    },
    Next(usize),
}
