use serde::{Deserialize, Serialize};

use crate::{expression::position::SubCharCounts, settings::WritingDirection};

use super::*;

/// A segment of a path
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PathSegment {
    /// Moves the drawing cursor without drawing a line
    Move(CharPosition),
    /// Draws a line from the drawing cursor to the given position
    Line(CharPosition),
    /// Draws a cubic bezier spline segment using the given points starting from the drawing cursor position
    Bezier([CharPosition; 3]),
    /// Closes the current path component
    Close,
}

impl PathSegment {
    /// Returns the bounding box of the path segment.
    pub fn get_bb(
        &self,
        transform: &Affine2,
        resolver_state: &ResolverStateRef,
        components: &impl SubCharCounts,
    ) -> Result<BoundingBox, PosResolveError> {
        match self {
            PathSegment::Line(pos) | PathSegment::Move(pos) => {
                let resolved = pos.resolve(transform, resolver_state, components, false)?;
                Ok(BoundingBox::from(resolved))
            }
            PathSegment::Bezier(positions) => {
                let resolved = positions
                    .iter()
                    .map(|p| p.resolve(transform, resolver_state, components, false))
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(resolved
                    .iter()
                    .map(|p| BoundingBox::from(*p))
                    .fold(BoundingBox::NOTHING, |a, b| a.max(&b)))
            }
            PathSegment::Close => Ok(BoundingBox::NOTHING),
        }
    }

    /// Returns the last position of the segment, i.e. the position of the drawing cursor after drawing the segment
    pub fn last_pos(&self) -> Option<&CharPosition> {
        match self {
            PathSegment::Line(pos) | PathSegment::Move(pos) => Some(pos),
            PathSegment::Bezier([_, _, pos]) => Some(pos),
            PathSegment::Close => None,
        }
    }

    /// Returns a mutable reference to the last position of the segment, i.e. the position of the drawing cursor after drawing the segment
    pub fn last_pos_mut(&mut self) -> Option<&mut CharPosition> {
        match self {
            PathSegment::Line(pos) | PathSegment::Move(pos) => Some(pos),
            PathSegment::Bezier([_, _, pos]) => Some(pos),
            PathSegment::Close => None,
        }
    }

    /// Returns true if the segment is a normal segment, i.e. not a move or close segment
    pub fn is_normal(&self) -> bool {
        match self {
            Self::Bezier(_) | Self::Line(_) => true,
            Self::Move(_) | Self::Close => false,
        }
    }

    /// Returns true if the segment is a [PathSegment::Move] segment
    pub fn is_move(&self) -> bool {
        matches!(self, Self::Move(_))
    }

    /// Returns true if the segment is a [PathSegment::Close] segment
    pub fn is_close(&self) -> bool {
        matches!(self, Self::Close)
    }

    /// Converts the segment to a bezier segment
    pub fn to_bezier(&mut self, prev_pos: CharPosition) {
        match self {
            PathSegment::Line(pos) | PathSegment::Move(pos) => {
                *self = PathSegment::Bezier([prev_pos, pos.clone(), pos.clone()])
            }
            PathSegment::Bezier(_) => {}
            PathSegment::Close => {}
        }
    }

    /// Converts the segment to a bezier segment
    pub fn to_line(&mut self) {
        match self {
            PathSegment::Bezier([_, _, pos]) | PathSegment::Move(pos) => {
                *self = PathSegment::Line(pos.clone())
            }
            PathSegment::Line(_) => {}
            PathSegment::Close => {}
        }
    }

    /// Splits a path into its components, creating a new sublist after every [PathSegment::Close] segment.
    pub fn to_components(path: &mut Vec<Self>) -> Vec<Vec<&mut Self>> {
        let mut out_vec = Vec::new();
        let mut comp_vec = Vec::new();
        for seg in path {
            match seg {
                s @ PathSegment::Close => {
                    comp_vec.push(s);
                    out_vec.push(comp_vec);
                    comp_vec = Vec::new();
                }
                s => {
                    comp_vec.push(s);
                }
            }
        }
        out_vec.push(comp_vec);
        out_vec
    }

