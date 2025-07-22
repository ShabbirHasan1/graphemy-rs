use std::collections::HashMap;

use crate::windows::char_editor::theme::CharEditTheme;

use super::{
    BezierMoveMode, CharComponent, CharComponentSpec, CharPosition, CharStructure, GlamToEgui,
    PathSegment, SelectPos, SelectPosRef,
};
use glam::f32::{Affine2, Vec2};
use graphemy::{
    character::{BoundingBox, ResolverStateRef},
    expression::position::SubCharCounts,
};

/// A newtype to allow using a hashmap of dummy subchar counts as [SubCharCounts]
pub struct SubCharCounter(HashMap<String, usize>);

impl SubCharCounts for SubCharCounter {
    fn get(&self, key: &String) -> Option<usize> {
        self.0.get(key).map(|count| *count)
    }
}

impl From<&CharStructure> for SubCharCounter {
    fn from(value: &CharStructure) -> Self {
        Self(
            value
                .components
                .iter()
                .map(|comp| match &comp.comp.dummy() {
                    Some(dummy) => (comp.tag.to_string(), dummy.num_contained),
                    None => (comp.tag.to_string(), 0),
                })
                .collect(),
        )
    }
}

/// A dummy struct to allow completely ignoring subchar counts for use while adding/drawing components
pub struct IgnoreSubChars;

impl SubCharCounts for IgnoreSubChars {
    fn get(&self, _key: &String) -> Option<usize> {
        Some(0)
    }
}

/// A character preview is a representation of the character structure for the editor and includes all resolved positions to avoid
/// having to recompute coordinate transforms.
///
/// Each component within the preview holds mutable references to the positions of its source, allowing the modification of their positions
#[derive(Debug)]
pub(super) struct CharPreview<'a> {
    pub components: Vec<ComponentPreview<'a>>,
}

impl<'a> CharPreview<'a> {
    /// Generates a preview from a [CharStructure]
    pub fn from_char(
        structure: &'a mut CharStructure,
        transform: &Affine2,
        resolver: &ResolverStateRef,
    ) -> Self {
        let sub_counts = SubCharCounter::from(&*structure);
        let components_pre = structure
            .components
            .iter_mut()
            .map(|comp| ComponentPreview::from_comp(comp, transform, resolver, &sub_counts));
        let next = structure
            .next
            .iter_mut()
            .map(|next| ComponentPreview::from_next(&mut next.0, transform, resolver, &sub_counts));
        let components = components_pre.chain(next).collect();
        Self { components }
    }

    /// Generates a preview from a single component, used when placing components
    pub fn from_comp(
        component: &'a mut CharComponentSpec,
        transform: &Affine2,
        resolver: &ResolverStateRef,
        sub_counts: &impl SubCharCounts,
    ) -> Self {
        Self {
            components: vec![ComponentPreview::from_comp(
                component, transform, resolver, sub_counts,
            )],
        }
    }

    /// Generates a preview from path segments, used when drawing paths
    pub fn from_path(
        path: &'a mut Vec<PathSegment>,
        transform: &Affine2,
        resolver: &ResolverStateRef,
        sub_counts: &impl SubCharCounts,
    ) -> Self {
        Self {
            components: vec![ComponentPreview::Path(path_preview(
                path, transform, resolver, sub_counts,
            ))],
        }
    }

    /// generates a preview from a next character position, used when placing next character positions
    pub fn from_next(
        pos: &'a mut CharPosition,
        transform: &Affine2,
        resolver: &ResolverStateRef,
        sub_counts: &impl SubCharCounts,
    ) -> Self {
        Self {
            components: vec![ComponentPreview::from_next(
                pos, transform, resolver, sub_counts,
            )],
        }
    }

    /// Draws the preview
    pub fn draw(&self, painter: &egui::Painter, theme: &CharEditTheme) {
        for comp in &self.components {
            comp.draw(painter, theme);
        }
    }

    /// Draws the anchor positions of any components which have non-origin anchors
    pub fn draw_anchor(
        &self,
        painter: &egui::Painter,
        reference: &SelectPosRef,
        theme: &CharEditTheme,
    ) {
        match reference {
            SelectPosRef::Reference(idx)
            | SelectPosRef::Container(idx)
            | SelectPosRef::Next(idx) => {
                if let Some(c) = self.components.get(*idx) {
                    c.draw_anchor(painter);
                }
            }
            SelectPosRef::Path { comp, seg } => {
                if let Some(ComponentPreview::Path(segs)) = self.components.get(*comp) {
                    if let Some(s) = segs.get(*seg) {
                        s.draw_anchor(painter, 0, theme);
                    }
                }
            }
            SelectPosRef::Bezier { comp, seg, point } => {
                if let Some(ComponentPreview::Path(segs)) = self.components.get(*comp) {
                    if let Some(s) = segs.get(*seg) {
                        s.draw_anchor(painter, *point, theme);
                    }
                }
            }
        }
    }

