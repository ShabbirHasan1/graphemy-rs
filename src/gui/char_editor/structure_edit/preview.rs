use resvg::usvg;

use super::{
    BezierMoveMode, CharComponent, CharComponentSpec, CharPosition, CharStructure,
    PartiallyResolvedChar, PathSegment, SelectPos, SelectPosRef,
};

pub(super) struct CharPreview<'a> {
    pub components: Vec<ComponentPreview<'a>>,
}

impl<'a> CharPreview<'a> {
    pub fn from_char(
        structure: &'a mut CharStructure,
        transform: &usvg::Transform,
        partially_resolved: &PartiallyResolvedChar,
    ) -> Self {
        let components_pre = structure
            .components
            .iter_mut()
            .map(|comp| ComponentPreview::from_comp(comp, transform, partially_resolved));
        let next = structure
            .next
            .iter_mut()
            .map(|next| ComponentPreview::from_next(&mut next.0, transform, partially_resolved));
        let components = components_pre.chain(next).collect();
        Self { components }
    }

    pub fn from_comp(
        component: &'a mut CharComponentSpec,
        transform: &usvg::Transform,
        partially_resolved: &PartiallyResolvedChar,
    ) -> Self {
        Self {
            components: vec![ComponentPreview::from_comp(
                component,
                transform,
                partially_resolved,
            )],
        }
    }

    pub fn from_path(
        path: &'a mut Vec<PathSegment>,
        transform: &usvg::Transform,
        partially_resolved: &PartiallyResolvedChar,
    ) -> Self {
        Self {
            components: vec![ComponentPreview::Path(
                path.iter_mut()
                    .map(|seg| PathSegPreview::from_seg(seg, transform, partially_resolved))
                    .collect(),
            )],
        }
    }

    pub fn from_next(
        pos: &'a mut CharPosition,
        transform: &usvg::Transform,
        partially_resolved: &PartiallyResolvedChar,
    ) -> Self {
        Self {
            components: vec![ComponentPreview::from_next(
                pos,
                transform,
                partially_resolved,
            )],
        }
    }

    pub fn draw(&self, painter: &egui::Painter) {
        for comp in &self.components {
            comp.draw(painter);
        }
    }

    pub fn get_comp_pos(&self, idx: usize) -> Option<(f32, f32)> {
        match self.components.get(idx) {
            Some(ComponentPreview::Container {
                resolved_pos,
                source: _,
            })
            | Some(ComponentPreview::Reference {
                resolved_pos,
                source: _,
            }) => Some(*resolved_pos),
            _ => None,
        }
    }

    pub fn get_path_pos(&self, cidx: usize, sidx: usize, pidx: usize) -> Option<(f32, f32)> {
        match self.components.get(cidx) {
            Some(ComponentPreview::Path(segs)) => {
                segs.get(sidx).map(|seg| seg.get_pos(pidx)).flatten()
            }
            _ => None,
        }
    }

    pub fn get_next_pos(&self, idx: usize) -> Option<(f32, f32)> {
        match self.components.get(idx) {
            Some(ComponentPreview::Next {
                resolved_pos,
                source: _,
            }) => Some(*resolved_pos),
            _ => None,
        }
    }

