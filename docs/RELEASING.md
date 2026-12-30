# Releasing Cullr

The release consists of a portable ZIP, a per-user Windows installer, and SHA-256 checksums. The ZIP includes the same `cullr.exe` that the installer installs.

## Prepare the release on Windows x64

Use Visual Studio 2022 Build Tools with **Desktop development with C++** and a Windows SDK, the repository’s Rust toolchain, [Inno Setup 6.3 or newer](https://jrsoftware.org/isdl.php), and [GitHub CLI](https://cli.github.com/).

If moving work from another machine, import the verified bundle into your local Cullr checkout. Start with a clean `main` checkout.

```powershell
git fetch "<path-to>\cullr.bundle" main
git merge --ff-only FETCH_HEAD
```

For the first public `v0.1.0`, use the existing workspace version. Merge the Unreleased entries into `[0.1.0]`, update its date to the actual release date, and leave an empty Unreleased section above it. For later releases, also bump `workspace.package.version` in `Cargo.toml`.

If `Cargo.lock` is missing, generate it on the build machine. Run the checks, then commit the lockfile and release notes with the version change, if any.

```powershell
cargo generate-lockfile
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
```

Generate the lockfile only when it is missing. If the workspace version changed, update the local package entries with `cargo metadata --format-version 1` before running the locked checks.

## Package and verify

With Inno Setup installed in its default location, run:

```powershell
.\packaging\windows\package.ps1
```

For a custom Inno Setup installation, pass `-InnoSetup "<path-to>\ISCC.exe"`. If Cargo cannot find the Windows SDK resource compiler, use Developer PowerShell or set `CULLR_RC` to the absolute path of `rc.exe`.

The output directory is `target\dist`.

| File | Purpose |
| --- | --- |
| `Cullr-Portable-x64.zip` | Standalone `cullr.exe` and license notices |
| `Cullr-Setup-x64.exe` | Per-user setup, Start menu entry, and uninstall |
| `SHA256SUMS.txt` | Published download checksums |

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

Create the first tag from the commit you packaged, then create a draft release. Substitute the matching version tag for later releases.

```powershell
$tag = "v0.1.0"
git tag -a $tag -m "Cullr $tag"
git push origin $tag
gh release create $tag "target/dist/Cullr-Portable-x64.zip" "target/dist/Cullr-Setup-x64.exe" "target/dist/SHA256SUMS.txt" --repo $repo --verify-tag --draft --title "Cullr $tag" --notes "Windows x64 release. Choose Setup or Portable. See CHANGELOG.md for details."
gh release view $tag --repo $repo --web
```

Review the draft, paste the matching changelog notes, and confirm all three assets are present. Publish from the browser or run:

```powershell
gh release edit $tag --repo $repo --draft=false
```
