use egui_commonmark::CommonMarkCache;

/// The available help pages
#[derive(Debug, PartialEq)]
enum HelpPage {
    Intro,
    Parsing(Option<ParsingSubPage>),
    CharDef,
    Expressions,
    CharEdit,
    Typeset,
    Charts,
    Settings,
    About,
}

impl HelpPage {
    fn is_parsing(&self) -> bool {
        matches!(self, Self::Parsing(_))
    }
}

/// Subpages under Parsing, only shown when the parsing page or one of these subpages is open
#[derive(Debug, PartialEq)]
enum ParsingSubPage {
    Ebnf,
    Script,
    Number,
}

/// The state of the help window
pub struct HelpWindow {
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
        if !self.open {
            return;
        }
        egui::Window::new("Help")
            .min_width(700.0)
            .min_height(400.0)
            .open(&mut self.open)
            .show(ctx, |ui| {
                egui::SidePanel::left("help_page_select")
                    .default_width(150.0)
                    .resizable(false)
                    .show_inside(ui, |ui| {
                        ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| {
                            ui.selectable_value(&mut self.page, HelpPage::Intro, "Introduction");
                            ui.selectable_value(&mut self.page, HelpPage::Parsing(None), "Parsing");
                            if self.page.is_parsing() {
                                ui.selectable_value(
                                    &mut self.page,
                                    HelpPage::Parsing(Some(ParsingSubPage::Ebnf)),
                                    "   EBNF Rules"
                                );
                                ui.selectable_value(
                                    &mut self.page,
                                    HelpPage::Parsing(Some(ParsingSubPage::Script)),
                                    "   Script Rules"
                                );
                                ui.selectable_value(
                                    &mut self.page,
                                    HelpPage::Parsing(Some(ParsingSubPage::Number)),
                                    "   Number Rules"
                                );
                            }
                            ui.selectable_value(&mut self.page, HelpPage::CharDef, "Characters");
                            ui.selectable_value(&mut self.page, HelpPage::Expressions, "Expressions");
                            ui.selectable_value(
                                &mut self.page,
                                HelpPage::CharEdit,
                                "Character Editor",
                            );
                            ui.selectable_value(&mut self.page, HelpPage::Typeset, "Typesetting");
                            ui.selectable_value(&mut self.page, HelpPage::Charts, "Charts");
                            ui.selectable_value(&mut self.page, HelpPage::Settings, "Settings");
                            ui.selectable_value(&mut self.page, HelpPage::About, "About");
                        })
                    });
                egui::CentralPanel::default().show_inside(ui, |ui| {
                    egui::scroll_area::ScrollArea::vertical().show(ui, |ui| {
                        match self.page {
                            HelpPage::Intro => {
                                egui_commonmark::commonmark_str!(
                                    ui,
                                    &mut self.cache,
                                    "docs/intro.md"
                                );
                            }
                            HelpPage::Parsing(None) => {
                                egui_commonmark::commonmark_str!(
                                    ui,
                                    &mut self.cache,
                                    "docs/parser.md"
                                );
                            }
                            HelpPage::Parsing(Some(ParsingSubPage::Ebnf)) => {
                                egui_commonmark::commonmark_str!(
                                    ui,
                                    &mut self.cache,
                                    "docs/ebnf.md"
                                );
                            }
                            HelpPage::Parsing(Some(ParsingSubPage::Script)) => {
                                egui_commonmark::commonmark_str!(
                                    ui,
                                    &mut self.cache,
                                    "docs/scripting.md"
                                );
                            }
                            HelpPage::Parsing(Some(ParsingSubPage::Number)) => {
                                egui_commonmark::commonmark_str!(
                                    ui,
                                    &mut self.cache,
                                    "docs/number_parser.md"
                                );
                            }
                            HelpPage::CharDef => {
                                egui_commonmark::commonmark_str!(
                                    ui,
                                    &mut self.cache,
                                    "docs/char_def.md"
                                );
                            }
                            HelpPage::Expressions => {
                                egui_commonmark::commonmark_str!(
                                    ui,
                                    &mut self.cache,
                                    "docs/expressions.md"
                                );
                            }
                            HelpPage::CharEdit => {
                                egui_commonmark::commonmark_str!(
                                    ui,
                                    &mut self.cache,
                                    "docs/char_editor.md"
                                );
                            }
                            HelpPage::Typeset => {
                                egui_commonmark::commonmark_str!(
                                    ui,
                                    &mut self.cache,
                                    "docs/typeset.md"
                                );
                            }
                            HelpPage::Charts => {
                                egui_commonmark::commonmark_str!(
                                    ui,
                                    &mut self.cache,
                                    "docs/charts.md"
                                );
                            }
                            HelpPage::Settings => {
                                egui_commonmark::commonmark_str!(
                                    ui,
                                    &mut self.cache,
                                    "docs/settings.md"
                                );
                            }
                            HelpPage::About => {
                                let pkg_version = env!("CARGO_PKG_VERSION");
                                egui_commonmark::CommonMarkViewer::new().show(
                                    ui,
                                    &mut self.cache,
                                    format!(
                                        "# Graphemy\n\
                                        version {pkg_version}\n\n\
                                        created by zhuriel\n\n\
                                        This is an early beta release. In the likely case you encounter issues, \
                                        contact me via the [Codeberg repository](https://codeberg.org/zhuriel/graphemy), \
                                        [Bluesky](https://bsky.app/profile/zhuriel.bsky.social), or Discord."
                                    )
                                    .as_str(),
                                );
                            }
                        }
                        ui.allocate_space((ui.available_width(), ui.available_height()).into());
                    });
                });
                ui.allocate_space(ui.available_size());
            });
    }

    /// Opens the window
    pub fn open(&mut self) {
        self.open = true;
    }
}