    pub fn move_pos(
        &mut self,
        pos: &SelectPos,
        increment: (f32, f32),
        bezier_move: &BezierMoveMode,
    ) {
        match pos.reference {
            SelectPosRef::Component(idx) => match self.components.get_mut(idx) {
                Some(ComponentPreview::Container {
                    resolved_pos: _,
                    source,
                })
                | Some(ComponentPreview::Reference {
                    resolved_pos: _,
                    source,
                }) => {
                    source.pos.x += increment.0;
                    source.pos.y += increment.1;
                }
                _ => {}
            },
            SelectPosRef::Next(idx) => {
                if let Some(ComponentPreview::Next {
                    resolved_pos: _,
                    source,
                }) = self.components.get_mut(idx)
                {
                    source.x += increment.0;
                    source.y += increment.1;
                }
            }
            SelectPosRef::Path { comp, seg } => match self.components.get_mut(comp) {
                Some(ComponentPreview::Path(segs)) => match segs.get_mut(seg) {
                    Some(PathSegPreview::Line {
                        resolved_pos: _,
                        source,
                    })
                    | Some(PathSegPreview::Move {
                        resolved_pos: _,
                        source,
                    }) => {
                        source.x += increment.0;
                        source.y += increment.1;
                    }
                    _ => {}
                },
                _ => {}
            },
            SelectPosRef::Bezier { comp, seg, point } => {
                if let Some(ComponentPreview::Path(segs)) = self.components.get_mut(comp) {
                    if let Some(PathSegPreview::Bezier {
                        resolved_pos: _,
                        source,
                    }) = segs.get_mut(seg)
                    {
                        source[point].x += increment.0;
                        source[point].y += increment.1;
                        match bezier_move {
                            BezierMoveMode::MoveControl if point == 2 => {
                                source[1].x += increment.0;
                                source[1].y += increment.1;
                                if let Some(PathSegPreview::Bezier {
                                    resolved_pos: _,
                                    source: next,
                                }) = segs.get_mut(seg + 1)
                                {
                                    next[0].x += increment.0;
                                    next[0].y += increment.1;
                                }
                            }
                            BezierMoveMode::MoveOpposite if point == 1 => {
                                let vector = (source[1].x - source[2].x, source[1].y - source[2].y);
                                let intended_pos = (source[2].x - vector.0, source[2].y - vector.1);
                                if let Some(PathSegPreview::Bezier {
                                    resolved_pos: _,
                                    source: next,
                                }) = segs.get_mut(seg + 1)
                                {
                                    next[0].x = intended_pos.0;
                                    next[0].y = intended_pos.1;
                                }
                            }
                            BezierMoveMode::MoveOpposite if point == 0 => {
                                let cur_pos = (source[0].x, source[0].y);
                                if let Some(PathSegPreview::Bezier {
                                    resolved_pos: _,
                                    source: prev,
                                }) = segs.get_mut(seg - 1)
                                {
                                    let vector = (cur_pos.0 - prev[2].x, cur_pos.1 - prev[2].y);
                                    let intended_pos = (prev[2].x - vector.0, prev[2].y - vector.1);
                                    prev[1].x = intended_pos.0;
                                    prev[1].y = intended_pos.1;
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
    }

    pub fn move_pos_to(&mut self, pos: &SelectPos, new_pos: (f32, f32)) {
        match pos.reference {
            SelectPosRef::Component(idx) => match self.components.get_mut(idx) {
                Some(ComponentPreview::Container {
                    resolved_pos: _,
                    source,
                })
                | Some(ComponentPreview::Reference {
                    resolved_pos: _,
                    source,
                }) => {
                    source.pos.x = new_pos.0;
                    source.pos.y = new_pos.1;
                }
                _ => {}
            },
            SelectPosRef::Path { comp, seg } => {
                if let Some(ComponentPreview::Path(segs)) = self.components.get_mut(comp) {
                    match segs.get_mut(seg) {
                        Some(PathSegPreview::Line {
                            resolved_pos: _,
                            source,
                        })
                        | Some(PathSegPreview::Move {
                            resolved_pos: _,
                            source,
                        }) => {
                            source.x = new_pos.0;
                            source.y = new_pos.1;
                        }
                        _ => {}
                    }
                }
            }
            SelectPosRef::Bezier { comp, seg, point } => {
                if let Some(ComponentPreview::Path(segs)) = self.components.get_mut(comp) {
                    if let Some(PathSegPreview::Bezier {
                        resolved_pos: _,
                        source,
                    }) = segs.get_mut(seg)
                    {
                        source[point].x = new_pos.0;
                        source[point].y = new_pos.1;
                    }
                }
            }
            SelectPosRef::Next(idx) => {
                if let Some(ComponentPreview::Next {
                    resolved_pos: _,
                    source,
                }) = self.components.get_mut(idx)
                {
                    source.x = new_pos.0;
                    source.y = new_pos.1;
                }
            }
        }
    }
}

pub(super) enum ComponentPreview<'a> {
    Reference {
        resolved_pos: (f32, f32),
        source: &'a mut CharComponentSpec,
    },
    Container {
        resolved_pos: (f32, f32),
        source: &'a mut CharComponentSpec,
    },
    Path(Vec<PathSegPreview<'a>>),
    Next {
        resolved_pos: (f32, f32),
        source: &'a mut CharPosition,
    },
}

impl<'a> ComponentPreview<'a> {
    fn from_comp(
        comp: &'a mut CharComponentSpec,
        transform: &usvg::Transform,
        partially_resolved: &PartiallyResolvedChar,
    ) -> Self {
        let resolved_pos = comp.pos.resolve(&transform, &partially_resolved).unwrap();
        match comp.comp {
            CharComponent::Reference => Self::Reference {
                resolved_pos,
                source: comp,
            },
            CharComponent::Container(_) => Self::Container {
                resolved_pos,
                source: comp,
            },
            CharComponent::Path {
                ref mut segments,
                fill: _,
                stroke: _,
            } => Self::Path(
                segments
                    .iter_mut()
                    .map(|seg| PathSegPreview::from_seg(seg, transform, partially_resolved))
                    .collect(),
            ),
        }
    }

    fn from_next(
        next: &'a mut CharPosition,
        transform: &usvg::Transform,
        partially_resolved: &PartiallyResolvedChar,
    ) -> Self {
        let resolved_pos = next.resolve(&transform, &partially_resolved).unwrap();
        Self::Next {
            resolved_pos,
            source: next,
        }
    }

    fn draw(&self, painter: &egui::Painter) {
        match self {
            Self::Reference {
                resolved_pos,
                source: _,
            } => {
                painter.circle_filled(resolved_pos.into(), 5.0, egui::Color32::GREEN);
            }
            Self::Container {
                resolved_pos,
                source: _,
            } => {
                painter.circle_filled(resolved_pos.into(), 5.0, egui::Color32::RED);
            }
            Self::Path(segs) => {
                let mut cur_pos = (0.0, 0.0);
                for seg in segs {
                    cur_pos = seg.draw(painter, cur_pos);
                }
            }
            Self::Next {
                resolved_pos,
                source: _,
            } => {
                painter.circle_filled(resolved_pos.into(), 5.0, egui::Color32::BLUE);
            }
        }
    }
}

pub(super) enum PathSegPreview<'a> {
    Move {
        resolved_pos: (f32, f32),
        source: &'a mut CharPosition,
    },
    Line {
        resolved_pos: (f32, f32),
        source: &'a mut CharPosition,
    },
    Bezier {
        resolved_pos: [(f32, f32); 3],
        source: &'a mut [CharPosition; 3],
    },
}

impl<'a> PathSegPreview<'a> {
    fn from_seg(
        seg: &'a mut PathSegment,
        transform: &usvg::Transform,
        partially_resolved: &PartiallyResolvedChar,
    ) -> Self {
        match seg {
            PathSegment::Move(pos) => {
                let resolved_pos = pos.resolve(&transform, partially_resolved).unwrap();
                Self::Move {
                    resolved_pos,
                    source: pos,
                }
            }
            PathSegment::Line(pos) => {
                let resolved_pos = pos.resolve(&transform, partially_resolved).unwrap();
                Self::Line {
                    resolved_pos,
                    source: pos,
                }
            }
            PathSegment::Bezier(pos) => {
                let mut resolved_iter = pos
                    .iter()
                    .map(|p| p.resolve(&transform, partially_resolved).unwrap());
                let resolved_pos = [
                    resolved_iter.next().unwrap(),
                    resolved_iter.next().unwrap(),
                    resolved_iter.next().unwrap(),
                ];
                Self::Bezier {
                    resolved_pos,
                    source: pos,
                }
            }
        }
    }

    fn draw(&self, painter: &egui::Painter, prev_pos: (f32, f32)) -> (f32, f32) {
        match self {
            Self::Move {
                resolved_pos,
                source: _,
            } => {
                painter.circle_stroke(
                    resolved_pos.into(),
                    5.0,
                    egui::Stroke::new(2.0, egui::Color32::WHITE),
                );
                *resolved_pos
            }
            Self::Line {
                resolved_pos,
                source: _,
            } => {
                painter.circle_stroke(
                    resolved_pos.into(),
                    5.0,
                    egui::Stroke::new(2.0, egui::Color32::WHITE),
                );
                painter.line_segment(
                    [prev_pos.into(), resolved_pos.into()],
                    egui::Stroke::new(2.0, egui::Color32::WHITE),
                );
                *resolved_pos
            }
            Self::Bezier {
                resolved_pos,
                source: _,
            } => {
                for pos in resolved_pos[0..2].iter() {
                    painter.circle_filled(pos.into(), 4.0, egui::Color32::GRAY);
                }
                painter.circle_stroke(
                    resolved_pos[2].into(),
                    5.0,
                    egui::Stroke::new(2.0, egui::Color32::WHITE),
                );
                painter.line_segment(
                    [prev_pos.into(), resolved_pos[0].into()],
                    egui::Stroke::new(1.0, egui::Color32::GRAY),
                );
                painter.line_segment(
                    [resolved_pos[1].into(), resolved_pos[2].into()],
                    egui::Stroke::new(1.0, egui::Color32::GRAY),
                );
                painter.add(egui::Shape::CubicBezier(egui::epaint::CubicBezierShape {
                    points: [
                        prev_pos.into(),
                        resolved_pos[0].into(),
                        resolved_pos[1].into(),
                        resolved_pos[2].into(),
                    ],
                    closed: false,
                    fill: egui::Color32::TRANSPARENT,
                    stroke: egui::Stroke::new(2.0, egui::Color32::WHITE),
                }));
                resolved_pos[2]
            }
        }
    }

    fn get_pos(&self, pidx: usize) -> Option<(f32, f32)> {
        match self {
            Self::Line {
                resolved_pos,
                source: _,
            }
            | Self::Move {
                resolved_pos,
                source: _,
            } => {
                if pidx == 0 {
                    Some(*resolved_pos)
                } else {
                    None
                }
            }
            Self::Bezier {
                resolved_pos,
                source: _,
            } => resolved_pos.get(pidx).map(|p| *p),
        }
    }
}
