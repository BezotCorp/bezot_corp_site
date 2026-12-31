mod administration;
mod cli_options;
mod collaborators;
mod command;
#[cfg(unix)]
mod direct_contact;
#[cfg(not(unix))]
#[path = "direct_contact_unavailable.rs"]
mod direct_contact;
mod editorial_target_configuration;
mod graph;
mod graph_administration;
mod graph_configuration;
mod invalid_input;
mod tools;

use std::env;
use std::io;
use std::process::ExitCode;

use crate::cli_options::CliOptions;
use crate::command::Command;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> io::Result<()> {
    let arguments = env::args().skip(1).collect::<Vec<_>>();

    let Some((command, options)) = arguments.split_first() else {
        return Err(Command::usage_error());
    };

    Command::parse(command)?.run(&CliOptions::new(options))
}
