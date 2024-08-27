use clap::Parser;

mod cli;

fn main () {
    match cli::GraphemyCli::parse().command {
        cli::CliCommand::Typeset(args) => {
            args.run();
        }
    }
}