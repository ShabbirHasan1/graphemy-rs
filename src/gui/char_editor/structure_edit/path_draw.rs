use super::{CharPosition, CharPreview, PartiallyResolvedChar, PathSegment};

enum PathDrawState {
    Place,
    Clicked((f32, f32)),
    ExtendBezier((f32, f32)),
    Done,
}

pub(super) struct PathDraw {
    state: PathDrawState,
    path: Vec<PathSegment>,
}

impl PathDraw {
    pub fn new() -> Self {
        Self {
            state: PathDrawState::Place,
            path: vec![PathSegment::Move(CharPosition::new((0.0, 0.0)))],
        }
    }

    pub fn show(
        &mut self,
        painter: &egui::Painter,
        transform: &resvg::usvg::Transform,
        partially_resolved: &PartiallyResolvedChar,
        response: &egui::Response,
        position: (f32, f32),
    ) {
        let path_len = self.path.len();
        let prev_pos = if path_len >= 2 {
            if let Some(pos) = self.path.get(path_len - 2).map(|seg| seg.last_pos()) {
                (pos.x, pos.y)
            } else {
                (0.0, 0.0)
            }
        } else {
            (0.0, 0.0)
        };

        let preview = CharPreview::from_path(&mut self.path, transform, partially_resolved);
        preview.draw(painter);
        match self.state {
            PathDrawState::Place => {
                let last_pos = self.path.get_mut(path_len - 1).unwrap().last_pos_mut();
                last_pos.x = position.0;
                last_pos.y = position.1;
                if let Some(PathSegment::Bezier([_, pos, _])) = self.path.get_mut(path_len - 1) {
                    pos.x = position.0;
                    pos.y = position.1;
                }
                if response.is_pointer_button_down_on() {
                    self.state = PathDrawState::Clicked(position)
                }
            }
            PathDrawState::Clicked(pos) => {
                if response.drag_started_by(egui::PointerButton::Primary)
                    || response.drag_started_by(egui::PointerButton::Secondary)
                {
                    self.path.get_mut(path_len - 1).map(|seg| {
                        if let PathSegment::Line(_) = seg {
                            seg.to_bezier(prev_pos)
                        }
                    });
                    self.state = PathDrawState::ExtendBezier(pos)
                } else if !response.is_pointer_button_down_on() {
                    if response.clicked_by(egui::PointerButton::Secondary) {
                        self.state = PathDrawState::Done
                    } else {
                        self.path
                            .push(PathSegment::Line(CharPosition::new(position)));
                        self.state = PathDrawState::Place
                    }
                }
            }
            PathDrawState::ExtendBezier(node_pos) => {
                let node_vec = egui::vec2(node_pos.0, node_pos.1);
                let vector = node_vec - egui::vec2(position.0, position.1);
                let opposite_pos = node_vec + vector;

                if let Some(PathSegment::Bezier([_, pos, _])) = self.path.get_mut(path_len - 1) {
                    pos.x = opposite_pos.x;
                    pos.y = opposite_pos.y;
                }
                if !response.is_pointer_button_down_on() {
                    if response.drag_stopped_by(egui::PointerButton::Secondary) {
                        self.state = PathDrawState::Done
                    } else {
                        let new_seg = PathSegment::Bezier([
                            CharPosition::new(position),
                            CharPosition::new(position),
                            CharPosition::new(position),
                        ]);
                        self.path.push(new_seg);
                        self.state = PathDrawState::Place
                    }
                }
            }
            PathDrawState::Done => {}
        }
    }

    pub fn is_done(&self) -> bool {
        match self.state {
            PathDrawState::Done => true,
            _ => false,
        }
    }

    pub fn finalize(&mut self) -> Vec<PathSegment> {
        self.path.drain(..).collect()
    }
}
