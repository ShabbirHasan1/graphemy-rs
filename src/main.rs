mod character;
mod gui;
mod parsing;
mod save;
mod settings;
mod text_layout;

fn main() {
    eframe::run_native(
        "graphemy",
        eframe::NativeOptions::default(),
        Box::new(|_cc| Box::new(gui::main_window::MainWindow::default())),
    )
    .expect("egui exploded");
}
