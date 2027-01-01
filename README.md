<p align="center">
  <img src="assets/app-icon/hicolor/256x256/apps/dev.wirecraft.app.png" width="128" height="128" alt="WireCraft icon: an engraved owl on a branch, on a periwinkle tile">
</p>

<h1 align="center">WireCraft</h1>

<p align="center">
  <b>See every request your apps make: a native HTTPS debugging proxy, open source and built in Rust.</b><br>
  Capture, inspect, rewrite, mock and replay HTTP/1.1, HTTP/2, WebSocket and gRPC traffic<br>
  from desktop apps, browsers, terminals and phones. Everything stays on your machine.
</p>

<p align="center">
  <img alt="Version 0.2.0" src="https://img.shields.io/badge/version-0.2.0-8b93ff?style=flat-square">
  <img alt="Rust core" src="https://img.shields.io/badge/core-Rust-b7410e?style=flat-square&logo=rust">
  <img alt="Linux · macOS · Windows" src="https://img.shields.io/badge/Linux%20%C2%B7%20macOS%20%C2%B7%20Windows-native-0EA5C6?style=flat-square">
  <img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-3a3a3a?style=flat-square">
  <img alt="Status: alpha" src="https://img.shields.io/badge/status-alpha-d69e2e?style=flat-square">
</p>

<p align="center">
  <a href="https://getappcraft-inc.github.io/wirecraft/#download"><b>Download</b></a> ·
  <a href="https://getappcraft-inc.github.io/wirecraft/">Website</a> ·
  <a href="https://getappcraft-inc.github.io/wirecraft/docs/">Documentation</a> ·
  <a href="#a-look-around">A look around</a> ·
  <a href="#features">Features</a> ·
  <a href="#scripts">Scripts</a> ·
  <a href="#under-the-hood">Under the hood</a> ·
  <a href="#get-started">Get started</a> ·
  <a href="#releases">Releases</a>
</p>

<br>

<p align="center">
  <img src="docs/images/shot-1-hero.png" alt="WireCraft in its dark theme: sources grouped by app and host, a table of 21 requests with status, type, size and duration, the last one paused at a breakpoint, and the inspector with the request headers and the formatted JSON response" width="100%">
  <br><sub><b>The workspace</b>: traffic grouped by app and host, the request table and the inspector · sample traffic</sub>
</p>

<br>

<table>
  <tr>
    <td width="25%" valign="top">
      <h3>🔍 See everything</h3>
      HTTPS decrypted with a root certificate generated on your machine. HTTP/1.1, HTTP/2, WebSocket messages, gRPC and protobuf, with the app that sent each request.
    </td>
    <td width="25%" valign="top">
      <h3>🛠 Change anything</h3>
      Breakpoints, Map Local, Map Remote, Rewrite, Block and Throttle, plus JavaScript scripts that edit requests and responses or answer them outright.
    </td>
    <td width="25%" valign="top">
      <h3>⚡ Native and fast</h3>
      A Rust proxy core (hyper, rustls) that streams bodies straight through, and a virtualized table built to hold up to 200,000 requests.
    </td>
    <td width="25%" valign="top">
      <h3>🔒 Local and private</h3>
      No account and no telemetry. Captured traffic never leaves your computer; sessions are plain HAR files on your own disk.
    </td>
  </tr>
</table>

<br>

## A look around

<table>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/shot-2-scripts.png" alt="The Scripts tab of the rules panel: a script with its URL pattern, switches for onRequest and onResponse, a time limit, a check that it defines both, and the JavaScript code" width="100%">
  <p align="center"><sub><b>Scripts</b>: sandboxed JavaScript on matching requests and responses, checked as you type</sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/shot-3-grpc.png" alt="A gRPC call to demo.Greeter/SayHello: the response is shown as numbered fields, a varint, a string, a nested message and bytes" width="100%">
  <p align="center"><sub><b>gRPC and protobuf</b>: frames, compression and fields decoded without a .proto file</sub></p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/shot-4-breakpoint.png" alt="A POST request held at a breakpoint: the inspector has its URL, headers and JSON body open for editing, and the buttons Abort and Continue" width="100%">
  <p align="center"><sub><b>Breakpoints</b>: hold a request or response, edit it, then continue or abort</sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/shot-5-diff.png" alt="Two JSON responses compared line by line, with removed lines in red and added lines in green" width="100%">
  <p align="center"><sub><b>Compare</b>: headers and bodies of two exchanges, line by line</sub></p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/shot-6-light.png" alt="The same window in the light theme, with a 404 response selected" width="100%">
  <p align="center"><sub><b>Light theme</b>: every screen in both themes</sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/shot-7-onboarding-ca.png" alt="The welcome guide: the proxy is running, install the certificate, and point your programs at the proxy" width="100%">
  <p align="center"><sub><b>Onboarding</b>: three steps from the first start to readable HTTPS</sub></p>
</td>
</tr>
</table>

## Features

