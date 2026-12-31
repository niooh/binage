use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "binage",
    long_version = concat!(
        env!("CARGO_PKG_VERSION"),
        "\nCopyright (C) 2026 niooh <https://github.com/niooh/>"
    ),
    about = "A tiny portable-binary manager",
    arg_required_else_help = true
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Initialize binage and add its bin directory to PATH.
    Init {
        /// Installation root (defaults to the platform-specific user directory).
        #[arg(long)]
        path: Option<PathBuf>,
    },
    /// Remove binage-managed files and configuration.
    Destruct,
    /// Install a binary, or a directory with entry files.
    Add {
        /// Source file or directory.
        source: PathBuf,

        /// Executable files relative to SOURCE (required when SOURCE is a directory).
        #[arg(short = 'e', long = "entry", num_args = 1.., value_name = "FILE")]
        entries: Vec<PathBuf>,

        /// Link to a source file instead of copying it.
        #[arg(short = 'l', long = "link", conflicts_with = "entries")]
        link: bool,

        /// Install an executable and rename it to <NAME>.
        #[arg(short = 'r', long = "rename", value_name = "NAME", conflicts_with = "entries")]
        rename: Option<String>,

        /// Skip all prompts, including the confirmation to overwrite an existing binage-managed installation.
        #[arg(short = 'f', long = "force")]
        force: bool,
    },
    /// List installed command entries.
    #[command(visible_alias = "list")]
    Ls,
    /// Uninstall an installed entry by its command name.
    Remove { entry: String },
    /// Search installed commands by partial name.
    Search {
        /// Keyword to search for.
        query: String,
    },
}
