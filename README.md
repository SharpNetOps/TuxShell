# TuxShell

[![Rust](https://img.shields.io/badge/rust-stable-orange?logo=rust)](https://rust-lang.org)
[![Windows build and tests](https://github.com/SharpNetOps/TuxShell/actions/workflows/windows.yml/badge.svg?branch=main)](https://github.com/SharpNetOps/TuxShell/actions/workflows/windows.yml)
[![License MIT](https://img.shields.io/badge/license-MIT-bc3524)](LICENSE)

TuxShell is a Windows SSH client written in Rust. Keep a searchable list of servers, verify their identities and work in several terminal tabs in one window.

[Windows releases](https://github.com/SharpNetOps/TuxShell/releases) · [User guide](docs/guide.md) · [Troubleshooting](docs/troubleshooting.md) · [Changelog](CHANGELOG.md)

![TuxShell's Hosts view with one favorite and four fictional servers](docs/images/hosts.png)

## Install on Windows x64

1. Download the Windows x64 ZIP from [Releases](https://github.com/SharpNetOps/TuxShell/releases). If no package is available, [build from source](#build-from-source).
2. Extract the ZIP and open `TuxShell.exe`. No installer is needed. The profile lives under `%LOCALAPPDATA%\TuxShell Rust`.

## Open your first terminal

Choose **Add host** and enter a hostname or IP address, port and username. Select **Password** or **Private key file**, then choose **Save and connect**.

On first use, compare the **entire SHA256 fingerprint** with one you obtained independently from the server administrator. Cancel if you cannot confirm it. If it matches, check the verification box, choose **Trust and continue**, then sign in.

- **Hosts** searches names, addresses, ports and usernames. Star a server to pin it in **Favorites**.
- **Terminal** keeps sessions in separate tabs. Use Ctrl+Tab to switch and Ctrl+Shift+V to paste. TuxShell asks before pasting multiple lines.
- **Known hosts** lists verified keys by address and port. A changed key blocks sign-in. [Review the change](docs/troubleshooting.md#the-server-key-changed) before reconnecting.

Saved passwords are optional and use Windows Credential Manager. The local SQLite database contains server details and key paths. See [local data and removal](docs/guide.md#local-data-and-removal).

## Build from source

Install the stable MSVC toolchain with [rustup](https://rustup.rs/) and **Desktop development with C++** in Visual Studio Build Tools, including a Windows SDK. Run these commands in PowerShell.

```powershell
git clone https://github.com/SharpNetOps/TuxShell.git
Set-Location TuxShell
cargo run --locked
```

For an optimized executable, run `cargo build --release --locked`. The default output is `target\release\tuxshell.exe`. SQLite builds from source. Windows x64 is the release target.

For distribution, run `cargo run --locked -p xtask` or use the [Windows workflow](https://github.com/SharpNetOps/TuxShell/actions/workflows/windows.yml). Both create a ZIP with third-party notices and check for local paths. A normal build on a fresh checkout can contain local paths, so use the packaged ZIP when sharing.

## Project

- [Contribute](CONTRIBUTING.md) · [Code of conduct](CODE_OF_CONDUCT.md) · [Architecture](docs/architecture.md)
- [Report a bug](https://github.com/SharpNetOps/TuxShell/issues/new/choose) · [Report a security issue privately](SECURITY.md)
- [Create a release](docs/releasing.md) · [Third-party notices](docs/third-party.md)

TuxShell is distributed under the [MIT License](LICENSE). Copyright © 2026 SharpNetOps.
