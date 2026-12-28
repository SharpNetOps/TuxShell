# TuxShell user guide

[Home](../README.md) · [Troubleshooting](troubleshooting.md)

## Install on Linux x86_64

See the [installation commands](../README.md#install-on-linux-x86_64) for Ubuntu, Fedora and Arch. Launch `tuxshell` from a graphical session. Use UTF-8 paths for private keys.

## Install on Windows x64

Download the Windows x64 ZIP from the [project releases page](https://github.com/SharpNetOps/TuxShell/releases). Select **Extract All** in File Explorer, open the extracted folder and launch `TuxShell.exe`. Keep the documentation and notices alongside the executable.

## Add a server

The following example uses a fictional server. Replace it with one you have permission to access.

| Field | Example | Notes |
| --- | --- | --- |
| Display name | Build server | Leave blank to use the address. |
| Address | `build.example` | Enter a DNS name, IPv4 or IPv6 address. Keep the port separate. |
| Port | `22` | Valid range is 1–65535. |
| Username | `alex` | Use your account on the server. |
| Authentication | Password | For a key, choose **Private key file** and **Browse**. |

**Save host** adds the entry to the list. **Save and connect** also opens a session. Confirm the full server fingerprint through a separate trusted channel before accepting it. The login prompt follows verification. A key passphrase is needed only for an encrypted private key. The app does not save that passphrase.

To save a password after successful authentication, enable **Save password in the system credential store**. Leave it off on shared accounts. If a password changes, clear **Use saved password** and enter the current one.

## Manage hosts and sessions

- Search by name, address, port or username. The star toggles **Favorites**. Right-click a host or open its three-dot menu to edit, duplicate or remove it.
- A duplicate has a new ID and starts without the saved password or last connection time. To change login details on a saved account, choose **Forget password** first.
- Removing a host removes its saved password and leaves the server key in **Known hosts**. Different logins at the same address and port share that key.
- Opening another connection creates a tab. Selecting **Hosts** leaves active sessions running. Disconnecting or quitting can interrupt remote work.
- Collapse the sidebar with the button next to the title. The play or pause button changes the animation setting. Click or press Escape, Space or Enter to skip the intro.

## Terminal shortcuts

| Keys | Action |
| --- | --- |
| Ctrl+N / Ctrl+K | Add a host / focus search outside the terminal |
| Ctrl+Shift+H | Search all hosts |
| Ctrl+Tab / Ctrl+Shift+Tab | Next / previous tab |
| Ctrl+Shift+W | Close current terminal tab |
| Ctrl+Shift+C | Copy selected text |
| Ctrl+Shift+V or Shift+Insert | Paste |
| Ctrl+Plus / Ctrl+Minus / Ctrl+0 | Increase / decrease / reset text size |
| Shift+Page Up / Shift+Page Down | Scroll terminal history |
| F11 | Toggle full screen |

Drag to select text or right-click for clipboard actions. Plain Ctrl+C sends an interrupt to the remote terminal. Review pasted text before confirming. Even one trailing newline can run a command. TuxShell rejects pastes over 64 KiB and blocks certain hidden controls.

## Local data and removal

The Windows profile is `%LOCALAPPDATA%\TuxShell Rust`. Linux uses `$XDG_DATA_HOME/TuxShell Rust` or `~/.local/share/TuxShell Rust` when the variable is missing or relative. Only one running instance can hold its profile lock.

| Location | Contents |
| --- | --- |
| `hosts.sqlite` | Hostnames, usernames, ports, key paths, favorites, last connection times, verified server keys, saved-password flags and motion preference |
| `profile.lock` | File used to coordinate exclusive access |
| Windows Credential Manager or Linux Secret Service | Optional passwords under `TuxShell Rust/` entries tied to a host ID, endpoint, username and verified key |
| Your selected key file | Private key material remains at the selected location |

Treat the SQLite file as sensitive. The app does not encrypt this database. Never attach it to a public report. The C++ edition has a separate profile with no automatic migration.

**Update or back up.** Disconnect and close TuxShell. Copy the profile folder to a protected location before updating. Extract the new release into a separate folder. A profile backup excludes system keyring entries and external private keys. Review restored server fingerprints before connecting.

**Uninstall.** Use **Forget password** for each saved login while the profile is available. Close TuxShell and remove the extracted application folder on Windows or uninstall `tuxshell` with your Linux package manager. To discard saved hosts and verified keys too, remove the profile folder after checking your backup. Removing the executable alone leaves the profile and credentials in place.
