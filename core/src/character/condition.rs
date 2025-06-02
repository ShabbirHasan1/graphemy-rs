use crate::expression::condition::ExpressionCondition;

use super::*;

use serde::{Deserialize, Serialize};

/// Character conditions allow conditional selection of variants within a character
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CharCondition {
    /// Passes if the character is at the top level of the character structure hierarchy. Equivalent to `ContainerDepth(0)`.
    TopLevel,
    /// Passes if the name of the container or reference the character is being instantiated in matches the contained value.
    ContainerName(String),
    /// Passes if the character is being instantiated at the given position within a container or reference.
    ///
    /// Negative values represent indices counting from the end of the container.
    ContainerPos(i32),
    /// Passes if the character is being instantiated at the given depth within the character hierarchy.
    ContainerDepth(u32),
    /// An arbitrary expression accessing the entire character context
    Expression(ExpressionCondition),
}

impl CharCondition {
    /// Checks if the condition passes in the given context.
    pub fn check(&self, context: &CharContext) -> bool {
        match self {
            Self::TopLevel => context.container_name().is_none(),
            Self::ContainerName(name) => {
                if let Some(ref actual) = context.container_name() {
                    *name == *actual
                } else {
                    false
                }
            }
            Self::ContainerDepth(depth) => *depth == context.hierarchy_depth() as u32,
            Self::ContainerPos(pos) => {
                if *pos >= 0 {
                    *pos == context.position() as i32
                } else {
                    *pos == context.position() as i32 - context.position() as i32
                }
            }
            Self::Expression(expr) => expr.evaluate(context).unwrap_or(false),
        }
    }

    pub fn compile_expressions(&mut self) {}
}
