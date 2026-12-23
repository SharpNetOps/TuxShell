# Windows release checklist

The release consists of one Windows x64 ZIP. Packaging does not create a tag, push code or publish a GitHub Release.

## Prepare

1. Confirm the TuxShell version in [Cargo.toml](https://github.com/SharpNetOps/TuxShell/blob/main/Cargo.toml) and Cargo.lock. The UI and release tool read the application version from Cargo. Update [CHANGELOG.md](../CHANGELOG.md).
2. Review the [security policy](../SECURITY.md). Enable private vulnerability reporting in repository settings if available. Verify the reporting link from a non-maintainer account.
3. Review contributor permissions, asset provenance and [third-party notices](third-party.md). Check the diff and history for secrets and generated files. Use fictional hosts in the README image.
4. Run all [contribution checks](../CONTRIBUTING.md#before-opening-a-pull-request). Review the CI run for the release commit.

## Package

Run the following command at the repository root in an x64 MSVC Rust environment on Windows.

```powershell
cargo run --locked -p xtask
```

The [Rust release tool](../xtask/src/main.rs) builds TuxShell with the lockfile, remaps source paths, checks for local paths and the machine name, and packages only the listed files. The check cannot detect every kind of sensitive information. Review the resulting ZIP in `dist`, for example `TuxShell-v0.3.0-windows-x64.zip`. Do not upload the workspace, `target` or the whole `dist` folder.

The [Windows workflow](../.github/workflows/windows.yml) also packages a manual run or a version tag after tests pass. Prefer the hosted runner for public releases to keep local machine data separate. Download the workflow artifact and extract its outer container. A tag must match the Cargo version exactly, including the leading `v`.

## Review and publish

- Extract into a fresh folder. Check the icon, version, help files, licenses and contents of the notices file.
- In a disposable Windows account, start the extracted application. Check the empty host list, create a fictional host, restart and verify persistence. Test a connection only with a server and credentials reserved for testing. Review key verification, resize, paste confirmation, disconnect and cleanup.
- From the reviewed commit create the matching tag and a draft in [GitHub Releases](https://github.com/SharpNetOps/TuxShell/releases). Use the changelog for the description. Include Windows x64 and any migration notes. Attach only the ZIP. GitHub's automatic source archives do not include the built program.
- Download the draft ZIP, test it again and publish only after review. Keep binaries and profiles out of Git.
