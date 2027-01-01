---
title: Connect your apps
description: Send traffic from browsers, terminals and your own programs through WireCraft.
---
WireCraft listens on `127.0.0.1:9090`. The same port is an HTTP proxy and a SOCKS5 proxy. An app's traffic shows up once the app uses it.

## The system proxy

Most browsers and desktop apps follow the system's proxy setting.

### Linux

With GNOME or KDE, WireCraft switches it for you: press `Ctrl+K` and choose **Turn the system proxy on or off**, or use the switch in the proxy settings. It is switched off again when WireCraft quits. Hosts that should bypass it are in the same place.

### Windows

1. Open **Settings ▸ Network & internet ▸ Proxy**.
2. Next to **Use a proxy server**, choose **Set up**.
3. Turn it on, enter `127.0.0.1` and port `9090`, and save.

### macOS

1. Open **System Settings ▸ Network**, choose your connection, then **Details ▸ Proxies**.
2. Turn on **Web proxy (HTTP)** and **Secure web proxy (HTTPS)**.
3. Enter `127.0.0.1` and port `9090` for both.

> **Turn it off when you're done.** On Windows and macOS, WireCraft can't reset a proxy you set by hand. While WireCraft isn't running, apps that use it have no connection.

## A terminal

Many command-line programs read these variables:

```sh
export HTTP_PROXY=http://127.0.0.1:9090
export HTTPS_PROXY=http://127.0.0.1:9090
```

In PowerShell:

```powershell
$env:HTTP_PROXY = "http://127.0.0.1:9090"
$env:HTTPS_PROXY = "http://127.0.0.1:9090"
```

Node.js needs `NODE_USE_ENV_PROXY=1` as well, in version 24 or newer.

## One program

```sh
curl -x http://127.0.0.1:9090 https://example.com
curl --socks5-hostname 127.0.0.1:9090 https://example.com
```

For SOCKS, prefer `socks5h` over `socks5` in programs that offer both. WireCraft then gets the host's name and not just its address.

## Choose what is decrypted

Under **Setup & settings ▸ Decryption**:

- **Decrypt everything** leaves out only the hosts under **Never decrypt**.
- **Only the hosts I list** decrypts the hosts you name and passes the rest through untouched.
- **Decrypt nothing** shows the content of plain HTTP only.

To leave out a single host, right-click one of its requests and choose **Never decrypt this host**.

## Another port

Change the port in the proxy settings and choose **Apply**. WireCraft tells you when something else uses it.
