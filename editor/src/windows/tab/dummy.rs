use serde::{Deserialize, Serialize};

use crate::windows::{composer::CharComposer, tab::GmyEditorTab};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
/// Describes the types of tab without any data attached
pub enum GmyEditorTabType {
    CharEditor,
    ParserEditor,
    Settings,
    TypesetInput,
    TypesetPreview,
    ChartEditor,
    Composer,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
/// Dummy data for searching tabs and storing layout
pub struct TabDummy {
    pub tab_type: GmyEditorTabType,
    pub reference: String,
}

impl TabDummy {
    /// Creates a new dummy tab
    pub fn new(tab_type: GmyEditorTabType, reference: String) -> Self {
        Self {
            tab_type,
            reference,
        }
    }

    /// Compares the dummy against a tab
    pub fn equal(&self, tab: &GmyEditorTab) -> bool {
        match (self.tab_type, tab) {
            (GmyEditorTabType::CharEditor, GmyEditorTab::CharEditor(ce)) => {
                self.reference == ce.char_name
            }
            (GmyEditorTabType::ParserEditor, GmyEditorTab::ParserEditor(_)) => true,
            (GmyEditorTabType::Settings, GmyEditorTab::Settings(_)) => true,
            (GmyEditorTabType::TypesetInput, GmyEditorTab::TypesetInput(ti)) => {
                ti.id.to_string() == self.reference
            }
            (GmyEditorTabType::TypesetPreview, GmyEditorTab::TypesetPreview(tp)) => {
                tp.id.to_string() == self.reference
            }
            (GmyEditorTabType::ChartEditor, GmyEditorTab::ChartEditor(ce)) => {
                ce.id.to_string() == self.reference
            }
            (GmyEditorTabType::Composer, GmyEditorTab::Composer(cmp)) => {
                if let Some((_, name)) = self.reference.split_once(':') {
                    cmp.name == *name
                } else {
                    false
                }
            }
            _ => false,
        }
    }
}

impl From<&GmyEditorTab> for TabDummy {
    fn from(value: &GmyEditorTab) -> Self {
        match value {
            GmyEditorTab::CharEditor(ce) => Self {
                tab_type: GmyEditorTabType::CharEditor,
                reference: ce.char_name.clone(),
            },
            GmyEditorTab::ParserEditor(_) => Self {
                tab_type: GmyEditorTabType::ParserEditor,
                reference: "".to_string(),
            },
            GmyEditorTab::Settings(_) => Self {
                tab_type: GmyEditorTabType::Settings,
                reference: "".to_string(),
            },
            GmyEditorTab::TypesetInput(ti) => Self {
                tab_type: GmyEditorTabType::TypesetInput,
                reference: ti.id.to_string(),
            },
            GmyEditorTab::TypesetPreview(tp) => Self {
                tab_type: GmyEditorTabType::TypesetPreview,
                reference: if tp.id >= CharComposer::ID_OFFSET {
                    format!("{}:{}", tp.id.to_string(), tp.name())
                } else {
                    tp.id.to_string()
                },
            },
            GmyEditorTab::ChartEditor(ce) => Self {
                tab_type: GmyEditorTabType::ChartEditor,
                reference: ce.id.to_string(),
            },
            GmyEditorTab::Composer(cmp) => Self {
                tab_type: GmyEditorTabType::Composer,
                reference: format!("{}:{}", cmp.id.to_string(), cmp.name),
            },
            GmyEditorTab::SearchDummy(dummy) => dummy.clone(),
        }
    }
}
