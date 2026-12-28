# Contributing to TuxShell

Thanks for helping improve TuxShell. Read the [code of conduct](CODE_OF_CONDUCT.md) and [architecture overview](docs/architecture.md) before making changes.

## Choose a contribution

- **Bug:** check [existing issues](https://github.com/SharpNetOps/TuxShell/issues) and include minimal steps, expected behavior, actual behavior, operating system version and TuxShell version. Use fictional examples.
- **Feature:** describe the task you want to complete and how you handle it today. Discuss large UI changes or database migrations before implementation.
- **Security:** use the [private reporting process](SECURITY.md). Keep sensitive reproduction details out of public issues, pull requests and CI logs.
- **Documentation:** check commands and links against the current code. Use the exact English labels displayed in the app.

For Linux development see [building from source](README.md#build-from-source) and the [packaging guide](docs/releasing.md).

## Set up Windows development

Fork the repository, clone your fork and create a topic branch. Install the stable x64 MSVC Rust toolchain, Visual Studio Build Tools with **Desktop development with C++**, and a Windows SDK.

```powershell
git switch -c fix/describe-the-change
rustup component add rustfmt clippy
cargo run --locked
```

Running the app uses your regular profile. Automated tests use temporary profiles, test credentials and loopback SSH servers. Never use a production account or key as a test fixture.

## Before opening a pull request

```powershell
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo build --locked
git diff --check
```

1. Keep the patch focused. Add a regression test for behavior changes. For UI work, check the minimum 820 × 540 window and the default 1160 × 740 layout.
2. Keep server verification ahead of login. Cover cancellation and mismatch paths if you change session handling. Use fictional data in screenshots.
3. Commit `Cargo.lock` alongside intentional dependency changes. Explain new dependencies and update the [notice inventory](docs/third-party.md) if needed.
4. Update relevant guides and the changelog. Exclude executables, databases, private keys, credentials and build directories.
5. Explain what changed, how to reproduce it and which checks you ran. Mention any untested platform or workflow.

Contributions are submitted under the project's [MIT license](LICENSE). Only submit material you have the right to contribute.
