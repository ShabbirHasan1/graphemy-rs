use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};
use graphemy::{layout::render::{RenderColor, RenderSettings}, TypesetArea};

use crate::size_spec::SizeSpec;

/// graphemy command line interface
#[derive(Parser)]
#[command(version, about, long_about = None)]
#[command(propagate_version = true)]
pub struct GraphemyCli {
    #[command(subcommand)]
    pub command: CliCommand,
}

#[derive(Subcommand)]
pub enum CliCommand {
    /// creates a typeset svg file based on the given arguments
    Typeset(TypesetArgs),
}

#[derive(Debug, Clone, Subcommand)]
pub enum SourceMode {
    /// passes the text to typeset as a commandline argument
    FromArg { text: String },
    /// sets text stored in a file
    FromFile { file: PathBuf },
    /// reads text from stdin
    Stdin,
}

#[derive(Args)]
pub struct TypesetArgs {
    /// the input source to use
    #[command(subcommand)]
    mode: SourceMode,
    /// the path of the language file to use
    #[arg(short, long)]
    lang: PathBuf,
    /// specifies the output filename
    #[arg(short, long)]
    out: Option<PathBuf>,
    /// specifies the line size used by the typesetter
    #[arg(long)]
    line: Option<f32>,
    /// specifies the size of the output image, using one of the following formats:
    ///
    /// <value> | max=<value> | min=<value> :
    ///     scales the output so that the maximum of the minimum dimension or vice versa has the specified value
    ///
    /// w=<value> | h=<value> :
    ///     scales the output to have the specified width or height
    ///
    /// maxw=<width>,h=<height> | minw=<width>,h=<height> :
    ///     scales the output to fit within the specified rectangle or be the smallest scale larger than the specified rectangle
    ///
    /// s=<value> :
    ///     scales the output by the specified amount from the coordinates used in the script file
    #[arg(long, value_parser = clap::value_parser!(SizeSpec))]
    size: Option<SizeSpec>,
    /// specifies the margin around the characters added by the typesetter
    #[arg(long, default_value_t = 5.0)]
    margin: f32,
    /// specifies the comment to insert into the SVG output; if not specified, the input is used
    #[arg(long)]
    comment: Option<String>,
    /// outputs a PNG image instead of SVG
    #[arg(long)]
    png: bool,
    /// does not produce an output if there were errors in typesetting
    #[arg(long)]
    strict: bool,
}

impl TypesetArgs {
    pub fn run(self) {
        let start_time = std::time::Instant::now();
        // load language file
        let engine =
            graphemy::Engine::try_from(&self.lang).expect("could not instantiate graphemy engine");
        println!("language loaded in {:.2?}", start_time.elapsed());

        // parse input
        let input = match &self.mode {
            SourceMode::FromArg { text } => text.clone(),
            SourceMode::FromFile { file } => {
                std::fs::read_to_string(file).expect("could not read specified input file")
            }
            SourceMode::Stdin => todo!("stdin input"),
        };
        let gen_start_time = std::time::Instant::now();

        let color_mode = if self.png {
            RenderColor::Static {
                fg: engine.settings().fgcolor,
                bg: None,
            }
        } else {
            RenderColor::Css
        };
        let render_settings = RenderSettings {
            size: self.size.unwrap_or_default().into(),
            margin: self.margin,
            comment: self.comment,
            color_mode,
        };
        let mut typeset_settings = engine.settings().typeset.clone();
        if let Some(size) = self.line {
            typeset_settings.area = TypesetArea::LineSize(size);
        }

        if self.png {
            let out_filename = match &self.out {
                None => PathBuf::from("out.png"),
                Some(p) => p.to_path_buf(),
            };

            let pixmap = engine
                .render_pixels(
                    &input,
                    typeset_settings,
                    render_settings,
                )
                .expect("could not typeset the given input string");

            // write to png
            let file = std::fs::File::create(out_filename).expect("could not create output file");
            let mut encoder = png::Encoder::new(
                std::io::BufWriter::new(file),
                pixmap.width(),
                pixmap.height(),
            );
            encoder.set_color(png::ColorType::Rgba);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(pixmap.data()).unwrap();
            println!(
                "png generated in {:.2?}, total {:.2?}",
                gen_start_time.elapsed(),
                start_time.elapsed()
            );
        } else {
            let rendered = engine
                .render(
                    &input,
                    typeset_settings,
                    render_settings,
                )
                .expect("could not typeset the given input string");

            // output as svg
            let out_filename = match &self.out {
                None => PathBuf::from("out.svg"),
                Some(p) => p.to_path_buf(),
            };
            svg::save(out_filename, &rendered).expect("could not write output file");
            println!(
                "svg generated in {:.2?}, total {:.2?}",
                gen_start_time.elapsed(),
                start_time.elapsed()
            );
        }
    }
}
