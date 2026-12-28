<p align="center">
  <img src="docs/figures/logo.svg" alt="binage logo" width="160px"/>
  <br>binage = <strong>bin</strong>ary ma<strong>nager</strong>
</p>

A tiny cross-platform manager for portable binaries, enabling convenient management of standalone executables and self-contained application folders through intuitive commands.

## Features

- **Binary installation**: Install standalone executables into a centralized directory (`bin/`)
- **Package management**: Install application directories and expose selected executables as commands
- **Cross-platform launchers**: Use Unix symlinks or native Windows `.exe` launchers
- **Conflict prevention**: Refuse to overwrite existing files or commands
- **Safe removal**: Verify file ownership before deleting managed files

## Install

You can directly download pre-built versions from the [Releases Page](https://github.com/niooh/binage/releases/) to try out the tool.

We also recommend building from source for the best compatibility:

```sh
cargo build --release
# Get `target/release/binage` (Windows: `binage.exe`).
```

or use a PowerShell script in Windows:

```powershell
./scripts/install.ps1
```

## Quick start

```sh
binage init
binage add ./portable-tool
binage ls
# All commands are easy to understand for users of Git, npm, and Scoop ...
```

`init` creates the install root and adds its `bin/` directory to your PATH once.
Open a new terminal afterwards. The root defaults to `~/.local/binage`
(`%LOCALAPPDATA%\binage` on Windows) and is fixed by the first `init`.

## Commands

| Command | Description |
| --- | --- |
| `init [--path DIR]` | Create the install root and configure PATH. `--path` applies to the first init only. |
| `add <FILE>` | Copy a single executable into `bin/`. |
| `add <DIR> -e <FILES>` | Copy a directory into `packages/` and register one command per entry. |
| `ls / list` | List installed commands. |
| `remove <NAME>` | Remove a command by name. |
| `search <NAME>` | Search installed commands by partial name. |
| `destruct` | Remove the binage installation, including its managed files and PATH entry. |

## Limitations

- Dependencies are not resolved automatically.
- Updates and upgrades should be handled manually.
