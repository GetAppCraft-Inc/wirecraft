---
title: Build from source
description: Build and run WireCraft yourself, and run its checks.
---
## What you need

- a current stable [Rust](https://rustup.rs)
- [Node.js](https://nodejs.org) 22 or newer
- **Windows:** the Visual Studio Build Tools with "Desktop development with C++"
- **macOS:** the Xcode command line tools (`xcode-select --install`)
- **Linux:** the WebKitGTK development files

On Debian and Ubuntu:

```sh
sudo apt install build-essential libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libssl-dev
```

On Arch and Fedora the WebKitGTK package is called `webkit2gtk-4.1` and `webkit2gtk4.1-devel`.

## Run it

```sh
git clone https://github.com/GetAppCraft-Inc/wirecraft
cd wirecraft
npm ci
npx tauri dev
```

The interface reloads when you change it.

## Make an installer

```sh
npx tauri build
```

The installers for your system are in `target/release/bundle`.

## Without a window

This runs only the proxy and prints each request:

```sh
cargo run -p wirecraft-core --example headless -- 127.0.0.1:9090
```

Set `WIRECRAFT_RULES` to a JSON file to load rules.

## Run the checks

```sh
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
npm run check
```

The pipeline runs the same on every pull request. How releases are made is described in [docs/releasing.md](https://github.com/GetAppCraft-Inc/wirecraft/blob/main/docs/releasing.md).
