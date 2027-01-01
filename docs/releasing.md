# Releasing WireCraft

Merge into `main`. When the app changed since the last release, [`pipeline.yml`](../.github/workflows/pipeline.yml)
checks and tests it, builds the Windows and Linux installers, publishes them as a GitHub release and publishes the
website again, which then shows the new version. **There is no draft to approve: a push to `main` is public.**

Changes to `site/`, `docs/`, `design/`, the earlier Tauri interface (`src/`, `src-tauri/`, `public/`) or the `.md` files in the
main folder alone don't make a release.

## Versions

The version is the last release's plus one: v0.2.0, v0.2.1, and so on. It is written into the build only, so the files in
the repository don't change. For a bigger step, set a higher version and commit the files it touches:

```sh
cargo xtask version              # prints the version in Cargo.toml
cargo xtask version set 0.3.0    # Cargo.toml, Cargo.lock, package.json, package-lock.json
```

| Change | Version | Example |
|---|---|---|
| Fixes and small changes | goes up by itself | `0.3.0 → 0.3.1` |
| A batch of features, or a breaking change before 1.0 | set the minor | `0.3.1 → 0.4.0` |
| Something to try before the real one | set a suffix | `0.4.0-rc.1` |

A version with a suffix becomes a pre-release, which the website's download buttons skip. Each further release needs a new
suffix (`-rc.2`), or none for the final one. Windows then gets only the `-setup.exe`, because an `.msi` can't have such a version.

## What gets built

| Platform | Runner | Files |
|---|---|---|
| Windows x64 | windows-latest | `WireCraft-windows-x64-setup.exe`, `.msi` |
| Linux x64 | ubuntu-22.04 | `WireCraft-linux-x64.AppImage`, `.deb`, `.rpm` |
| macOS, Apple silicon and Intel | macos-latest | `WireCraft-macos-universal.dmg`, and `.app.tar.gz` for the auto-update |

The names have no version, so that links to the latest release keep working. `SHA256SUMS.txt` has the checksums. The notes
are [`release-notes.md`](../.github/release-notes.md) and the merged pull requests, grouped by label
([`release.yml`](../.github/release.yml)).

macOS is built in a run of its own after the release. Until its download is there, the website says "Coming soon". If that
run fails, use "Re-run failed jobs"; the release isn't affected.

A newer push to `main` replaces the run in progress, and its release has the changes of both.

## Test runs

Start **Pipeline** by hand from the Actions tab. It builds all installers, macOS included, and keeps them on the run without
releasing anything. Pull requests that change the workflow, the dependencies or the bundle settings build them too.

## Auto-update

Every release carries `latest.json`, the version and the SHA-256 of each package, and `latest.json.sig`, a signature over it.
WireCraft installs an update only if that signature matches the public key in `crates/wirecraft-gpui/src/updater.rs`. Installed
copies look for the newest release every six hours; pre-releases are skipped.

The private key is the repository secret `UPDATE_SIGNING_KEY`. Without it a release is published as usual, but installed
copies don't learn about it, and the run says so. **Keep a backup of the key.** If it is lost, installed copies can't update
themselves any more and people have to download the next version by hand. To make a new key, run
`node scripts/update-manifest.mjs keygen <file>`, put the line it prints into `PUBLIC_KEY` and the file's content into the secret.

## Signing secrets

All are optional repository secrets. Without them the Mac app gets an ad-hoc signature, and macOS asks before the first start.

| Secret | Used for |
|---|---|
| `UPDATE_SIGNING_KEY` | The list of updates, see above |
| `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY` | macOS code signing (base64 `.p12`) |
| `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID` | macOS notarization (app-specific password) |

Windows and Linux installers are unsigned.

## The website

`site/` is an Angular app, published to <https://getappcraft-inc.github.io/wirecraft/> on every push to `main`. It needs
**Settings ▸ Pages ▸ Source** set to **GitHub Actions**, once. `npm ci` and `npm start` in that folder run it locally.

The documentation is Markdown in `docs/guide/`. `site/tools/prepare.mjs` turns it into pages, the search index and the
sitemap, and stops the build when a link, section or picture doesn't exist. A new page also goes into `GROUPS` in that file.

The download buttons show only when a release exists. To see them locally, run `RELEASE=v0.2.0 RELEASE_MACOS=true npm start`.

To use a domain of your own, change `SITE` in `prepare.mjs`, `baseHref` in `angular.json` and the addresses in `public/404.html`.
