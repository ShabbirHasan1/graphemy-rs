use super::*;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CharCondition {
    TopLevel,
    ContainerName(String),
    ContainerPos(i32),
    ContainerDepth(u32),
}

impl CharCondition {
    pub fn check(&self, context: &CharContext) -> bool {
        match self {
            Self::TopLevel => context.container_name.is_none(),
            Self::ContainerName(name) => {
                if let Some(ref actual) = context.container_name {
                    name == actual
                } else {
                    false
                }
            }
            Self::ContainerDepth(depth) => *depth == context.container_depth,
            Self::ContainerPos(pos) => {
                if *pos >= 0 {
                    *pos == context.container_pos as i32
                } else {
                    *pos == context.container_pos as i32 - context.container_size as i32
                }
            }
        }
    }
}
