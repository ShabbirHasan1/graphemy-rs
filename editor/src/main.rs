mod char_editor;
mod export;
mod help_window;
mod main_window;
mod menu_bar;
mod parser_editor;
mod save_load;
mod settings_window;
mod side_bar;
mod typeset_editor;
mod util;


fn main () {
    eframe::run_native(
        "graphemy",
        eframe::NativeOptions::default(),
        Box::new(|_cc| Box::new(main_window::MainWindow::default())),
    )
    .expect("egui exploded");
}