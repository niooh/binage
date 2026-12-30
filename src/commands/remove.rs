use anyhow::{bail, Context, Result};
use std::{fs, io, path::Path};

use crate::{
    config::{self, root_from_manifest},
    manifest::Manifest,
    util,
};

/// Remove an installed command or package entry.
pub fn run(name: &str) -> Result<()> {
    if name == "binage" {
        bail!("The binage executable cannot be removed.");
    }
    if name.is_empty() || name.contains('/') || name.contains('\\') {
        bail!("The command name `{name}` is invalid.");
    }

    let root = root_from_manifest()?;
    let bin_dir = root.join("bin");
    let packages_dir = root.join("packages");
    let manifest_path = root.join(config::MANIFEST_FILE);

    let mut manifest = Manifest::load(&manifest_path)?;

    if let Some(value) = manifest.binaries.get(name) {
        match util::binary_target(value)? {
            util::BinaryTarget::Managed(file_name) => {
                let binary_path = bin_dir.join(file_name);

                #[cfg(unix)]
                let alias_path = bin_dir.join(name);

                #[cfg(unix)]
                let remove_alias =
                    alias_path != binary_path && is_managed_binary_alias(&alias_path, &binary_path)?;

                manifest.binaries.remove(name);
                manifest.save(&manifest_path)?;

                remove_regular_file_if_present(&binary_path)?;

                #[cfg(unix)]
                if remove_alias {
                    fs::remove_file(&alias_path).with_context(|| {
                        format!(
                            "Could not remove the command alias: {}.",
                            alias_path.display()
                        )
                    })?;
                }

                println!("Removed command `{name}`.");
            }
            util::BinaryTarget::External(recorded) => {
                let launcher = util::launcher_path(&bin_dir, name);
                let launcher_exists = match fs::symlink_metadata(&launcher) {
                    Ok(_) => {
                        util::validate_external_launcher(&launcher, recorded, &bin_dir)?;
                        true
                    }
                    Err(error) if error.kind() == io::ErrorKind::NotFound => false,
                    Err(error) => {
                        return Err(error).with_context(|| {
                            format!("Could not inspect the launcher: {}.", launcher.display())
                        });
                    }
                };

                manifest.binaries.remove(name);
                manifest.save(&manifest_path)?;

                if launcher_exists {
                    fs::remove_file(&launcher).with_context(|| {
                        format!("Could not remove the launcher: {}.", launcher.display())
                    })?;
                }

                println!("Removed command `{name}`.");
            }
        }

        return Ok(());
    }

    let package_name = manifest
        .packages
        .iter()
        .find_map(|(package_name, package)| {
            package
                .entries
                .contains_key(name)
                .then(|| package_name.clone())
        });

    let Some(package_name) = package_name else {
        bail!("No installed command or package entry named `{name}` was found.");
    };

    let package = manifest
        .packages
        .get(&package_name)
        .context("The package record disappeared unexpectedly.")?;

    let launcher_path = util::launcher_path(&bin_dir, name);

    // Validate ownership before changing the manifest.
    let launcher_exists = validate_managed_launcher(&launcher_path, &bin_dir, &packages_dir)?;

    util::validate_single_component(&package_name)?;
    let package_directory = packages_dir.join(&package_name);

    let package_is_empty = package.entries.len() == 1;

    if package_is_empty {
        manifest.packages.remove(&package_name);
    } else if let Some(package_record) = manifest.packages.get_mut(&package_name) {
        package_record.entries.remove(name);
    }

    // Persist the manifest first. If filesystem cleanup later fails,
    // the command is no longer registered and any leftover file is an orphan.
    manifest.save(&manifest_path)?;

    if launcher_exists {
        fs::remove_file(&launcher_path).with_context(|| {
            format!(
                "Could not remove the launcher: {}.",
                launcher_path.display()
            )
        })?;
    }

    if package_is_empty {
        remove_package_directory_if_present(&package_directory)?;
    }

    println!("Removed command `{name}` from package `{package_name}`.");
    Ok(())
}

