#[cfg(windows)]
#[path = "format.rs"]
mod format;

#[cfg(windows)]
fn main() {
    match run() {
        Ok(code) => std::process::exit(code),
        Err(error) => {
            use std::io::IsTerminal;

            let detail = error.to_string();
            let punctuation = if detail.ends_with('.')
                || detail.ends_with('!')
                || detail.ends_with('?')
            {
                ""
            } else {
                "."
            };

            if std::io::stderr().is_terminal()
                && std::env::var_os("NO_COLOR").is_none()
            {
                eprintln!("\x1b[31mError:\x1b[0m {detail}{punctuation}");
            } else {
                eprintln!("Error: {detail}{punctuation}");
            }
            std::process::exit(1);
        }
    }
}

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn run() -> Result<i32, Box<dyn std::error::Error>> {
    use std::{env, process::Command};

    // Locate this shim executable.
    let shim_path = env::current_exe()
        .map_err(|_| "Could not locate the shim executable.")?;

    let relative_target = format::read_target(&shim_path).map_err(|_| {
        format!(
            "Could not read the target path from the shim: {}.",
            shim_path.display()
        )
    })?;

    // bin/<entry>.exe -> bin -> binage root.
    let bin_dir = shim_path
        .parent()
        .ok_or("The shim executable has no parent directory.")?;

    let root = bin_dir
        .parent()
        .ok_or("The binage installation root could not be determined.")?;

    let target = root.join(relative_target);

    if !target.is_file() {
        return Err(
            format!("The target executable does not exist: {}.", target.display()).into(),
        );
    }

    // Forward arguments and inherit standard streams.
    let status = Command::new(&target)
        .args(env::args_os().skip(1))
        .status()
        .map_err(|_| {
            format!(
                "Could not start the target executable: {}.",
                target.display()
            )
        })?;

    Ok(status.code().unwrap_or(1))
}
