use glam::Vec2;

pub mod condition;
pub mod position;

#[derive(Debug, Clone, Copy)]
/// enum for coordinate directions
pub enum CoordDirection {
    X,
    Y,
}

impl CoordDirection {
    /// returns the appropriate component of the given vector
    fn of(&self, val: Vec2) -> f32 {
        match self {
            Self::X => val.x,
            Self::Y => val.y,
        }
    }
}

impl From<char> for CoordDirection {
    fn from(value: char) -> Self {
        if value == 'y' {
            Self::Y
        } else {
            Self::X
        }
    }
}
