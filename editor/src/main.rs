#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")] // hide console window on Windows in release

mod char_editor;
mod chart_editor;
mod export;
mod help_window;
mod main_window;
mod menu_bar;
mod parser_editor;
mod save_load;
mod session;
mod settings_window;
mod side_bar;
mod syntax;
mod typeset_editor;
mod util;

use main_window::MainWindow;

fn main() {
    eframe::run_native(
        "graphemy",
        eframe::NativeOptions::default(),
        Box::new(|_cc| Ok(Box::<MainWindow>::default())),
    )
    .expect("egui exploded");
}
