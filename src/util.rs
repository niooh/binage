use anyhow::{bail, Context, Result};
use std::{
    fs,
    io::{self, Write},
    path::{Component, Path, PathBuf},
};

/// Describe an I/O error without exposing platform-specific system text.
pub fn describe_io_error(error: &io::Error) -> &'static str {
    match error.kind() {
        io::ErrorKind::NotFound => "The requested file or directory could not be found.",
        io::ErrorKind::PermissionDenied => "Permission was denied.",
        io::ErrorKind::AlreadyExists => "A file or directory already exists.",
        io::ErrorKind::InvalidInput => "The operation received invalid input.",
        io::ErrorKind::InvalidData => "The file contains invalid data.",
        io::ErrorKind::UnexpectedEof => "The file ended unexpectedly.",
        io::ErrorKind::WriteZero => "The operation could not write all required data.",
        _ => "An I/O operation failed.",
    }
}

/// Return the outermost context or a readable description for a bare I/O error.
pub fn describe_error(error: &anyhow::Error) -> String {
    if error.chain().count() == 1 {
        if let Some(io_error) = error.downcast_ref::<io::Error>() {
            return describe_io_error(io_error).to_owned();
        }
    }

    error.to_string()
}

/// Ask whether an existing installation should be overwritten.
pub fn confirm_overwrite() -> Result<bool> {
    print!("Overwrite existing installation? [y/N] ");
    io::stdout().flush()?;

    let mut input = String::new();
    io::stdin().read_line(&mut input)?;

    Ok(matches!(input.trim(), "y" | "Y"))
}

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
        .with_context(|| format!("Could not inspect the executable: {}.", path.display()))?;
    let mut permissions = metadata.permissions();
    permissions.set_mode(permissions.mode() | 0o100);

    fs::set_permissions(path, permissions)
        .with_context(|| format!("Could not set executable permissions: {}.", path.display()))?;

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
            bail!(
                "The entry name is already occupied at {}.",
                candidate.display()
            );
        }
    }

    Ok(())
}

#[cfg(unix)]
pub fn check_entry_available(bin_dir: &Path, name: &str) -> Result<()> {
    let candidate = bin_dir.join(name);

    if path_occupied(&candidate) {
        bail!(
            "The entry name is already occupied at {}.",
            candidate.display()
        );
    }

    Ok(())
}

/// Validate that `value` is a single normal path component.
pub fn validate_single_component(value: &str) -> Result<()> {
    let path = Path::new(value);

    if value.is_empty()
        || path.components().count() != 1
        || !matches!(path.components().next(), Some(Component::Normal(_)))
    {
        bail!("The managed path `{value}` is invalid.");
    }

    Ok(())
}

/// Compute the on-disk launcher path for a command name.
pub fn launcher_path(bin_dir: &Path, name: &str) -> PathBuf {
    #[cfg(windows)]
    {
        bin_dir.join(format!("{name}.exe"))
    }

    #[cfg(not(windows))]
    {
        bin_dir.join(name)
    }
}

#[derive(Debug, Clone, Copy)]
pub enum BinaryTarget<'a> {
    Managed(&'a str),
    External(&'a Path),
}

/// Classify a manifest binary value.
pub fn binary_target(value: &str) -> Result<BinaryTarget<'_>> {
    if is_external_binary(value) {
        return Ok(BinaryTarget::External(Path::new(value)));
    }

    validate_single_component(value)?;
    Ok(BinaryTarget::Managed(value))
}

/// Return whether a manifest binary value is an external absolute path.
pub fn is_external_binary(value: &str) -> bool {
    Path::new(value).is_absolute()
}

/// Strip the Windows verbatim prefix from a canonical path.
pub fn normalize_canonical_path(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        let value = path.to_string_lossy();

        if let Some(rest) = value.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{rest}"));
        } else if let Some(rest) = value.strip_prefix(r"\\?\") {
            return PathBuf::from(rest);
        }
    }

    path.to_path_buf()
}

/// Verify that an external launcher points to the recorded target.
pub fn validate_external_launcher(launcher: &Path, recorded: &Path, bin_dir: &Path) -> Result<()> {
    let metadata = fs::symlink_metadata(launcher)?;

    #[cfg(unix)]
    {
        if !metadata.file_type().is_symlink() {
            bail!(
                "Cannot manage a launcher that is not a symbolic link: {}.",
                launcher.display()
            );
        }

        let link_target = fs::read_link(launcher).with_context(|| {
            format!(
                "Could not read the launcher symbolic link: {}.",
                launcher.display()
            )
        })?;

        let resolved = if link_target.is_absolute() {
            lexical_normalize(&link_target)?
        } else {
            lexical_normalize(&bin_dir.join(link_target))?
        };

        if resolved != recorded {
            bail!(
                "The launcher points to a different file: {}.",
                launcher.display()
            );
        }
    }

    #[cfg(windows)]
    {
        if !metadata.file_type().is_file() {
            bail!(
                "Cannot manage a launcher that is not a regular file: {}.",
                launcher.display()
            );
        }

        let target = crate::shim::read_target(launcher).with_context(|| {
            format!(
                "Could not validate the binage launcher: {}.",
                launcher.display()
            )
        })?;

        if target != recorded {
            bail!(
                "The launcher points to a different file: {}.",
                launcher.display()
            );
        }
    }

    #[cfg(windows)]
    let _ = bin_dir;

    Ok(())
}

/// Normalize a path lexically without requiring the final target to exist.
#[cfg(unix)]
pub fn lexical_normalize(path: &Path) -> Result<PathBuf> {
    let mut result = PathBuf::new();

    for component in path.components() {
        match component {
            Component::Prefix(prefix) => result.push(prefix.as_os_str()),
            Component::RootDir => result.push(component.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                if !result.pop() {
                    bail!("Cannot normalize a path that escapes its root.");
                }
            }
            Component::Normal(part) => result.push(part),
        }
    }

    Ok(result)
}
