# Contributing to CullR

Right now, CullR is **not accepting external code pull requests**. The best way to help improve the app is by opening a GitHub Issue with bug reports, untested camera/RAW formats, or workflow ideas.

## Reporting Bugs & Requesting Features

Use the bug report or feature request template in **GitHub Issues**.

* **Format or XMP reports:** Include your OS and CullR versions, camera model and file extension, and the exact result you observed.
* **Lightroom reports:** Include the Lightroom Classic version and whether its catalog already contained the file.
* **Privacy:** Keep private photos, sidecars with personal information, and local build output out of public issues.
* **Security vulnerabilities:** Use [private reporting](SECURITY.md) instead of opening a public issue.

## Pull Requests & Forks

External pull requests are currently closed while the project is actively maintained solo. You are welcome to fork the repository under its existing license to experiment or build your own copy.

If you spot a bug or have an idea for a fix, please open an issue describing what happens and what you'd expect instead rather than submitting a PR.

## Building From Source (Optional)

If you want to build or test CullR locally on Windows x64, install the Rust toolchain, Visual Studio 2022 Build Tools with **Desktop development with C++**, and a Windows SDK. See the [architecture map](ARCHITECTURE.md) for crate responsibilities.

From the repository root, you can run the same checks used by CI:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

For manual desktop testing, see the [Windows QA checklist](docs/QA.md). Reference docs for [compatibility](docs/COMPATIBILITY.md), the [changelog](CHANGELOG.md), and the [Pages guide](docs/PAGES.md) are also in the repository.

## License

CullR is dual-licensed under [MIT](LICENSE-MIT) and [Apache 2.0](LICENSE-APACHE). Any future contributions intentionally submitted for inclusion in CullR, unless explicitly stated otherwise, are dual-licensed under the same terms without additional conditions.
