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

pub enum TabCommand {
    DeleteChart(usize),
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

impl std::fmt::Debug for GmyEditorTab {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.get_type().fmt(f)
    }
}

impl GmyEditorTab {
    fn get_type(&self) -> GmyEditorTabType {
        match self {
            Self::CharEditor(_) => GmyEditorTabType::CharEditor,
            Self::ParserEditor(_) => GmyEditorTabType::ParserEditor,
            Self::Settings(_) => GmyEditorTabType::Settings,
            Self::TypesetInput(_) => GmyEditorTabType::TypesetInput,
            Self::TypesetPreview(_) => GmyEditorTabType::TypesetPreview,
            Self::ChartEditor(_) => GmyEditorTabType::ChartEditor,
            Self::SearchDummy(_, _) => unreachable!(),
        }
    }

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

    pub fn should_close(&mut self) -> bool {
        match self {
            GmyEditorTab::CharEditor(ce) => ce.should_close(),
            GmyEditorTab::ParserEditor(pe) => pe.should_close(),
            GmyEditorTab::Settings(settings) => settings.should_close(),
            GmyEditorTab::TypesetInput(ti) => ti.should_close(),
            GmyEditorTab::TypesetPreview(tp) => tp.should_close(),
            GmyEditorTab::ChartEditor(ce) => ce.should_close(),
            _ => false,
        }
    }

    pub fn can_close(&self) -> bool {
        match self {
            Self::CharEditor(ce) => !ce.modified,
            Self::ParserEditor(pe) => !pe.modified,
            Self::Settings(settings) => !settings.modified,
            _ => true,
        }
    }

    pub fn title(&self) -> String {
        match self {
            GmyEditorTab::CharEditor(ce) => ce.title().into(),
            GmyEditorTab::ParserEditor(_) => "Parsing".into(),
            GmyEditorTab::Settings(_) => "Settings".into(),
            GmyEditorTab::TypesetInput(ti) => format!("Typeset Input {}", ti.id).into(),
            GmyEditorTab::TypesetPreview(tp) => tp.title().into(),
            GmyEditorTab::ChartEditor(ce) => ce.title().into(),
            GmyEditorTab::SearchDummy(_, _) => unreachable!(),
        }
    }

    pub fn get_command(&mut self) -> Option<TabCommand> {
        match self {
            GmyEditorTab::ChartEditor(ce) => ce.get_command(),
            _ => None,
        }
    }

    pub fn min_size(&self) -> (f32, f32) {
        match self {
            GmyEditorTab::CharEditor(_) => (250.0, 250.0),
            GmyEditorTab::ParserEditor(_) => (300.0, 250.0),
            GmyEditorTab::Settings(_) => (350.0, 300.0),
            GmyEditorTab::ChartEditor(_) => (250.0, 250.0),
            _ => (100.0, 100.0),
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

#[derive(Default)]
pub struct GmyTabViewer {
    closed_one: bool,
}

impl TabViewer for GmyTabViewer {
    type Tab = GmyEditorTab;

    fn title(&mut self, tab: &mut Self::Tab) -> egui::WidgetText {
        tab.title().into()
    }

    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut Self::Tab) {
        let min_size = tab.min_size();
        let actual_size = ui.available_size();
        if min_size.0 <= actual_size.x && min_size.1 <= actual_size.y {
            match tab {
                GmyEditorTab::CharEditor(ce) => ce.show(ui),
                GmyEditorTab::ParserEditor(pe) => pe.show(ui),
                GmyEditorTab::Settings(settings) => settings.show(ui),
                GmyEditorTab::TypesetInput(ti) => ti.show(ui),
                GmyEditorTab::TypesetPreview(tp) => tp.show(ui),
                GmyEditorTab::ChartEditor(ce) => ce.show(ui),
                GmyEditorTab::SearchDummy(_, _) => unreachable!(),
            };
        } else {
            ui.add_sized(ui.available_size(), egui::Label::new("panel too small"));
        }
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
            GmyEditorTab::CharEditor(ce) => {
                ce.try_close();
                false
            }
            GmyEditorTab::ParserEditor(pe) => {
                pe.try_close();
                false
            }
            GmyEditorTab::Settings(settings) => {
                settings.try_close();
                false
            }
            GmyEditorTab::TypesetInput(ti) => {
                ti.try_close();
                false
            }
            GmyEditorTab::TypesetPreview(tp) => {
                tp.try_close();
                false
            }
            GmyEditorTab::ChartEditor(ce) => {
                ce.try_close();
                false
            }
            _ => true,
        }
    }

    fn force_close(&mut self, tab: &mut Self::Tab) -> bool {
        // because some odd behavior seems to happen if multiple tabs are closed at once (possibly library bug)
        // ensure only one tab is closed per frame
        if !self.closed_one {
            let close = tab.should_close();
            self.closed_one = close;
            close
        } else {
            false
        }
    }
}
