# Changelog

## 0.4.0

- Added Linux x86_64 packages for Ubuntu, Fedora and Arch with desktop menu integration.
- Added optional Secret Service password storage through libsecret. Password removal runs in the background and preserves the saved reference on failure.
- Added private Linux profile permissions, XDG path selection, literal Unix key paths and DejaVu terminal metrics.
- Windows x64 keeps the existing profile, verified hosts and Credential Manager identifiers. No database migration is required.

## 0.3.1

- Updated bundled SQLite to fix CVE-2026-119375.

## 0.3.0

Windows x64 release candidate. See the [installation guide](README.md#install-on-windows-x64) and [release checklist](docs/releasing.md).

### Included

- Searchable hosts, favorites and multiple SSH terminal tabs.
- Password and private key authentication, optional Windows Credential Manager storage and server fingerprint verification.
- Terminal selection, scrollback, zoom and confirmation for multiline paste.

### Changed

- Applied a rust-red theme to the desktop interface, startup animation and application icon.
- Moved application settings from generated constants to Rust source. Profile location and database schema remain unchanged.
- UI tests find icon buttons by their labels and check the terminal size received by a local SSH server.

### Removed

- The development-only `--screenshot` and `--check-startup` launch options and the example window capture test.

### Distribution notes

The Rust edition uses its own profile and does not import the C++ edition's saved hosts automatically.
