use egui_dock::TabViewer;

use crate::windows::{
    char_editor::CharEditor,
    chart_editor::ChartEditor,
    parser_editor::ParserEditor,
    settings_window::SettingsWindow,
    typeset_editor::{TypesetInput, TypesetPreview},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GmyEditorTabType {
    CharEditor,
    ParserEditor,
    Settings,
    TypesetInput,
    TypesetPreview,
    ChartEditor,
}

pub enum GmyEditorTab {
    CharEditor(CharEditor),
    ParserEditor(ParserEditor),
    Settings(SettingsWindow),
    TypesetInput(TypesetInput),
    TypesetPreview(TypesetPreview),
    ChartEditor(ChartEditor),
    SearchDummy(GmyEditorTabType, String),
}

impl GmyEditorTab {
    pub fn focus(&mut self) {
        match self {
            Self::CharEditor(ce) => ce.focused = true,
            Self::ParserEditor(pe) => pe.focused = true,
            Self::Settings(settings) => settings.focused = true,
            Self::TypesetInput(ti) => ti.focused = true,
            Self::TypesetPreview(_) => {}
            Self::ChartEditor(ce) => ce.focused = true,
            Self::SearchDummy(_, _) => {}
        }
    }

    pub fn unfocus(&mut self) {
        match self {
            Self::CharEditor(ce) => ce.focused = false,
            Self::ParserEditor(pe) => pe.focused = false,
            Self::Settings(settings) => settings.focused = false,
            Self::TypesetInput(ti) => ti.focused = false,
            Self::TypesetPreview(_) => {}
            Self::ChartEditor(ce) => ce.focused = false,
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
            (Self::Settings(_), Self::SearchDummy(GmyEditorTabType::Settings, _))
            | (Self::SearchDummy(GmyEditorTabType::Settings, _), Self::Settings(_)) => true,
            (Self::TypesetInput(ti), Self::SearchDummy(GmyEditorTabType::TypesetInput, id))
            | (Self::SearchDummy(GmyEditorTabType::TypesetInput, id), Self::TypesetInput(ti)) => {
                ti.id.to_string() == *id
            }
            (Self::TypesetPreview(tp), Self::SearchDummy(GmyEditorTabType::TypesetPreview, id))
            | (Self::SearchDummy(GmyEditorTabType::TypesetPreview, id), Self::TypesetPreview(tp)) => {
                tp.id.to_string() == *id
            }
            (Self::ChartEditor(ti), Self::SearchDummy(GmyEditorTabType::ChartEditor, id))
            | (Self::SearchDummy(GmyEditorTabType::ChartEditor, id), Self::ChartEditor(ti)) => {
                ti.id.to_string() == *id
            }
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
            GmyEditorTab::Settings(_) => "Settings".into(),
            GmyEditorTab::TypesetInput(ti) => format!("Typeset Input {}", ti.id).into(),
            GmyEditorTab::TypesetPreview(tp) => tp.title().into(),
            GmyEditorTab::ChartEditor(ce) => ce.title().into(),
            GmyEditorTab::SearchDummy(_, _) => unreachable!(),
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut Self::Tab) {
        match tab {
            GmyEditorTab::CharEditor(ce) => ce.show(ui),
            GmyEditorTab::ParserEditor(pe) => pe.show(ui),
            GmyEditorTab::Settings(settings) => settings.show(ui),
            GmyEditorTab::TypesetInput(ti) => ti.show(ui),
            GmyEditorTab::TypesetPreview(tp) => tp.show(ui),
            GmyEditorTab::ChartEditor(ce) => ce.show(ui),
            GmyEditorTab::SearchDummy(_, _) => unreachable!(),
        };
    }

    fn id(&mut self, tab: &mut Self::Tab) -> egui::Id {
        match tab {
            GmyEditorTab::CharEditor(ce) => egui::Id::from(format!("char_editor_{}", ce.id)),
            GmyEditorTab::ParserEditor(_) => egui::Id::from("parser_editor"),
            GmyEditorTab::Settings(_) => egui::Id::from("settings"),
            GmyEditorTab::TypesetInput(ti) => egui::Id::from(format!("typeset_input_{}", ti.id)),
            GmyEditorTab::TypesetPreview(tp) => {
                egui::Id::from(format!("typeset_preview_{}", tp.id))
            }
            GmyEditorTab::ChartEditor(ce) => egui::Id::from(format!("chart_editor_{}", ce.id)),
            GmyEditorTab::SearchDummy(_, _) => unreachable!(),
        }
    }

    fn on_close(&mut self, tab: &mut Self::Tab) -> bool {
        match tab {
            GmyEditorTab::CharEditor(ce) => ce.try_close(),
            _ => true,
        }
    }
}
