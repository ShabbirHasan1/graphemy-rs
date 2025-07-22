use glam::{Affine2, Vec2};
use graphemy::{
    character::{
        CharComponent, CharComponentSpec, CharCondition, CharPosition, CharStructure, PathSegment,
        PosResolveError, ResolverStateRef,
    },
    expression::position::SubCharCounts,
};
use serde::{Deserialize, Serialize};

use crate::windows::char_editor::SelComponent;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) enum CopyComponent {
    Reference(String, Vec2),
    Container(String, Vec2),
    Path(String, Vec<CopyPathSeg>, bool, Option<String>),
    Next(Vec2, Vec<CharCondition>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) enum CopyPathSeg {
    Move(Vec2),
    Line(Vec2),
    Bezier([Vec2; 3]),
    Close,
}

impl CopyComponent {
    pub fn new(
        comp: SelComponent,
        char: &CharStructure,
        counts: &impl SubCharCounts,
    ) -> Result<Self, PosResolveError> {
        let resolver = char.get_default_resolver()?;
        let num_components = char.components.len();
        match comp {
            SelComponent::Component(comp_id) => {
                let comp = char.components.get(comp_id).ok_or_else(|| Vec::new())?;
                match &comp.comp {
                    CharComponent::Container {
                        layout: _,
                        bb_anchor: _,
                        dummy: _,
                        rel_bb: _,
                    } => Ok(Self::Container(
                        comp.tag.clone(),
                        comp.pos
                            .resolve(&Affine2::IDENTITY, &resolver.as_ref(), counts, false)?,
                    )),
                    CharComponent::Reference {
                        bb_anchor: _,
                        dummy: _,
                        rel_bb: _,
                    } => Ok(Self::Reference(
                        comp.tag.clone(),
                        comp.pos
                            .resolve(&Affine2::IDENTITY, &resolver.as_ref(), counts, false)?,
                    )),
                    CharComponent::Path {
                        segments,
                        fill,
                        stroke,
                    } => Ok(Self::Path(
                        comp.tag.clone(),
                        segments
                            .iter()
                            .map(|seg| CopyPathSeg::new(seg, &resolver.as_ref(), counts))
                            .collect::<Result<_, _>>()?,
                        *fill,
                        stroke.clone(),
                    )),
                }
            }
            SelComponent::Next(next_id) => {
                let actual_id = next_id - num_components;
                let (pos, cond) = char.next.get(actual_id).ok_or_else(|| Vec::new())?;
                Ok(Self::Next(
                    pos.resolve(&Affine2::IDENTITY, &resolver.as_ref(), counts, false)?,
                    cond.clone(),
                ))
            }
        }
    }

    pub fn restore_as_comp(&self, offset: &Vec2) -> Option<CharComponentSpec> {
        match self {
            Self::Reference(tag, pos) => {
                let mut comp = CharComponentSpec::new_ref(format!("{tag} copy"));
                comp.pos = make_pos(pos, offset);
                Some(comp)
            }
            Self::Container(tag, pos) => {
                let mut comp = CharComponentSpec::new_container(
                    format!("{tag} copy"),
                    graphemy::character::CharContainerLayout::Auto,
                );
                comp.pos = make_pos(pos, offset);
                Some(comp)
            }
            Self::Path(tag, segs, fill, stroke) => {
                let comp = CharComponentSpec::new(
                    format!("{tag} copy"),
                    CharComponent::Path {
                        segments: segs.iter().map(|seg| seg.restore_at(offset)).collect(),
                        fill: *fill,
                        stroke: stroke.clone(),
                    },
                );
                Some(comp)
            }
            Self::Next(_, _) => None,
        }
    }

    pub fn restore_as_next(&self, offset: &Vec2) -> Option<(CharPosition, Vec<CharCondition>)> {
        match self {
            Self::Next(pos, cond) => Some((make_pos(pos, offset), cond.clone())),
            _ => None,
        }
    }

    pub fn first_pos(&self) -> Vec2 {
        match self {
            Self::Container(_, pos) => pos.clone(),
            Self::Reference(_, pos) => pos.clone(),
            Self::Path(_, segs, _, _) => segs
                .first()
                .map(|seg| seg.first_pos())
                .unwrap_or(Vec2::ZERO),
            Self::Next(pos, _) => pos.clone(),
        }
    }
}

impl CopyPathSeg {
    fn new(
        seg: &PathSegment,
        resolver: &ResolverStateRef,
        counts: &impl SubCharCounts,
    ) -> Result<Self, PosResolveError> {
        match seg {
            PathSegment::Move(pos) => Ok(Self::Move(pos.resolve(
                &Affine2::IDENTITY,
                resolver,
                counts,
                false,
            )?)),
            PathSegment::Line(pos) => Ok(Self::Line(pos.resolve(
                &Affine2::IDENTITY,
                resolver,
                counts,
                false,
            )?)),
            PathSegment::Bezier(positions) => Ok(Self::Bezier([
                positions[0].resolve(&Affine2::IDENTITY, resolver, counts, false)?,
                positions[1].resolve(&Affine2::IDENTITY, resolver, counts, false)?,
                positions[2].resolve(&Affine2::IDENTITY, resolver, counts, false)?,
            ])),
            PathSegment::Close => Ok(Self::Close),
        }
    }

    fn restore_at(&self, offset: &Vec2) -> PathSegment {
        match self {
            Self::Move(pos) => PathSegment::Move(make_pos(pos, offset)),
            Self::Line(pos) => PathSegment::Line(make_pos(pos, offset)),
            Self::Bezier(positions) => PathSegment::Bezier([
                make_pos(&positions[0], offset),
                make_pos(&positions[1], offset),
                make_pos(&positions[2], offset),
            ]),
            Self::Close => PathSegment::Close,
        }
    }

    fn first_pos(&self) -> Vec2 {
        match self {
            Self::Line(pos) | Self::Move(pos) | Self::Bezier([pos, _, _]) => pos.clone(),
            _ => Vec2::ZERO,
        }
    }
}

fn make_pos(pos: &Vec2, offset: &Vec2) -> CharPosition {
    CharPosition {
        offset: pos + offset,
        anchor: graphemy::character::CharPositionAnchor::Origin,
    }
}
