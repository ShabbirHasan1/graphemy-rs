#[derive(Debug, PartialEq)]
enum HelpPage {
    Intro,
    Parsing,
    CharDef,
    CharEdit,
    Typeset,
    Settings,
}

pub(super) struct HelpWindow {
    open: bool,
    page: HelpPage,
    cache: egui_commonmark::CommonMarkCache,
}

impl HelpWindow {
    pub fn new() -> Self {
        Self {
            open: false,
            page: HelpPage::Intro,
            cache: egui_commonmark::CommonMarkCache::default(),
        }
    }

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
                        if ui
                            .add_sized(
                                (ui.available_width(), 18.0),
                                egui::SelectableLabel::new(
                                    self.page == HelpPage::Intro,
                                    "Introduction",
                                ),
                            )
                            .clicked()
                        {
                            self.page = HelpPage::Intro;
                        }
                        if ui
                            .add_sized(
                                (ui.available_width(), 18.0),
                                egui::SelectableLabel::new(self.page == HelpPage::Parsing, "Parsing"),
                            )
                            .clicked()
                        {
                            self.page = HelpPage::Parsing;
                        }
                        if ui
                            .add_sized(
                                (ui.available_width(), 18.0),
                                egui::SelectableLabel::new(self.page == HelpPage::CharDef, "Characters"),
                            )
                            .clicked()
                        {
                            self.page = HelpPage::CharDef;
                        }
                        if ui
                            .add_sized(
                                (ui.available_width(), 18.0),
                                egui::SelectableLabel::new(self.page == HelpPage::CharEdit, "Character Editor"),
                            )
                            .clicked()
                        {
                            self.page = HelpPage::CharEdit;
                        }
                        if ui
                            .add_sized(
                                (ui.available_width(), 18.0),
                                egui::SelectableLabel::new(self.page == HelpPage::Typeset, "Typesetting"),
                            )
                            .clicked()
                        {
                            self.page = HelpPage::Typeset;
                        }
                        if ui
                            .add_sized(
                                (ui.available_width(), 18.0),
                                egui::SelectableLabel::new(self.page == HelpPage::Settings, "Settings"),
                            )
                            .clicked()
                        {
                            self.page = HelpPage::Settings;
                        }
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

    pub fn open(&mut self) {
        self.open = true;
    }
}