    /// Compiles any position expressions within the path segment
    pub fn compile_expressions(&mut self) {
        match self {
            Self::Bezier([p1, p2, p3]) => {
                p1.compile_expressions();
                p2.compile_expressions();
                p3.compile_expressions();
            }
            Self::Line(p) => p.compile_expressions(),
            Self::Move(p) => p.compile_expressions(),
            _ => {}
        }
    }
}

/// Merges paths, removing the first node of the second segment if it is a move node and matches the last position of the first segment
pub fn merge_paths(first: &mut Vec<PathSegment>, second: Vec<PathSegment>) {
    let first_endpoint = first.last().and_then(|seg| {
        if seg.is_normal() {
            seg.last_pos().cloned()
        } else {
            None
        }
    });
    let second_startpoint = second.first().and_then(|seg| {
        if seg.is_move() {
            seg.last_pos().cloned()
        } else {
            None
        }
    });
    let mut second_it = second.into_iter();
    if let (Some(endpoint), Some(startpoint)) = (first_endpoint, second_startpoint) {
        if endpoint == startpoint {
            second_it.next();
        }
    }
    first.extend(second_it);
}

/// Available layouts for character containers
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CharContainerLayout {
    /// Automatic layout, runs the typesetter for the contents and uses the output as-is
    Auto,
    /// Runs the typesetter limited to the preview bounding box
    Limit,
    /// Scales the typeset result to fit inside the component's preview bounding box
    Scale,
    /// Stretches the typeset result to exactly fit the component's preview bounding box
    Stretch,
    /// Evenly arranges bounding boxes and typesets sub-characters with preset bounding boxes
    Arrange(WritingDirection, f32),
}

/// Character components represent the individual nodes of the character drawing tree, with paths being leaf nodes and other components
/// having further children.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CharComponent {
    /// A path to be drawn
    Path {
        segments: Vec<PathSegment>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        fill: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stroke: Option<String>,
    },
    /// A container which may contain multiple sub-characters
    Container {
        layout: CharContainerLayout,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bb_anchor: Option<BoundingBoxAnchor>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dummy: Option<DummyComponent>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rel_bb: Option<RelativeBoundingBox>,
    },
    /// A reference which may contain one sub-character
    Reference {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bb_anchor: Option<BoundingBoxAnchor>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dummy: Option<DummyComponent>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rel_bb: Option<RelativeBoundingBox>,
    },
}

impl CharComponent {
    pub fn bb_anchor(&self) -> &Option<BoundingBoxAnchor> {
        match &self {
            CharComponent::Container {
                layout: _,
                bb_anchor,
                dummy: _,
                rel_bb: _,
            }
            | CharComponent::Reference {
                bb_anchor,
                dummy: _,
                rel_bb: _,
            } => bb_anchor,
            _ => &None,
        }
    }

    pub fn dummy(&self) -> &Option<DummyComponent> {
        match &self {
            CharComponent::Container {
                layout: _,
                bb_anchor: _,
                dummy,
                rel_bb: _,
            }
            | CharComponent::Reference {
                bb_anchor: _,
                dummy,
                rel_bb: _,
            } => dummy,
            _ => &None,
        }
    }

    pub fn rel_bb(&self) -> &Option<RelativeBoundingBox> {
        match &self {
            CharComponent::Container {
                layout: _,
                bb_anchor: _,
                dummy: _,
                rel_bb,
            }
            | CharComponent::Reference {
                bb_anchor: _,
                dummy: _,
                rel_bb,
            } => rel_bb,
            _ => &None,
        }
    }
}

/// Character components with position and name
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharComponentSpec {
    pub comp: CharComponent,
    pub pos: CharPosition,
    pub tag: String,
}

impl CharComponentSpec {
    /// Creates a new component specification wrapping the given component at the origin
    pub fn new(tag: String, comp: CharComponent) -> Self {
        CharComponentSpec {
            comp,
            pos: CharPosition::new(Vec2::ZERO),
            tag,
        }
    }

    /// Creates a new path from a vector of segments
    pub fn new_path(tag: String, segs: Vec<PathSegment>) -> Self {
        Self::new(
            tag,
            CharComponent::Path {
                segments: segs,
                fill: false,
                stroke: Some("default".to_string()),
            },
        )
    }

