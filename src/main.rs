use std::path::PathBuf;

use clap::Parser;
use resvg::{tiny_skia, usvg};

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
            // load language file
            let lang_file =
                save::SaveFile::load(&args.lang).expect("could not open specified language file");
            println!("language loaded in {:.2?}", start_time.elapsed());

            // parse input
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

            // typeset
            let typeset_start_time = std::time::Instant::now();
            let typeset = text_layout::typeset(&parsed, &lang_file.characters, &Default::default())
                .expect("could not typeset text");
            println!("resolved in {:.2?}", typeset_start_time.elapsed());

            // generate svg
            let svg_start_time = std::time::Instant::now();
            let rendered = text_layout::render(
                typeset,
                args.size as f32,
                &format!("input text: {}", input),
                &lang_file.settings,
            )
            .expect("could not render text");

            if args.png {
                let out_filename = match args.out {
                    None => PathBuf::from("out.png"),
                    Some(p) => p,
                };

                // render image data
                let resvg_tree =
                    usvg::Tree::from_str(rendered.to_string().as_str(), &Default::default())
                        .unwrap();
                let w = rendered
                    .get_attributes()
                    .get("width")
                    .unwrap()
                    .parse::<f32>()
                    .unwrap() as u32;
                let h = rendered
                    .get_attributes()
                    .get("height")
                    .unwrap()
                    .parse::<f32>()
                    .unwrap() as u32;
                let mut pixmap =
                    tiny_skia::Pixmap::new(w, h).expect("could not create image buffer");
                resvg::render(
                    &resvg_tree,
                    usvg::Transform::identity(),
                    &mut pixmap.as_mut(),
                );

                // write to png
                let file =
                    std::fs::File::create(out_filename).expect("could not create output file");
                let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), w, h);
                encoder.set_color(png::ColorType::Rgba);
                let mut writer = encoder.write_header().unwrap();
                writer.write_image_data(&pixmap.data()).unwrap();
                println!(
                    "png generated in {:.2?}, total {:.2?}",
                    svg_start_time.elapsed(),
                    start_time.elapsed()
                );
            } else {
                // output as svg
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
}