    /// Gets the resolved position of the component at the given index
    pub fn get_comp_pos(&self, idx: usize) -> Option<Vec2> {
        match self.components.get(idx) {
            Some(ComponentPreview::Container(ppos, _, _))
            | Some(ComponentPreview::Reference(ppos, _, _)) => Some(ppos.resolved_pos),
            _ => None,
        }
    }

    /// Gets a resolved position on a path
    pub fn get_path_pos(&self, cidx: usize, sidx: usize, pidx: usize) -> Option<Vec2> {
        match self.components.get(cidx) {
            Some(ComponentPreview::Path(segs)) => segs.get(sidx).and_then(|seg| seg.get_pos(pidx)),
            _ => None,
        }
    }

    /// Gets the resolved next character position at the given index
    pub fn get_next_pos(&self, idx: usize) -> Option<Vec2> {
        match self.components.get(idx) {
            Some(ComponentPreview::Next(ppos)) => Some(ppos.resolved_pos),
            _ => None,
        }
    }

    /// Moves the underlying position of a point in this preview, selected by `pos`, by the given `increment`.
    /// This is used when dragging selections.
    pub fn move_pos(&mut self, pos: &SelectPos, increment: Vec2, bezier_move: &BezierMoveMode) {
        match pos.reference {
            SelectPosRef::Reference(idx) | SelectPosRef::Container(idx) => {
                match self.components.get_mut(idx) {
                    Some(ComponentPreview::Container(ppos, _, _))
                    | Some(ComponentPreview::Reference(ppos, _, _)) => {
                        ppos.source.offset += increment;
                    }
                    _ => {}
                }
            }
            SelectPosRef::Next(idx) => {
                if let Some(ComponentPreview::Next(ppos)) = self.components.get_mut(idx) {
                    ppos.source.offset += increment;
                }
            }
            SelectPosRef::Path { comp, seg } => match self.components.get_mut(comp) {
                Some(ComponentPreview::Path(segs)) => {
                    match segs.get_mut(seg) {
                        Some(PathSegPreview::Line(ppos)) | Some(PathSegPreview::Move(ppos)) => {
                            ppos.source.offset += increment;
                        }
                        _ => {}
                    }
                    match segs.get_mut(seg + 1) {
                        Some(PathSegPreview::Bezier([ppos, _, _])) => {
                            if let BezierMoveMode::MoveControl = bezier_move {
                                ppos.source.offset += increment;
                            }
                        }
                        _ => {}
                    }
                }
                _ => {}
            },
            SelectPosRef::Bezier { comp, seg, point } => {
                if let Some(ComponentPreview::Path(segs)) = self.components.get_mut(comp) {
                    if let Some(PathSegPreview::Bezier(ppos)) = segs.get_mut(seg) {
                        ppos[point].source.offset += increment;
                        match bezier_move {
                            BezierMoveMode::MoveControl if point == 2 => {
                                ppos[1].source.offset += increment;
                                if let Some(PathSegPreview::Bezier(ppos_next)) =
                                    segs.get_mut(seg + 1)
                                {
                                    ppos_next[0].source.offset += increment;
                                }
                            }
                            BezierMoveMode::MoveOpposite if point == 1 => {
                                let vector = ppos[1].source.offset - ppos[2].source.offset;
                                let intended_pos = ppos[2].source.offset - vector;
                                if let Some(PathSegPreview::Bezier(ppos_next)) =
                                    segs.get_mut(seg + 1)
                                {
                                    ppos_next[0].source.offset = intended_pos;
                                }
                            }
                            BezierMoveMode::MoveOpposite if point == 0 => {
                                let cur_pos = ppos[0].source.offset;
                                if let Some(PathSegPreview::Bezier(ppos_prev)) =
                                    segs.get_mut(seg - 1)
                                {
                                    let vector = cur_pos - ppos_prev[2].source.offset;
                                    let intended_pos = ppos_prev[2].source.offset - vector;
                                    ppos_prev[1].source.offset = intended_pos;
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
    }

    /// Moves the underlying position of a component in this preview selected by `pos` to the given `new_pos`.
    /// Used when placing components. Note that this won't work with positions with a non-origin anchor.
    pub fn move_pos_to(&mut self, pos: &SelectPos, new_pos: Vec2) {
        match pos.reference {
            SelectPosRef::Container(idx) | SelectPosRef::Reference(idx) => {
                match self.components.get_mut(idx) {
                    Some(ComponentPreview::Container(ppos, _, _))
                    | Some(ComponentPreview::Reference(ppos, _, _)) => {
                        ppos.source.offset = new_pos;
                    }
                    _ => {}
                }
            }
            SelectPosRef::Path { comp, seg } => {
                if let Some(ComponentPreview::Path(segs)) = self.components.get_mut(comp) {
                    match segs.get_mut(seg) {
                        Some(PathSegPreview::Line(ppos)) | Some(PathSegPreview::Move(ppos)) => {
                            ppos.source.offset = new_pos;
                        }
                        _ => {}
                    }
                }
            }
            SelectPosRef::Bezier { comp, seg, point } => {
                if let Some(ComponentPreview::Path(segs)) = self.components.get_mut(comp) {
                    if let Some(PathSegPreview::Bezier(ppos)) = segs.get_mut(seg) {
                        ppos[point].source.offset = new_pos;
                    }
                }
            }
            SelectPosRef::Next(idx) => {
                if let Some(ComponentPreview::Next(ppos)) = self.components.get_mut(idx) {
                    ppos.source.offset = new_pos;
                }
            }
        }
    }
}

/// Common data for positions within a preview
#[derive(Debug)]
pub struct PreviewPosition<'a> {
    /// The resolved position to display in the editor
    pub resolved_pos: Vec2,
    /// The underlying source data
    source: &'a mut CharPosition,
    /// The resolved anchor position, if the anchor is something other than the character origin
    pub anchor: Option<Vec2>,
}

/// The preview of a character component
#[derive(Debug)]
pub(super) enum ComponentPreview<'a> {
    Reference(PreviewPosition<'a>, Option<BoundingBox>, &'a str),
    Container(PreviewPosition<'a>, Option<BoundingBox>, &'a str),
    Path(Vec<PathSegPreview<'a>>),
    Next(PreviewPosition<'a>),
}

impl<'a> ComponentPreview<'a> {
    /// Creates a preview from a component
    fn from_comp(
        comp: &'a mut CharComponentSpec,
        transform: &Affine2,
        resolver: &ResolverStateRef,
        sub_counts: &impl SubCharCounts,
    ) -> Self {
        let resolved_pos = comp
            .pos
            .resolve(transform, resolver, sub_counts, false)
            .unwrap_or_default();
        let anchor = if !comp.pos.anchor.is_origin() {
            Some(
                comp.pos
                    .resolve(transform, resolver, sub_counts, true)
                    .unwrap_or_default(),
            )
        } else {
            None
        };
        let bb = comp.comp.dummy().as_ref().map(|dummy| {
            let offset = if let Some(bba) = &comp.comp.bb_anchor() {
                bba.pos(&dummy.bb, Vec2::ZERO)
            } else {
                Vec2::ZERO
            };
            let comp_pos = comp
                .pos
                .resolve(&Affine2::IDENTITY, resolver, sub_counts, false)
                .unwrap_or_default();
            dummy.bb.transform(
                &(*transform
                    * Affine2::from_translation(-offset)
                    * Affine2::from_translation(comp_pos)),
            )
        });
        match comp.comp {
            CharComponent::Reference {
                bb_anchor: _,
                dummy: _,
                rel_bb: _,
            } => Self::Reference(
                PreviewPosition {
                    resolved_pos,
                    source: &mut comp.pos,
                    anchor,
                },
                bb,
                &comp.tag,
            ),
            CharComponent::Container {
                layout: _,
                bb_anchor: _,
                dummy: _,
                rel_bb: _,
            } => Self::Container(
                PreviewPosition {
                    resolved_pos,
                    source: &mut comp.pos,
                    anchor,
                },
                bb,
                &comp.tag,
            ),
            CharComponent::Path {
                ref mut segments,
                fill: _,
                stroke: _,
            } => Self::Path(path_preview(segments, transform, resolver, sub_counts)),
        }
    }

    /// Creates a preview from a next character position
    fn from_next(
        next: &'a mut CharPosition,
        transform: &Affine2,
        resolver: &ResolverStateRef,
        sub_counts: &impl SubCharCounts,
    ) -> Self {
        let resolved_pos = next
            .resolve(transform, resolver, sub_counts, false)
            .unwrap_or_default();
        let anchor = if !next.anchor.is_origin() {
            Some(
                next.resolve(transform, resolver, sub_counts, true)
                    .unwrap_or_default(),
            )
        } else {
            None
        };
        Self::Next(PreviewPosition {
            resolved_pos,
            source: next,
            anchor,
        })
    }

    /// Draws the component preview
    fn draw(&self, painter: &egui::Painter, theme: &CharEditTheme) {
        match self {
            Self::Reference(ppos, bb, name) => {
                if let Some(bb) = bb {
                    painter.rect_stroke(
                        egui::Rect::from_min_max(
                            egui::Pos2::new(bb.left, bb.top),
                            egui::Pos2::new(bb.right, bb.bottom),
                        ),
                        egui::CornerRadius::ZERO,
                        theme.reference_outline,
                        egui::StrokeKind::Middle,
                    );
                    painter.text(
                        egui::Pos2::new(bb.left + 5.0, bb.bottom + 5.0),
                        egui::Align2::LEFT_TOP,
                        name,
                        egui::FontId::monospace(15.0),
                        theme.reference_outline.color.into(),
                    );
                }
                theme
                    .reference_pos
                    .draw(painter, ppos.resolved_pos.to_egui());
            }
            Self::Container(ppos, bb, name) => {
                if let Some(bb) = bb {
                    painter.rect_stroke(
                        egui::Rect::from_min_max(
                            egui::Pos2::new(bb.left, bb.top),
                            egui::Pos2::new(bb.right, bb.bottom),
                        ),
                        egui::CornerRadius::ZERO,
                        theme.container_outline,
                        egui::StrokeKind::Middle,
                    );
                    painter.text(
                        egui::Pos2::new(bb.left + 5.0, bb.bottom + 5.0),
                        egui::Align2::LEFT_TOP,
                        name,
                        egui::FontId::monospace(15.0),
                        theme.container_outline.color.into(),
                    );
                }
                theme
                    .container_pos
                    .draw(painter, ppos.resolved_pos.to_egui());
            }
            Self::Path(segs) => {
                let mut cur_pos = Vec2::ZERO;
                for seg in segs {
                    cur_pos = seg.draw(painter, cur_pos, theme);
                }
            }
            Self::Next(ppos) => {
                painter.circle_filled(ppos.resolved_pos.to_egui(), 5.0, egui::Color32::BLUE);
            }
        }
    }

    /// Draws the anchors of the component preview where applicable
    pub fn draw_anchor(&self, painter: &egui::Painter) {
        match self {
            Self::Reference(ppos, _, _) | Self::Container(ppos, _, _) | Self::Next(ppos) => {
                if let Some(anchor) = ppos.anchor {
                    painter.line_segment(
                        [anchor.to_egui(), ppos.resolved_pos.to_egui()],
                        egui::Stroke::new(1.0, egui::Color32::GRAY),
                    );
                    painter.circle_filled(anchor.to_egui(), 3.0, egui::Color32::WHITE);
                }
            }
            _ => {}
        }
    }
}

/// The preview of a path segment
#[derive(Debug)]
pub(super) enum PathSegPreview<'a> {
    Move(PreviewPosition<'a>),
    Line(PreviewPosition<'a>),
    Bezier([PreviewPosition<'a>; 3]),
    Close(Vec2),
}

impl<'a> PathSegPreview<'a> {
    /// Creates a preview from a path segment
    fn from_seg(
        seg: &'a mut PathSegment,
        transform: &Affine2,
        resolver: &ResolverStateRef,
        sub_counts: &impl SubCharCounts,
        comp_first: Vec2,
    ) -> Self {
        match seg {
            PathSegment::Move(pos) => {
                let resolved_pos = pos.resolve(transform, resolver, sub_counts, false).unwrap();
                let anchor = if !pos.anchor.is_origin() {
                    Some(pos.resolve(transform, resolver, sub_counts, true).unwrap())
                } else {
                    None
                };
                Self::Move(PreviewPosition {
                    resolved_pos,
                    source: pos,
                    anchor,
                })
            }
            PathSegment::Line(pos) => {
                let resolved_pos = pos.resolve(transform, resolver, sub_counts, false).unwrap();
                let anchor = if !pos.anchor.is_origin() {
                    Some(pos.resolve(transform, resolver, sub_counts, true).unwrap())
                } else {
                    None
                };
                Self::Line(PreviewPosition {
                    resolved_pos,
                    source: pos,
                    anchor,
                })
            }
            PathSegment::Bezier(pos) => {
                let mut res_iter = pos.iter_mut().map(|p| {
                    let resolved_pos = p.resolve(transform, resolver, sub_counts, false).unwrap();
                    let anchor = if !p.anchor.is_origin() {
                        Some(p.resolve(transform, resolver, sub_counts, true).unwrap())
                    } else {
                        None
                    };
                    PreviewPosition {
                        resolved_pos,
                        source: p,
                        anchor,
                    }
                });
                Self::Bezier([
                    res_iter.next().unwrap(),
                    res_iter.next().unwrap(),
                    res_iter.next().unwrap(),
                ])
            }
            PathSegment::Close => Self::Close(comp_first),
        }
    }

    /// Draws the path segment preview
    fn draw(&self, painter: &egui::Painter, prev_pos: Vec2, theme: &CharEditTheme) -> Vec2 {
        match self {
            Self::Move(ppos) => {
                theme
                    .path_node_major
                    .draw(painter, ppos.resolved_pos.to_egui());
                ppos.resolved_pos
            }
            Self::Line(ppos) => {
                theme
                    .path_node_major
                    .draw(painter, ppos.resolved_pos.to_egui());
                painter.line_segment(
                    [prev_pos.to_egui(), ppos.resolved_pos.to_egui()],
                    theme.path_major,
                );
                ppos.resolved_pos
            }
            Self::Bezier(ppos) => {
                for pos in ppos[0..2].iter() {
                    theme
                        .path_node_handle
                        .draw(painter, pos.resolved_pos.to_egui());
                }
                theme
                    .path_node_major
                    .draw(painter, ppos[2].resolved_pos.to_egui());
                painter.line_segment(
                    [prev_pos.to_egui(), ppos[0].resolved_pos.to_egui()],
                    theme.path_handle,
                );
                painter.line_segment(
                    [
                        ppos[1].resolved_pos.to_egui(),
                        ppos[2].resolved_pos.to_egui(),
                    ],
                    theme.path_handle,
                );
                painter.add(egui::Shape::CubicBezier(egui::epaint::CubicBezierShape {
                    points: [
                        prev_pos.to_egui(),
                        ppos[0].resolved_pos.to_egui(),
                        ppos[1].resolved_pos.to_egui(),
                        ppos[2].resolved_pos.to_egui(),
                    ],
                    closed: false,
                    fill: egui::Color32::TRANSPARENT,
                    stroke: egui::Stroke::from(theme.path_major).into(),
                }));
                ppos[2].resolved_pos
            }
            Self::Close(pos) => {
                painter.line_segment([prev_pos.to_egui(), pos.to_egui()], theme.path_major);
                *pos
            }
        }
    }

    /// Draws the anchors of all positions within the path segment where applicable
    fn draw_anchor(&self, painter: &egui::Painter, bezier_idx: usize, theme: &CharEditTheme) {
        match self {
            Self::Line(ppos) | Self::Move(ppos) => {
                if let Some(anchor) = ppos.anchor {
                    painter.line_segment(
                        [anchor.to_egui(), ppos.resolved_pos.to_egui()],
                        theme.anchor_line,
                    );
                    theme.anchor_node.draw(painter, anchor.to_egui());
                }
            }
            Self::Bezier(ppos) => {
                if bezier_idx != 2 {
                    return;
                }
                if let Some(anchor) = ppos[bezier_idx].anchor {
                    painter.line_segment(
                        [anchor.to_egui(), ppos[bezier_idx].resolved_pos.to_egui()],
                        theme.anchor_line,
                    );
                    theme.anchor_node.draw(painter, anchor.to_egui());
                }
            }
            Self::Close(_) => {}
        }
    }

    /// Gets a resolved position within the path segment. `pidx` is the point within the segment for beziers and ignored otherwise.
    fn get_pos(&self, pidx: usize) -> Option<Vec2> {
        match self {
            Self::Line(ppos) | Self::Move(ppos) => {
                if pidx == 0 {
                    Some(ppos.resolved_pos)
                } else {
                    None
                }
            }
            Self::Bezier(ppos) => ppos.get(pidx).map(|p| p.resolved_pos),
            Self::Close(_) => None,
        }
    }
}

/// Generates a path preview from a vector of path segments
fn path_preview<'a>(
    path: &'a mut Vec<PathSegment>,
    transform: &Affine2,
    resolver: &ResolverStateRef,
    sub_counts: &impl SubCharCounts,
) -> Vec<PathSegPreview<'a>> {
    let components = PathSegment::to_components(path);
    let segs = components.into_iter().flat_map(|comp| {
        let first = comp
            .first()
            .map(|c| {
                c.last_pos()
                    .map(|pos| {
                        pos.resolve(transform, resolver, sub_counts, false)
                            .unwrap_or_default()
                    })
                    .unwrap_or_default()
            })
            .unwrap_or_default();
        comp.into_iter()
            .map(move |seg| PathSegPreview::from_seg(seg, transform, resolver, sub_counts, first))
    });
    segs.collect()
}