    /// Creates a new container component at the origin
    pub fn new_container(tag: String, layout: CharContainerLayout) -> Self {
        Self::new(
            tag,
            CharComponent::Container {
                layout,
                bb_anchor: None,
                dummy: None,
                rel_bb: None,
            },
        )
    }

    /// Creates a new reference component at the origin
    pub fn new_ref(tag: String) -> Self {
        Self::new(
            tag,
            CharComponent::Reference {
                bb_anchor: None,
                dummy: None,
                rel_bb: None,
            },
        )
    }

    /// Returns `true` for [CharComponent::Reference] and [CharComponent::Reference], and `false` for other components.
    pub fn has_inner(&self) -> bool {
        match &self.comp {
            CharComponent::Path {
                segments: _,
                fill: _,
                stroke: _,
            } => false,
            CharComponent::Container {
                layout: _,
                bb_anchor: _,
                dummy: _,
                rel_bb: _,
            } => true,
            CharComponent::Reference {
                bb_anchor: _,
                dummy: _,
                rel_bb: _,
            } => true,
        }
    }

    /// Returns `true` for [CharComponent::Path]. Currently this is the invers of [Self::has_inner], however this may change in the future.
    pub fn is_path(&self) -> bool {
        matches!(
            self.comp,
            CharComponent::Path {
                segments: _,
                fill: _,
                stroke: _
            }
        )
    }

    /// Gets the component's bounding box, either for editor display when `realization` is `None` or for typesetting otherwise.
    pub fn get_bb(
        &self,
        resolver_state: &ResolverStateRef,
        realization: Option<&SubCharacter>,
        components: &impl SubCharCounts,
    ) -> Result<(Affine2, BoundingBox), PosResolveError> {
        let resolved_pos =
            self.pos
                .resolve(&Affine2::IDENTITY, resolver_state, components, false)?;
        let self_tf = Affine2::from_translation(resolved_pos);
        let bb = match &self.comp {
            CharComponent::Path {
                segments,
                fill: _,
                stroke: _,
            } => {
                let bb = ResolvedPath::resolve(
                    segments,
                    &Affine2::IDENTITY,
                    resolver_state,
                    components,
                )?;
                Result::<_, PosResolveError>::Ok(bb.tight_bounding_box())
            }
            CharComponent::Reference {
                bb_anchor: _,
                dummy: _,
                rel_bb: _,
            } => match realization {
                None | Some(SubCharacter::Empty) => Ok(BoundingBox::default()),
                Some(SubCharacter::Single(ch)) => Ok(ch.get_bb().clone()),
                Some(SubCharacter::Container(_, _)) => unreachable!(),
                Some(SubCharacter::Dummy(dc)) => Ok(dc.bb.clone()),
            },
            CharComponent::Container {
                layout: _,
                bb_anchor: _,
                dummy: _,
                rel_bb: _,
            } => match realization {
                None | Some(SubCharacter::Empty) => Ok(BoundingBox::default()),
                Some(SubCharacter::Single(ch)) => Ok(ch.get_bb().clone()),
                Some(SubCharacter::Container(_, Some(bb))) => Ok(bb.clone()),
                Some(SubCharacter::Container(chars, _)) => {
                    let bbs = chars
                        .iter()
                        .map(|(ch, tf)| Ok(ch.get_bb().transform(tf)))
                        .collect::<Result<Vec<_>, PosResolveError>>()?;
                    let bb = bbs.iter().fold(BoundingBox::default(), |a, b| a.max(b));
                    Ok(bb)
                }
                Some(SubCharacter::Dummy(dc)) => Ok(dc.bb.clone()),
            },
        }?;
        let tf = if let Some(bb_anchor) = self.comp.bb_anchor() {
            let offset = bb_anchor.pos(&bb, Vec2::ZERO);
            self_tf * Affine2::from_translation(-offset)
        } else {
            self_tf
        };
        Ok((tf, bb))
    }

    /// Compiles any position expressions in the component position and path segments if it is a path
    pub fn compile_expressions(&mut self) {
        self.pos.compile_expressions();
        if let CharComponent::Path {
            segments,
            fill: _,
            stroke: _,
        } = &mut self.comp
        {
            for seg in segments {
                seg.compile_expressions();
            }
        }
    }
}
