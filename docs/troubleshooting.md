# Troubleshooting

[Home](../README.md) · [User guide](guide.md)

## The server key changed

1. Cancel the connection. A changed key can indicate a server rebuild, an address reassignment or an unexpected connection.
2. Ask the administrator through a separate trusted channel to confirm both the reason and the new full SHA256 fingerprint. If either is unclear, stop here.
3. After confirmation, disconnect every session for that address and port. Use **Forget password** on each saved login for that endpoint.
4. In **Known hosts**, select **Forget key** for that endpoint. Reconnect and compare the entire presented fingerprint again before accepting.

## Startup or sign-in fails

| Symptom | What to check |
| --- | --- |
| Profile in use or inaccessible | Close other TuxShell windows. Check access to the profile folder. The presence of `profile.lock` alone does not mean another process owns the lock. |
| Database or schema error | Close the app, preserve the profile folder and check which version last opened it. Avoid editing the database manually. |
| Hostname lookup or connection timeout | Check the address, separate port field, network and required VPN. Confirm the service is available with its administrator. |
| Handshake failed | Confirm that the endpoint offers SSH and compatible algorithms. See the [negotiation preferences](../src/config.rs). |
| Sign-in expired | Reconnect. The sign-in request has a five-minute deadline. |
| Cannot read private key | Select the private key rather than its public companion. Use an absolute local path to a nonempty UTF-8 key file up to 1 MiB. Check the key format and passphrase. |
| Authentication failed | Check the username and whether the server allows the selected password or key method. A successful key check verifies the server, not your account. |
| Saved password unavailable | Clear **Use saved password** and type the current password. Check Windows Credential Manager or unlock the default Linux keyring. Linux needs a session D-Bus and a Secret Service provider such as GNOME Keyring. If removal fails, unlock the keyring and try again. |
| Paste blocked | Use plain text, remove hidden controls and split large pastes. Review every line before confirming. |

For a reproducible bug, [open an issue](https://github.com/SharpNetOps/TuxShell/issues/new/choose) with the app version, operating system version, exact error and steps using fictional data. Keep passwords, private keys, internal addresses, database files and raw terminal output out of reports. Follow the [security policy](../SECURITY.md) for suspected vulnerabilities.
