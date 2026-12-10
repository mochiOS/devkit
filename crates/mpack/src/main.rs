mod app_files;
mod cli;
mod linux_package;
mod manifest;
mod mpkg;
mod package;
mod project;

use anyhow::Result;
use clap::Parser;

use crate::cli::{Cli, Command};

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Command::Pack(args) => package::pack(args),
        Command::Create(args) => mpkg::create(args),
        Command::Linux(args) => linux_package::create(args),
        Command::Project(args) => project::project(args),
    }
}
