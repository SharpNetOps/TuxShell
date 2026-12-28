# Third-party software

TuxShell's [MIT license](../LICENSE) covers the project code. Dependencies and bundled resources retain their own licenses.

The [Rust release tool](../xtask/src/notices.rs) reads Cargo's build messages and locked package metadata. It writes `THIRD-PARTY-NOTICES.txt` into each package with a package index, declared license expressions and collected license texts. Identical texts can be shared across packages. Build tools can appear in the index. The development test suite is not part of the executable.

Review the generated file when dependencies change. In particular, check the bundled SQLite sources from `libsqlite3-sys`, the notices shipped with `ring` and the font notices in `epaint_default_fonts`. System fonts loaded from the operating system at runtime are not copied into the archive.

To inspect the normal Windows dependency tree from the repository root, run the following command.

```powershell
cargo tree --locked --target x86_64-pc-windows-msvc --edges normal
```