/// Validate that an existing launcher belongs to binage.
///
/// Returns false if the launcher does not exist.
fn validate_managed_launcher(launcher: &Path, bin_dir: &Path, packages_dir: &Path) -> Result<bool> {
    let metadata = match fs::symlink_metadata(launcher) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(false);
        }
        Err(error) => {
            return Err(error).with_context(|| {
                format!("Could not inspect the launcher: {}.", launcher.display())
            });
        }
    };

    #[cfg(unix)]
    {
        if !metadata.file_type().is_symlink() {
            bail!(
                "Cannot remove a launcher that is not a symbolic link: {}.",
                launcher.display()
            );
        }

        let link_target = fs::read_link(launcher).with_context(|| {
            format!(
                "Could not read the launcher symbolic link: {}.",
                launcher.display()
            )
        })?;

        let resolved_target = if link_target.is_absolute() {
            util::lexical_normalize(&link_target)?
        } else {
            util::lexical_normalize(&bin_dir.join(link_target))?
        };

        let packages_root = fs::canonicalize(packages_dir).with_context(|| {
            format!(
                "Could not resolve the package directory: {}.",
                packages_dir.display()
            )
        })?;

        if !resolved_target.starts_with(&packages_root) {
            bail!(
                "The launcher points outside the package directory and cannot be removed: {}.",
                launcher.display()
            );
        }

        Ok(true)
    }

    #[cfg(windows)]
    {
        if !metadata.file_type().is_file() {
            bail!(
                "Cannot remove a launcher that is not a regular file: {}.",
                launcher.display()
            );
        }

        // Read the embedded target path.
        let relative_target = crate::shim::read_target(launcher).with_context(|| {
            format!(
                "Could not validate the binage shim: {}.",
                launcher.display()
            )
        })?;

        let root = bin_dir
            .parent()
            .context("The bin directory has no parent directory.")?;

        let resolved_target = root.join(relative_target);

        if !resolved_target.starts_with(packages_dir) {
            bail!(
                "Cannot remove a shim that points outside the packages directory: {}.",
                launcher.display()
            );
        }

        Ok(true)
    }
}

/// Check whether the Unix extensionless alias points to the installed binary.
#[cfg(unix)]
fn is_managed_binary_alias(alias: &Path, binary: &Path) -> Result<bool> {
    let metadata = match fs::symlink_metadata(alias) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(false);
        }
        Err(error) => return Err(error.into()),
    };

    if !metadata.file_type().is_symlink() {
        bail!(
            "Cannot remove a command alias that is not a symbolic link: {}.",
            alias.display()
        );
    }

    let target = fs::read_link(alias)
        .with_context(|| format!("Could not read the command alias: {}.", alias.display()))?;

    let expected = fs::canonicalize(binary).with_context(|| {
        format!(
            "Could not resolve the installed binary: {}.",
            binary.display()
        )
    })?;

    let actual = if target.is_absolute() {
        fs::canonicalize(&target)
    } else {
        fs::canonicalize(
            alias
                .parent()
                .context("The command alias has no parent directory.")?
                .join(target),
        )
    }
    .with_context(|| {
        format!(
            "Could not resolve the command alias target: {}.",
            alias.display()
        )
    })?;

    if actual != expected {
        bail!(
            "Cannot remove a command alias that points to a different file: {}.",
            alias.display()
        );
    }

    Ok(true)
}

fn remove_regular_file_if_present(path: &Path) -> Result<()> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(());
        }
        Err(error) => return Err(error.into()),
    };

    if !metadata.file_type().is_file() {
        bail!(
            "Cannot remove an installed binary that is not a regular file: {}.",
            path.display()
        );
    }

    fs::remove_file(path)
        .with_context(|| format!("Could not remove the installed binary: {}.", path.display()))
}

fn remove_package_directory_if_present(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            if !metadata.file_type().is_dir() {
                bail!(
                    "Cannot remove a package path that is not a directory: {}.",
                    path.display()
                );
            }

            fs::remove_dir_all(path).with_context(|| {
                format!(
                    "Could not remove the package directory: {}.",
                    path.display()
                )
            })
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}
