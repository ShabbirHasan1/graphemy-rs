#[derive(Debug, Clone)]
pub struct CharContext {
    pub container_name: Option<String>,
    pub container_pos: u32,
    pub container_size: u32,
    pub container_depth: u32,
}

impl CharContext {
    pub fn enter_container(&mut self, name: String, size: u32) -> &mut Self {
        self.container_name = Some(name);
        self.container_pos = 0;
        self.container_size = size;
        self.container_depth += 1;
        self
    }

    pub fn incr_pos(&mut self) -> &mut Self {
        self.container_pos += 1;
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
        }
    }
}
