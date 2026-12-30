mod cli;
mod commands;
mod config;
mod entries;
mod manifest;
mod platform;
mod util;

#[cfg(windows)]
mod shim;

#[cfg(windows)]
static SHIM_TEMPLATE: &[u8] = include_bytes!(env!("BINAGE_SHIM_PATH"));

#[cfg(windows)]
static SHIM_GUI_TEMPLATE: &[u8] = include_bytes!(env!("BINAGE_GUI_SHIM_PATH"));

use anyhow::Result;
use clap::{error::ErrorKind, Parser};
use std::io::{self, IsTerminal, Write};

fn main() {
    let cli = match cli::Cli::try_parse() {
        Ok(cli) => cli,
        Err(error) => {
            // DisplayHelpOnMissingArgumentOrSubcommand must be whitelisted here.
            // Otherwise the help for a bare `binage` invocation is treated as an
            // argument error, routed through write_error + normalize_line_breaks,
            // which collapses blank lines and prepends an "Error:" prefix.
            if matches!(
                error.kind(),
                ErrorKind::DisplayHelp
                    | ErrorKind::DisplayVersion
                    | ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
            ) {
                // Error::exit() prints help/version verbatim and preserves
                // blank lines and indentation.
                error.exit();
            }

            write_error(&clap_error_message(&error));
            std::process::exit(2);
        }
    };

    if let Err(error) = run(cli) {
        write_error(&util::describe_error(&error));
        std::process::exit(1);
    }
}

fn clap_error_message(error: &clap::Error) -> String {
    let rendered = strip_ansi_sequences(&error.to_string());
    let rendered = normalize_line_breaks(&rendered);
    let rendered = rendered
        .strip_prefix("error:")
        .or_else(|| rendered.strip_prefix("Error:"))
        .unwrap_or(&rendered)
        .trim_start();

    if rendered.is_empty() {
        "The command-line arguments are invalid.".to_owned()
    } else {
        rendered.to_owned()
    }
}

fn write_error(message: &str) {
    let message = normalize_line_breaks(message);
    let stderr_handle = io::stderr();
    let use_color = stderr_handle.is_terminal() && std::env::var_os("NO_COLOR").is_none();
    let mut stderr = stderr_handle.lock();

    if use_color {
        let _ = writeln!(stderr, "\x1b[31mError:\x1b[0m {message}");
    } else {
        let _ = writeln!(stderr, "Error: {message}");
    }
}

fn normalize_line_breaks(message: &str) -> String {
    let message = message.replace("\r\n", "\n").replace('\r', "\n");
    let mut normalized = String::with_capacity(message.len());
    let mut previous_was_newline = false;

    for character in message.trim().chars() {
        if character == '\n' {
            if !previous_was_newline {
                normalized.push('\n');
            }
            previous_was_newline = true;
        } else {
            normalized.push(character);
            previous_was_newline = false;
        }
    }

    normalized
}

fn strip_ansi_sequences(message: &str) -> String {
    let mut stripped = String::with_capacity(message.len());
    let mut characters = message.chars().peekable();

    while let Some(character) = characters.next() {
        if character == '\x1b' && characters.peek() == Some(&'[') {
            characters.next();
            for sequence_character in characters.by_ref() {
                if ('@'..='~').contains(&sequence_character) {
                    break;
                }
            }
        } else {
            stripped.push(character);
        }
    }

    stripped
}

fn run(cli: cli::Cli) -> Result<()> {
    match cli.command {
        cli::Command::Init { path } => commands::init::run(path),
        cli::Command::Destruct => commands::destruct::run(),
        cli::Command::Add {
            source,
            entries,
            link,
            rename,
            force,
        } => commands::add::run(source, entries, force, link, rename),
        cli::Command::Remove { entry } => commands::remove::run(&entry),
        cli::Command::Search { query } => commands::search::run(&query),
        cli::Command::Ls => commands::ls::run(),
    }
}
