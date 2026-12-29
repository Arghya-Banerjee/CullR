# Releasing Cullr

1. Bump `workspace.package.version` in the root `Cargo.toml`.
2. Move the relevant changelog entries into a release section dated for the release. Keep an empty Unreleased section above it.
3. On the Windows build machine, update and commit the lockfile before using a locked release build. For the first build, Cargo generates `Cargo.lock`.
4. Run the formatting check, Clippy, tests and release build from the repository root.

   ```powershell
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   cargo build --release
   Get-Item target\release\cullr.exe | Select-Object Length
   ```

5. Copy `target\release\cullr.exe` to a Windows x64 test folder. Follow the [Windows QA checklist](QA.md) and check the default startup, a folder open, one XMP edit, close and restart.
6. Measure five cold launches. Reboot between measurements or open roughly 2 GB of unrelated files before each run. Open the same local folder and record the **startup: first frame** and **startup: folder restored** lines from the log.

   ```powershell
   .\target\release\cullr.exe "<sample-folder>"
   Select-String -LiteralPath "$env:LOCALAPPDATA\Cullr\logs\cullr.log" -Pattern 'startup: first frame|startup: folder restored'
   ```

The running window uses a procedural icon. Windows Explorer's executable icon and version resource require additional release assets or resource configuration.
