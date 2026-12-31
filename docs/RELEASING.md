# Releasing CullR

The release consists of a portable ZIP, a per-user Windows installer, and SHA-256 checksums. The ZIP includes the same `cullr.exe` that the installer installs.

## Release v0.2.1

| GitHub field | Value |
| --- | --- |
| PR base | `main` |
| PR head | `feat/survey-mode` |
| Tag | `v0.2.1` |
| Target | The commit on `main` used to build and verify the packages |
| Release title | `Cullr v0.2.1` |
| Release description | [Copy the v0.2.1 release notes](release-notes/v0.2.1.md) |
| Release status | Draft until the final download assets pass Windows QA |
| Release assets | `Cullr-Setup-x64.exe`, `Cullr-Portable-x64.zip`, `SHA256SUMS.txt` |

Open the release PR from `feat/survey-mode` into `main`. Run the locked checks and the [Survey and Windows folder checks](QA.md#v021-release-checks) on the PR. Merge after verification. Record the actual release date beside `[0.2.1]` in `CHANGELOG.md` when the publishing date is set and commit it before packaging. Build the packages from the exact commit on `main` that will carry the tag.

## First public release reference

| GitHub field | Value for the first release |
| --- | --- |
| Repository | `<owner>/Cullr` |
| Repository description | Native Windows RAW photo viewer and culling tool with XMP sidecars |
| Suggested topics | `rust`, `windows`, `photography`, `photo-culling`, `raw`, `xmp` |
| Tag | `v0.1.0` |
| Target | The exact commit on `main` used to build and verify the packages |
| Release title | `CullR v0.1.0` |
| Release description | [Copy the first-release notes](release-notes/v0.1.0.md) |
| Release status | Draft until the final download assets have passed Windows QA |
| Release assets | `Cullr-Setup-x64.exe`, `Cullr-Portable-x64.zip`, `SHA256SUMS.txt` |

## Prepare the release on Windows x64

Use Visual Studio 2022 Build Tools with **Desktop development with C++** and a Windows SDK, Rust stable 1.95 or newer with the `x86_64-pc-windows-msvc` target, [Inno Setup 6.3 or newer](https://jrsoftware.org/isdl.php), and [GitHub CLI](https://cli.github.com/) if publishing from PowerShell. Open **Developer PowerShell for VS 2022** and work from the repository root.

To verify the v0.2.1 PR from the transfer bundle for the first time, fetch and check out its feature branch.

```powershell
git fetch "<path-to>\cullr.bundle" feat/survey-mode
git switch -c feat/survey-mode FETCH_HEAD
```

If the local branch already exists, use `git switch feat/survey-mode` and `git merge --ff-only FETCH_HEAD` after fetching.

For a new version, update `workspace.package.version` in `Cargo.toml` and the workspace package entries in the tracked `Cargo.lock`. Move the Unreleased entries into the new version’s section and leave an empty Unreleased section above it. Build the upload artifacts from the clean release commit.

```powershell
rustc --version
rustup target list --installed
if (-not (Test-Path -LiteralPath Cargo.lock)) { cargo generate-lockfile }
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
```

If the MSVC target is missing, run `rustup target add x86_64-pc-windows-msvc` on the build machine. If the workspace version changed, update the local package entries with `cargo metadata --format-version 1` before running the locked checks. Resolve any failed checks before packaging.

## Package and verify

With Inno Setup installed in its default location, run:

```powershell
.\packaging\windows\package.ps1
```

For a custom Inno Setup installation, pass `-InnoSetup "<path-to>\ISCC.exe"`. If Cargo cannot find the Windows SDK resource compiler, use Developer PowerShell or set `CULLR_RC` to the absolute path of `rc.exe`.

Wait for the script to finish successfully. The output directory is `target\dist`.

| File | Purpose |
| --- | --- |
| `Cullr-Portable-x64.zip` | Standalone `cullr.exe` and license notices |
| `Cullr-Setup-x64.exe` | Per-user setup, Start menu entry, and uninstall |
| `SHA256SUMS.txt` | Published download checksums |

For a manual hash comparison from the repository root, run the following commands. Match each full hash to the line for the same filename in `SHA256SUMS.txt`.

```powershell
Get-FileHash -Algorithm SHA256 -LiteralPath .\target\dist\Cullr-Setup-x64.exe, .\target\dist\Cullr-Portable-x64.zip
Get-Content -LiteralPath .\target\dist\SHA256SUMS.txt
```

Follow the [Windows QA checklist](QA.md) on the build and check these packaging details on a clean Windows x64 test profile:

1. Extract the ZIP. Explorer shows the aperture icon on `cullr.exe`, and the window/taskbar uses the same artwork after launch.
2. Confirm the setup executable shows the aperture icon. Install as a standard user, launch from Start, and check that the installed executable uses the same icon.
3. Open a sample folder and verify an XMP edit survives restarting. Uninstall through Windows Settings and confirm the Start menu entry is removed and existing photo files and sidecars are still present.
4. Compare the installer and ZIP SHA-256 values with `SHA256SUMS.txt`.

The build produces unsigned artifacts. If you sign the installer or executable, publish checksums computed from the final signed artifacts.

## Publish on GitHub

For the public download and compatibility site, [enable GitHub Pages from main /docs](PAGES.md) after pushing the repository. Keep the release notes and the compatibility page aligned with the verification actually performed.

For a new GitHub repository, replace `<owner>` with your GitHub user or organization. Run these commands from the checked and committed release checkout.

```powershell
gh auth login
gh auth setup-git
$repo = "<owner>/Cullr"
gh repo create $repo --public --source . --remote origin --description "Native Windows RAW photo viewer and culling tool with XMP sidecars"
git push -u origin main
```

If you already created an empty GitHub repository, replace the `gh repo create` command with `git remote add origin "https://github.com/$repo.git"`. If the local `origin` is already configured and points to that repository, go directly to the push. For later updates, use `git push origin main`.

From the verified v0.2.1 packaging commit on `main`, create the tag and draft release with the three final assets.

```powershell
$repo = "<owner>/Cullr"
$tag = "v0.2.1"
$releaseCommit = git rev-parse HEAD
git tag -a $tag $releaseCommit -m "Cullr $tag"
git push origin $tag
gh release create $tag "target/dist/Cullr-Portable-x64.zip" "target/dist/Cullr-Setup-x64.exe" "target/dist/SHA256SUMS.txt" --repo $repo --verify-tag --draft --title "Cullr $tag" --notes-file "docs/release-notes/v0.2.1.md"
gh release view $tag --repo $repo --web
```

You can also create the draft from **Releases** on GitHub. Select the pushed tag, enter the title, paste the release description, and attach the three files from `target\dist`. Review the draft and confirm the downloads and verification claims before publishing. Publish from the browser or run:

```powershell
gh release edit $tag --repo $repo --draft=false
```

Open the public release while signed out and confirm the title, tag, and three assets are visible. Download from the published release and compare the downloaded package hashes with the published checksum file. If GitHub Pages is enabled, follow the download link from the public site.
