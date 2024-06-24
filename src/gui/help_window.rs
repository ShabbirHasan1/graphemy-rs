use egui_commonmark::CommonMarkCache;

/// The available help pages
#[derive(Debug, PartialEq)]
enum HelpPage {
    Intro,
    Parsing,
    Ebnf,
    CharDef,
    CharEdit,
    Typeset,
    Settings,
}

/// The state of the help window
pub(super) struct HelpWindow {
    /// Whether the window is open
    open: bool,
    /// The currently selected page
    page: HelpPage,
    /// The markdown layout cache
    cache: CommonMarkCache,
}

impl HelpWindow {
    /// Creates the help window
    pub fn new() -> Self {
        Self {
            open: false,
            page: HelpPage::Intro,
            cache: CommonMarkCache::default(),
        }
    }

    /// Renders the help window
    pub fn show(&mut self, ctx: &egui::Context) {
        egui::Window::new("Help")
            .min_width(600.0)
            .min_height(400.0)
            .open(&mut self.open)
            .show(ctx, |ui| {
                egui::SidePanel::left("help_page_select")
                    .default_width(120.0)
                    .resizable(false)
                    .show_inside(ui, |ui| {
                        macro_rules! page_selector {
                            ($variant:ident, $label:expr) => {
                                if ui
                                    .add_sized(
                                        (ui.available_width(), 18.0),
                                        egui::SelectableLabel::new(
                                            self.page == HelpPage::$variant,
                                            $label,
                                        ),
                                    )
                                    .clicked()
                                {
                                    self.page = HelpPage::$variant;
                                }
                            };
                        }
                        page_selector!(Intro, "Introduction");
                        page_selector!(Parsing, "Parsing");
                        page_selector!(Ebnf, "EBNF Rules");
                        page_selector!(CharDef, "Characters");
                        page_selector!(CharEdit, "Character Editor");
                        page_selector!(Typeset, "Typesetting");
                        page_selector!(Settings, "Settings");
                    });
                egui::scroll_area::ScrollArea::vertical().show(ui, |ui| {
                    match self.page {
                        HelpPage::Intro => {
                            egui_commonmark::commonmark_str!(
                                "intro page",
                                ui,
                                &mut self.cache,
                                "docs/intro.md"
                            );
                        }
                        HelpPage::Parsing => {
                            egui_commonmark::commonmark_str!(
                                "parsing page",
                                ui,
                                &mut self.cache,
                                "docs/parser.md"
                            );
                        }
                        HelpPage::Ebnf => {
                            egui_commonmark::commonmark_str!(
                                "ebnf page",
                                ui,
                                &mut self.cache,
                                "docs/ebnf.md"
                            );
                        }
                        HelpPage::CharDef => {
                            egui_commonmark::commonmark_str!(
                                "char def page",
                                ui,
                                &mut self.cache,
                                "docs/char_def.md"
                            );
                        }
                        HelpPage::CharEdit => {
                            egui_commonmark::commonmark_str!(
                                "char edit page",
                                ui,
                                &mut self.cache,
                                "docs/char_editor.md"
                            );
                        }
                        HelpPage::Typeset => {
                            egui_commonmark::commonmark_str!(
                                "typeset page",
                                ui,
                                &mut self.cache,
                                "docs/typeset.md"
                            );
                        }
                        HelpPage::Settings => {
                            egui_commonmark::commonmark_str!(
                                "settings page",
                                ui,
                                &mut self.cache,
                                "docs/settings.md"
                            );
                        }
                    }
                    ui.allocate_space((ui.available_width() - 5.0, ui.available_height()).into());
                });
            });
    }

    /// Opens the window
    pub fn open(&mut self) {
        self.open = true;
    }
}
