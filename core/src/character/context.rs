/// The instantiation context of a character
#[derive(Debug, Clone)]
pub struct CharContext {
    /// The name of the container or reference the character is being instantiated into, `None` if the character is at the top level.
    pub container_name: Option<String>,
    /// The position within the container or reference the character is being instantiated into. Always 0 for references.
    pub container_pos: u32,
    /// The size of the container or reference the character is being instantiated into. Always 1 for references.
    pub container_size: u32,
    /// The depth of hierarchy the character is being instantiated into.
    pub container_depth: u32,
    pub line_number: u32,
}

impl CharContext {
    /// Enters a new level of hierarchy with a container of the given name and size.
    pub fn enter_container(&mut self, name: String, size: u32) -> &mut Self {
        self.container_name = Some(name);
        self.container_pos = 0;
        self.container_size = size;
        self.container_depth += 1;
        self
    }

    /// Increments the container position.
    pub fn incr_pos(&mut self) -> &mut Self {
        self.container_pos += 1;
        self
    }

    pub fn incr_line(&mut self) -> &mut Self {
        self.line_number += 1;
        self
    }
}

impl Default for CharContext {
    fn default() -> Self {
        Self {
            container_name: None,
            container_pos: 0,
            container_size: 1,
            container_depth: 0,
            line_number: 0,
        }
    }
}
