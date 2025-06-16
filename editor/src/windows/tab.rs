use egui_dock::TabViewer;

use crate::windows::{char_editor::CharEditor, parser_editor::ParserEditor};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GmyEditorTabType {
    CharEditor,
    ParserEditor,
}

pub enum GmyEditorTab {
    CharEditor(CharEditor),
    ParserEditor(ParserEditor),
    SearchDummy(GmyEditorTabType, String),
}

impl GmyEditorTab {
    pub fn focus(&mut self) {
        match self {
            Self::CharEditor(ce) => ce.focused = true,
            Self::ParserEditor(pe) => pe.focused = true,
            Self::SearchDummy(_, _) => {}
        }
    }

    pub fn unfocus(&mut self) {
        match self {
            Self::CharEditor(ce) => ce.focused = false,
            Self::ParserEditor(pe) => pe.focused = false,
            Self::SearchDummy(_, _) => {}
        }
    }
}

impl PartialEq for GmyEditorTab {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::CharEditor(ed), Self::SearchDummy(GmyEditorTabType::CharEditor, name))
            | (Self::SearchDummy(GmyEditorTabType::CharEditor, name), Self::CharEditor(ed)) => {
                ed.char_name == *name
            }
            (Self::ParserEditor(_), Self::SearchDummy(GmyEditorTabType::ParserEditor, _))
            | (Self::SearchDummy(GmyEditorTabType::ParserEditor, _), Self::ParserEditor(_)) => true,
            _ => false,
        }
    }
}

pub struct GmyTabViewer;

impl TabViewer for GmyTabViewer {
    type Tab = GmyEditorTab;

    fn title(&mut self, tab: &mut Self::Tab) -> egui::WidgetText {
        match tab {
            GmyEditorTab::CharEditor(ce) => ce.title().into(),
            GmyEditorTab::ParserEditor(_) => "Parsing".into(),
            GmyEditorTab::SearchDummy(_, _) => unreachable!(),
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut Self::Tab) {
        match tab {
            GmyEditorTab::CharEditor(ce) => ce.show(ui),
            GmyEditorTab::ParserEditor(pe) => pe.show(ui),
            GmyEditorTab::SearchDummy(_, _) => unreachable!(),
        };
    }

    fn id(&mut self, tab: &mut Self::Tab) -> egui::Id {
        match tab {
            GmyEditorTab::CharEditor(ce) => egui::Id::from(format!("char_editor_{}", ce.id)),
            GmyEditorTab::ParserEditor(pe) => egui::Id::from(format!("parser_editor")),
            GmyEditorTab::SearchDummy(_, _) => unreachable!(),
        }
    }
}
