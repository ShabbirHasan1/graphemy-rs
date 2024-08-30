use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};
use graphemy::layout::render::{OutputSize, RenderSettings};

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
    #[arg(long, default_value_t = 100.0)]
    line: f32,
    /// specifies the size of the larger dimension of the output image; --size 1000 is used as fallback if no other size specification is present
    #[arg(
        long,
        default_value_t = 1000,
        conflicts_with = "scale",
        conflicts_with = "width",
        conflicts_with = "height"
    )]
    size: u32,
    /// specifies the width of a rectangle which the output image must fit into
    #[arg(long, conflicts_with = "size", conflicts_with = "scale")]
    width: Option<u32>,
    /// specifies the height of a rectangle which the output image must fit into
    #[arg(long, conflicts_with = "size", conflicts_with = "scale")]
    height: Option<u32>,
    /// specifies the factor to scale the output image by from the coordinates used in the character definitions
    #[arg(
        long,
        conflicts_with = "size",
        conflicts_with = "width",
        conflicts_with = "height"
    )]
    scale: Option<f32>,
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

        let out_size = match (self.size, self.width, self.height, self.scale) {
            (_, Some(w), Some(h), _) => OutputSize::MaxRect(w as f32, h as f32),
            (_, Some(w), _, _) => OutputSize::MaxWidth(w as f32),
            (_, _, Some(h), _) => OutputSize::MaxHeight(h as f32),
            (_, _, _, Some(scale)) => OutputSize::Scale(scale),
            (size, _, _, _) => OutputSize::MaxDimension(size as f32),
        };
        let render_settings = RenderSettings {
            size: out_size,
            margin: self.margin,
            comment: self.comment,
            css_mode: !self.png,
        };

        if self.png {
            let out_filename = match &self.out {
                None => PathBuf::from("out.png"),
                Some(p) => p.to_path_buf(),
            };

            let pixmap = engine
                .render_pixels(&input, self.line, render_settings)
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
            writer.write_image_data(&pixmap.data()).unwrap();
            println!(
                "png generated in {:.2?}, total {:.2?}",
                gen_start_time.elapsed(),
                start_time.elapsed()
            );
        } else {
            let rendered = engine
                .render(&input, self.line, render_settings)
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
