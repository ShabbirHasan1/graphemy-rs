use std::path::PathBuf;

use clap::Parser;

mod character;
mod cli;
mod gui;
mod parsing;
mod save;
mod settings;
mod text_layout;

fn main() {
    match cli::GraphemyCli::parse().command {
        None | Some(cli::CliCommand::Gui) => {
            eframe::run_native(
                "graphemy",
                eframe::NativeOptions::default(),
                Box::new(|_cc| Box::new(gui::main_window::MainWindow::default())),
            )
            .expect("egui exploded");
        }
        Some(cli::CliCommand::Typeset(args)) => {
            let start_time = std::time::Instant::now();
            let lang_file =
                save::SaveFile::load(&args.lang).expect("could not open specified language file");
            println!("language loaded in {:.2?}", start_time.elapsed());
            let input = match args.mode {
                cli::SourceMode::FromArg { text } => text.clone(),
                cli::SourceMode::FromFile { file } => {
                    std::fs::read_to_string(file).expect("could not read specified input file")
                }
                cli::SourceMode::Stdin => todo!("stdin input"),
            };
            let parse_start_time = std::time::Instant::now();
            let parsed = lang_file
                .parser
                .parse(&input)
                .expect("could not parse input string");
            println!("parsed in {:.2?}", parse_start_time.elapsed());
            let typeset_start_time = std::time::Instant::now();
            let typeset = text_layout::typeset(&parsed, &lang_file.characters, &Default::default())
                .expect("could not typeset text");
            println!("resolved in {:.2?}", typeset_start_time.elapsed());
            let svg_start_time = std::time::Instant::now();
            let rendered = text_layout::render(
                typeset,
                args.size as f32,
                &format!("input text: {}", input),
                &lang_file.settings,
            )
            .expect("could not render text");
            let out_filename = match args.out {
                None => PathBuf::from("out.svg"),
                Some(p) => p,
            };
            svg::save(out_filename, &rendered).expect("could not write output file");
            println!(
                "svg generated in {:.2?}, total {:.2?}",
                svg_start_time.elapsed(),
                start_time.elapsed()
            );
        }
    }
}
