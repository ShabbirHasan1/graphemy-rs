use glam::{Affine2, Vec2};
use graphemy::character::{CharPosition, CharPositionAnchor, CharStructure, ResolverStateRef};

use super::preview::IgnoreSubChars;

#[derive(Debug, Clone, Copy, Default)]
pub(super) enum AnchorSelector {
    #[default]
    Origin,
    Parent(bool, bool),
    SiblingPos(usize),
    SiblingBb(usize, bool, bool),
}

impl AnchorSelector {
    pub fn advance(&mut self, num_comp: usize) {
        *self = match self {
            Self::Origin => Self::Parent(true, true),
            Self::Parent(_, _) if num_comp > 0 => Self::SiblingPos(0),
            Self::Parent(_, _) => Self::Origin,
            Self::SiblingPos(n) => Self::SiblingBb(*n, true, true),
            Self::SiblingBb(n, _, _) if *n < (num_comp - 1) => Self::SiblingPos(*n + 1),
            Self::SiblingBb(_, _, _) => Self::Origin,
        }
    }

    pub fn advance_dir_mode(&mut self) {
        *self = match self {
            Self::Parent(true, true) => Self::Parent(true, false),
            Self::Parent(true, false) => Self::Parent(false, true),
            Self::Parent(false, true) => Self::Parent(true, true),
            Self::SiblingBb(n, true, true) => Self::SiblingBb(*n, true, false),
            Self::SiblingBb(n, true, false) => Self::SiblingBb(*n, false, true),
            Self::SiblingBb(n, false, true) => Self::SiblingBb(*n, true, true),
            _ => *self,
        }
    }

    pub fn generate(
        &self,
        pos: &Vec2,
        structure: &CharStructure,
        resolver: &ResolverStateRef,
    ) -> CharPosition {
        match self {
            Self::Origin => CharPosition {
                offset: *pos,
                anchor: CharPositionAnchor::Origin,
            },
            Self::Parent(horz, vert) => {
                let anchor = resolver.bb.unwrap().relative_pos(*pos, *horz, *vert);
                let anchor_pos = CharPosition {
                    offset: Vec2::ZERO,
                    anchor: CharPositionAnchor::BoundingBox(anchor.clone()),
                }
                .resolve(&Affine2::IDENTITY, resolver, &IgnoreSubChars, false)
                .unwrap_or_default();
                let offset = pos - anchor_pos;
                CharPosition {
                    offset,
                    anchor: CharPositionAnchor::BoundingBox(anchor),
                }
            }
            Self::SiblingPos(idx) => {
                let comp = structure.components.get(*idx).unwrap();
                let name = &comp.tag;
                let base_pos = comp
                    .pos
                    .resolve(&Affine2::IDENTITY, resolver, &IgnoreSubChars, false)
                    .unwrap();
                let offset = pos - base_pos;
                CharPosition {
                    offset,
                    anchor: CharPositionAnchor::Sibling {
                        tag: name.clone(),
                        anchor: Box::new(CharPositionAnchor::Origin),
                    },
                }
            }
            Self::SiblingBb(idx, horz, vert) => {
                let name = &structure.components.get(*idx).unwrap().tag;
                let bb = resolver
                    .components
                    .get(&structure.components.get(*idx).unwrap().tag)
                    .unwrap()
                    .1
                    .clone();
                let anchor = bb.relative_pos(*pos, *horz, *vert);
                let anchor_pos = CharPosition {
                    offset: Vec2::ZERO,
                    anchor: CharPositionAnchor::Sibling {
                        tag: name.clone(),
                        anchor: Box::new(CharPositionAnchor::BoundingBox(anchor.clone())),
                    },
                }
                .resolve(&Affine2::IDENTITY, resolver, &IgnoreSubChars, false)
                .unwrap_or_default();
                let offset = pos - anchor_pos;
                CharPosition {
                    offset,
                    anchor: CharPositionAnchor::Sibling {
                        tag: name.clone(),
                        anchor: Box::new(CharPositionAnchor::BoundingBox(anchor.clone())),
                    },
                }
            }
        }
    }

    pub fn label(&self, structure: &CharStructure) -> String {
        match self {
            Self::Origin => "character origin".to_string(),
            Self::Parent(horz, vert) => format!(
                "parent bounding box ({})",
                [
                    if *horz { Some("h") } else { None },
                    if *vert { Some("v") } else { None }
                ]
                .iter()
                .filter_map(|s| *s)
                .collect::<Vec<_>>()
                .join("/")
            ),
            Self::SiblingPos(idx) => {
                let name = &structure.components.get(*idx).unwrap().tag;
                format!("sibling position ({name})")
            }
            Self::SiblingBb(idx, horz, vert) => {
                let name = &structure.components.get(*idx).unwrap().tag;
                format!(
                    "sibling bounding box ({name}, {})",
                    [
                        if *horz { Some("h") } else { None },
                        if *vert { Some("v") } else { None }
                    ]
                    .iter()
                    .filter_map(|s| *s)
                    .collect::<Vec<_>>()
                    .join("/")
                )
            }
        }
    }
}
