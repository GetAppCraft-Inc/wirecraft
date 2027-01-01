---
title: Build from source
description: Build and run WireCraft yourself, and run its checks.
---
## What you need

- [Rust](https://rustup.rs). The right version is installed by itself the first time you build
- **Windows:** the Visual Studio Build Tools with "Desktop development with C++"
- **macOS:** the Xcode command line tools (`xcode-select --install`)
- **Linux:** the development files of X11, Wayland and Fontconfig

On Debian and Ubuntu:

```sh
sudo apt install build-essential pkg-config libfontconfig-dev libwayland-dev libxkbcommon-x11-dev libx11-xcb-dev libxcb1-dev
```

## Run it

```sh
git clone https://github.com/GetAppCraft-Inc/wirecraft
cd wirecraft
cargo run -p wirecraft
```

The interface is drawn with [GPUI](https://www.gpui.rs) and is in `crates/wirecraft-gpui`. Set `WIRECRAFT_HOME` to a folder to keep your own settings and certificate out of it.

## Make an installer

```sh
cargo build --release -p wirecraft
npx @crabnebula/packager@0.11.2 --release -p wirecraft
```

The installers for your system are in `target/packages`. This step needs [Node.js](https://nodejs.org).

## Without a window

This runs only the proxy and prints each request:

```sh
cargo run -p wirecraft-core --example headless -- 127.0.0.1:9090
```

Set `WIRECRAFT_RULES` to a JSON file to load rules.

## Run the checks

```sh
cargo clippy --all-targets -- -D warnings
cargo test
```

The pipeline runs the same on every pull request. How releases are made is described in [docs/releasing.md](https://github.com/GetAppCraft-Inc/wirecraft/blob/main/docs/releasing.md).