<table>
  <tr>
    <td width="50%" valign="top">
      <h3>Capture</h3>
      An HTTP proxy and a SOCKS5 proxy on the same port. HTTPS is intercepted with per-host certificates minted from your own root CA (by SNI, so IP-only clients work too), or passed through untouched for hosts you choose; certificate pinning and rejected handshakes show up as their own rows. HTTP/1.1 and HTTP/2 on both sides, WebSocket messages, gzip / deflate / brotli / zstd bodies decoded, HTTP/2 trailers kept. The client process is identified on Linux, so traffic groups by app as well as by domain and device.
    </td>
    <td width="50%" valign="top">
      <h3>Inspect</h3>
      Headers, query, cookies, bodies (pretty, raw, hex and images), auth with JWT decoding, timing and TLS details. A filter language (<code>status:5xx host:*.api.com method:POST body:"error"</code>) with autocomplete, saved filters and quick chips for XHR, JS, CSS, images, media, WebSocket, gRPC, GraphQL and errors; full-text search through bodies.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h3>Rewrite and mock</h3>
      <b>Map Local</b> answers with a canned body or a file, <b>Map Remote</b> sends requests to another server, <b>Rewrite</b> sets, adds, removes or find-and-replaces (regex too) headers, query parameters, URLs, bodies and status codes, <b>Block</b> refuses hosts, and <b>Throttle</b> simulates 3G, Edge or any latency and bandwidth. Rules match by URL wildcard and method, switch on and off per tool, and are created from any row's menu.
    </td>
    <td width="50%" valign="top">
      <h3>Replay and compare</h3>
      Repeat any request, edit and resend it in Compose, or copy it as cURL, fetch, Python, Go, reqwest or HTTPie. Compare two exchanges side by side. Save sessions, export HAR, and import HAR files or Charles JSON sessions (<code>.chlsj</code>).
    </td>
  </tr>
</table>

## Scripts

A script is plain JavaScript that runs on every request it matches:

```js
function onRequest(context, request) {
  request.headers["x-trace-id"] = "wc-" + context.flowId;
  // or answer without contacting the server:
  // return { response: { status: 200, body: { mocked: true } } };
  return request;
}

function onResponse(context, request, response) {
  const data = JSON.parse(response.body);
  data.patched = true;
  response.body = data; // objects are sent as JSON
  return response;
}
```

Handlers may be `async`. `context.state` persists between runs, and `console.log` goes to the script console. Scripts run in an embedded QuickJS sandbox with no network, file or timer access, 64 MB of memory and a time limit (1 s by default). A script that throws or times out leaves the exchange unchanged and is flagged in the table.

## Under the hood

- **Rust core** (`crates/wirecraft-core`): the proxy on hyper and rustls, the certificate authority (ECDSA P-256 via rcgen), the flow store, the rules engine, the WebSocket parser, the gRPC decoder and the QuickJS script runtime.
- **Desktop app** (`crates/wirecraft-gpui`): drawn on the graphics card with [GPUI](https://www.gpui.rs), the interface framework of the Zed editor. No web view. The earlier Tauri interface is still in `src-tauri` and `src`.
- **Streaming first:** bodies stream straight through to the client while a capped copy is kept for inspection; only rules that need the whole body (response rewrites, breakpoints, response scripts) buffer it, up to 32 MB.
- **System integration:** installs the root certificate into the OS trust store (p11-kit, update-ca-certificates, macOS keychain, Windows) and NSS databases for Chrome and Firefox, and switches the GNOME or KDE system proxy on and off, restoring it when WireCraft quits.
- **Headless:** `cargo run -p wirecraft-core --example headless -- 127.0.0.1:9090` runs the proxy without a window and prints each exchange; `WIRECRAFT_RULES=rules.json` loads rules.

## Get started

Download an installer for Linux (AppImage, `.deb`, `.rpm`), macOS or Windows from the [releases page](https://github.com/GetAppCraft-Inc/wirecraft/releases), or build from source:

```sh
git clone https://github.com/GetAppCraft-Inc/wirecraft
cd wirecraft
cargo run -p wirecraft   # the desktop app
cargo test               # the test suite
```

What each system needs to build it, and how to make installers, is in the [build guide](docs/guide/build.md).

The first launch walks you through trusting the root certificate and choosing a port (9090 by default). Point an app at `http://127.0.0.1:9090` (or `socks5h://127.0.0.1:9090`), or let WireCraft set the system proxy:

```sh
curl -x http://127.0.0.1:9090 https://example.com
curl --socks5-hostname 127.0.0.1:9090 https://example.com
```

> [!IMPORTANT]
> **Status:** WireCraft is **alpha**. Capture, inspection and every rule tool work end to end and are covered by tests through the real proxy, but expect rough edges. Not yet supported: loading `.proto` schemas, SOCKS4 and SOCKS5 authentication, and reading Charles' binary `.chls` or Proxyman session files (export HAR or JSON from those apps instead). Please file issues.

## Releases

Every change to the app on `main` is checked, built for Windows and Linux and published as a [release](https://github.com/GetAppCraft-Inc/wirecraft/releases) with `SHA256SUMS.txt`; the macOS download is added when its build is done. Versions follow [SemVer](https://semver.org): the patch number goes up by itself, and a higher version in `Cargo.toml` (`cargo xtask version set <x.y.z>`) starts a new minor or major one. The details are in [`docs/releasing.md`](docs/releasing.md).

The [website](https://getappcraft-inc.github.io/wirecraft/) is in [`site/`](site) and its documentation in [`docs/guide/`](docs/guide).

## Privacy

WireCraft has no account and no telemetry. It contacts the servers your own apps ask it to reach, and asks GitHub every six hours for a new version (**Setup & settings ▸ Updates** switches that off). The root CA's private key is generated on your machine, stays in WireCraft's data folder (`~/.local/share/wirecraft/ca` on Linux) and is never uploaded; anyone holding it could intercept traffic from devices that trust it, so regenerate it (Setup & settings ▸ Certificate ▸ Create a new root certificate) if it might have leaked, and remove the certificate from devices you no longer debug.

---

## License

WireCraft is licensed under the [MIT License](LICENSE). The app icon and screenshots in this repository were made for this project. WireCraft was called **xwire** before 0.2.0: existing settings, sessions and the root certificate are moved over automatically on first launch.
