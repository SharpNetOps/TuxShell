# ![TuxShell](docs/images/tuxshell-banner.svg)

[![Rust](https://img.shields.io/badge/rust-stable-orange?logo=rust)](https://rust-lang.org)
[![Windows build and tests](https://github.com/SharpNetOps/TuxShell/actions/workflows/windows.yml/badge.svg?branch=main)](https://github.com/SharpNetOps/TuxShell/actions/workflows/windows.yml)
[![Linux build and tests](https://github.com/SharpNetOps/TuxShell/actions/workflows/linux.yml/badge.svg?branch=main)](https://github.com/SharpNetOps/TuxShell/actions/workflows/linux.yml)
[![License MIT](https://img.shields.io/badge/license-MIT-bc3524)](LICENSE)

TuxShell is an SSH client for Windows and Linux written in Rust. Keep a searchable list of servers, verify their identities and work in several terminal tabs in one window.

[Releases](https://github.com/SharpNetOps/TuxShell/releases) · [User guide](docs/guide.md) · [Troubleshooting](docs/troubleshooting.md) · [Changelog](CHANGELOG.md)

![TuxShell's Hosts view with one favorite and four fictional servers](docs/images/hosts.png)

## Install on Windows x64

1. Download the Windows x64 ZIP from [Releases](https://github.com/SharpNetOps/TuxShell/releases). If no package is available, [build from source](#build-from-source).
2. Extract the ZIP and open `TuxShell.exe`. No installer is needed. The profile lives under `%LOCALAPPDATA%\TuxShell Rust`.

## Install on Linux x86_64

Download the package for your distribution. From the download directory run the matching command.

| Distribution | Install version 0.4.0 |
| --- | --- |
| Ubuntu 24.04 | `sudo apt install ./tuxshell_0.4.0-1_amd64.deb` |
| Fedora | `sudo dnf install ./tuxshell-0.4.0-1.x86_64.rpm` |
| Arch Linux | `sudo pacman -U ./tuxshell-0.4.0-1-x86_64.pkg.tar.zst` |

Launch **TuxShell** from the desktop menu or run `tuxshell`. Use a graphical session with OpenGL and a working desktop portal for file selection. To remember passwords, enable a Secret Service provider such as GNOME Keyring in your login session. Without one you can still enter passwords each time or use SSH keys.

## Open your first terminal

Choose **Add host** and enter a hostname or IP address, port and username. Select **Password** or **Private key file**, then choose **Save and connect**.

On first use, compare the **entire SHA256 fingerprint** with one you obtained independently from the server administrator. Cancel if you cannot confirm it. If it matches, check the verification box, choose **Trust and continue**, then sign in.

- **Hosts** searches names, addresses, ports and usernames. Star a server to pin it in **Favorites**.
- **Terminal** keeps sessions in separate tabs. Use Ctrl+Tab to switch and Ctrl+Shift+V to paste. TuxShell asks before pasting multiple lines.
- **Known hosts** lists verified keys by address and port. A changed key blocks sign-in. [Review the change](docs/troubleshooting.md#the-server-key-changed) before reconnecting.

Saved passwords are optional and use Windows Credential Manager or Linux Secret Service. The local SQLite database contains server details and key paths. See [local data and removal](docs/guide.md#local-data-and-removal).

## Build from source

On Linux install stable Rust, a C compiler, pkg-config and libsecret development files. On Ubuntu run `sudo apt install build-essential pkg-config libsecret-1-dev`, then run `cargo run --locked` in the repository.

On Windows install the stable MSVC toolchain with [rustup](https://rustup.rs/) and **Desktop development with C++** in Visual Studio Build Tools, including a Windows SDK. Run these commands in PowerShell.

```powershell
git clone https://github.com/SharpNetOps/TuxShell.git
Set-Location TuxShell
cargo run --locked
```

For an optimized executable, run `cargo build --release --locked`. The default output is `target\release\tuxshell.exe`. Linux produces `target/release/tuxshell`. SQLite builds from source.

For distribution follow the [packaging instructions](docs/releasing.md) to include third-party notices and check for local paths.

## Project

- [Contribute](CONTRIBUTING.md) · [Code of conduct](CODE_OF_CONDUCT.md) · [Architecture](docs/architecture.md)
- [Report a bug](https://github.com/SharpNetOps/TuxShell/issues/new/choose) · [Report a security issue privately](SECURITY.md)
- [Create a release](docs/releasing.md) · [Third-party notices](docs/third-party.md)

TuxShell is distributed under the [MIT License](LICENSE). Copyright © 2026 SharpNetOps.
