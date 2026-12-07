use anyhow::{bail, Context, Result};
use std::{fs, io, path::Path};

/// Return the command name for an executable entry.
///
/// Only .exe is treated as a platform executable suffix.
/// Other extensions are preserved.
pub fn command_name(path: &Path) -> Result<String> {
    let file_name = path
        .file_name()
        .context("The entry has no filename.")?
        .to_string_lossy()
        .into_owned();

    if file_name.is_empty()
        || file_name == "."
        || file_name == ".."
        || file_name.contains('/')
        || file_name.contains('\\')
    {
        bail!("The entry name is invalid.");
    }

    let name = if file_name.to_ascii_lowercase().ends_with(".exe") {
        file_name[..file_name.len() - 4].to_string()
    } else {
        file_name
    };

    if name.is_empty() {
        bail!("The entry name cannot be empty.");
    }

    Ok(name)
}

/// Ensure that the current file owner can execute an installed command.
#[cfg(unix)]
pub fn ensure_executable(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;

    let metadata = fs::metadata(path)
        .with_context(|| {
            format!("Could not inspect the executable: {}.", path.display())
        })?;
    let mut permissions = metadata.permissions();
    permissions.set_mode(permissions.mode() | 0o100);

    fs::set_permissions(path, permissions)
        .with_context(|| {
            format!("Could not set executable permissions: {}.", path.display())
        })?;

    Ok(())
}

#[cfg(not(unix))]
pub fn ensure_executable(_path: &Path) -> Result<()> {
    Ok(())
}

/// Copy a file without overwriting an existing destination.
pub fn copy_file(source: &Path, destination: &Path) -> Result<()> {
    let metadata = fs::symlink_metadata(source)?;

    if !metadata.file_type().is_file() {
        bail!("The source is not a regular file: {}.", source.display());
    }

    let result = (|| -> Result<()> {
        let mut input = fs::File::open(source)?;
        let mut output = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(destination)
            .with_context(|| {
                format!(
                    "The destination already exists or could not be created: {}.",
                    destination.display()
                )
            })?;

        io::copy(&mut input, &mut output)?;
        drop(output);

        fs::set_permissions(destination, metadata.permissions())?;
        Ok(())
    })();

    if result.is_err() {
        let _ = fs::remove_file(destination);
    }

    result
}

/// Recursively copy a directory without overwriting.
pub fn copy_dir(source: &Path, destination: &Path) -> Result<()> {
    let source_metadata = fs::symlink_metadata(source)?;

    if !source_metadata.file_type().is_dir() {
        bail!("The source is not a directory.");
    }

    fs::create_dir(destination)?;

    let result = (|| -> Result<()> {
        for item in fs::read_dir(source)? {
            let item = item?;
            let from = item.path();
            let to = destination.join(item.file_name());

            let metadata = fs::symlink_metadata(&from)?;
            let file_type = metadata.file_type();

            if file_type.is_symlink() {
                bail!("Symbolic links are not supported: {}.", from.display());
            }

            if file_type.is_dir() {
                copy_dir(&from, &to)?;
            } else if file_type.is_file() {
                copy_file(&from, &to)?;
            } else {
                bail!("The filesystem entry is not supported: {}.", from.display());
            }
        }

        fs::set_permissions(destination, source_metadata.permissions())?;

        Ok(())
    })();

    if result.is_err() {
        let _ = fs::remove_dir_all(destination);
    }

    result
}

/// Check whether a path exists, including dangling symlinks.
pub fn path_occupied(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

/// Check Windows command-name conflicts.
///
/// Windows command lookup can resolve .COM, .EXE, .BAT and .CMD
/// even when the extension is omitted.
#[cfg(windows)]
pub fn check_entry_available(bin_dir: &Path, name: &str) -> Result<()> {
    for extension in ["", ".com", ".exe", ".bat", ".cmd"] {
        let candidate = bin_dir.join(format!("{name}{extension}"));

        if path_occupied(&candidate) {
            bail!("The entry name is already occupied at {}.", candidate.display());
        }
    }

    Ok(())
}

#[cfg(unix)]
pub fn check_entry_available(bin_dir: &Path, name: &str) -> Result<()> {
    let candidate = bin_dir.join(name);

    if path_occupied(&candidate) {
        bail!("The entry name is already occupied at {}.", candidate.display());
    }

    Ok(())
}
