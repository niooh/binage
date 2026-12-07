use anyhow::{bail, Context, Result};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

pub const MANIFEST_FILE: &str = "manifest.json";

pub fn default_root() -> Result<PathBuf> {
    #[cfg(windows)]
    {
        let base = env::var_os("LOCALAPPDATA")
            .context("The LOCALAPPDATA environment variable is not set.")?;

        return Ok(PathBuf::from(base).join("binage"));
    }

    #[cfg(not(windows))]
    {
        let home = env::var_os("HOME")
            .context("The HOME environment variable is not set.")?;

        return Ok(PathBuf::from(home).join(".local").join("binage"));
    }
}

/// Return the location of binage's installation-root pointer.
pub fn root_pointer_path() -> Result<PathBuf> {
    #[cfg(windows)]
    {
        let base = env::var_os("APPDATA")
            .or_else(|| env::var_os("LOCALAPPDATA"))
            .context("The APPDATA and LOCALAPPDATA environment variables are not set.")?;

        return Ok(PathBuf::from(base).join("binage").join("root.txt"));
    }

    #[cfg(not(windows))]
    {
        let home = env::var_os("HOME")
            .context("The HOME environment variable is not set.")?;

        return Ok(PathBuf::from(home)
            .join(".config")
            .join("binage")
            .join("root.txt"));
    }
}

pub fn configured_root() -> Result<Option<PathBuf>> {
    let pointer = root_pointer_path()?;

    if !pointer.is_file() {
        return Ok(None);
    }

    let value = fs::read_to_string(&pointer)
        .with_context(|| format!("Could not read {}.", pointer.display()))?;

    let value = value.trim();

    if value.is_empty() {
        bail!("The installation root pointer is empty.");
    }

    let root = PathBuf::from(value);

    if !root.is_absolute() {
        bail!("The installation root pointer must contain an absolute path.");
    }

    Ok(Some(root))
}

pub fn root_from_manifest() -> Result<PathBuf> {
    let root = match configured_root()? {
        Some(path) => path,
        None => default_root()?,
    };

    if root.join(MANIFEST_FILE).is_file() {
        return Ok(root);
    }

    bail!(
        "Binage is not initialized at {}. Run `binage init` first.",
        root.display()
    )
}

pub fn save_root_pointer(root: &Path) -> Result<()> {
    let pointer = root_pointer_path()?;

    if let Some(parent) = pointer.parent() {
        fs::create_dir_all(parent)?;
    }

    if !pointer.exists() {
        fs::write(&pointer, root.to_string_lossy().as_bytes())
            .with_context(|| format!("Could not write {}.", pointer.display()))?;
    }

    Ok(())
}

pub fn prepare_root(path: Option<PathBuf>) -> Result<PathBuf> {
    let root = path.unwrap_or(default_root()?);

    fs::create_dir_all(root.join("bin"))
        .with_context(|| format!("Could not create {}.", root.display()))?;

    fs::create_dir_all(root.join("packages"))?;

    let canonical =
        fs::canonicalize(&root)
            .with_context(|| format!("Could not resolve {}.", root.display()))?;

    #[cfg(windows)]
    let root = {
        let value = canonical.to_string_lossy();

        if let Some(rest) = value.strip_prefix(r"\\?\UNC\") {
            PathBuf::from(format!(r"\\{rest}"))
        } else if let Some(rest) = value.strip_prefix(r"\\?\") {
            PathBuf::from(rest)
        } else {
            canonical.clone()
        }
    };

    #[cfg(not(windows))]
    let root = canonical;

    Ok(root)
}
