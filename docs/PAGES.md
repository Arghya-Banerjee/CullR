# Publishing the Cullr site

The GitHub Pages source lives in `docs/`. The site hosts the download instructions, quick start, and compatibility notes. The binaries are attached to GitHub Releases, where each version has its own release notes and checksums.

1. Import the latest bundle into your local checkout and push `main` to GitHub.
2. Open the repository’s **Settings → Pages**. Under **Build and deployment**, choose **Deploy from a branch**, select **main** and **/docs**, and save.
3. After the Pages deployment finishes, open the URL shown under **Settings → Pages**. Check the homepage, Compatibility page, and the GitHub Releases link.
4. Copy the published URL into the repository’s **About → Website** field so visitors can reach the site from the repository.

The Pages build gets the repository URL from GitHub’s Jekyll metadata. The site navigation uses URLs relative to the Pages base path. Forks and custom domains can use the same files without changing an owner name. Publish binaries by following the [release guide](RELEASING.md).

Update [Compatibility](COMPATIBILITY.md) and the [user guide](USER_GUIDE.md) when new formats, Windows versions, or Lightroom behavior are verified.
