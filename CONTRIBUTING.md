# Contributing to Cullr

Use GitHub Issues for reproducible bugs and feature requests. Before opening a pull request for a larger change, describe the workflow it improves so the implementation can stay focused.

## Development

Use Windows x64 with the Rust toolchain, Visual Studio 2022 Build Tools with **Desktop development with C++**, and a Windows SDK. See the [architecture map](ARCHITECTURE.md) for crate responsibilities.

From the repository root, run the same checks as CI.

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Use the [Windows QA checklist](docs/QA.md) for desktop, filesystem or packaging changes. Add small, generated fixtures when a test needs image data. Keep private photos, sidecars with personal information, and local build output out of contributions.

In a pull request, describe the user-visible change, link related issues, and list the checks you ran. Include a screenshot when the appearance changes.

Unless you explicitly state otherwise, contributions intentionally submitted for inclusion in Cullr, as defined in the Apache-2.0 license, are dual-licensed under [MIT](LICENSE-MIT) and [Apache 2.0](LICENSE-APACHE), without additional terms or conditions.
