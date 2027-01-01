---
title: Introduction
description: What WireCraft is, what it can and can't do today, and where to start.
---
WireCraft is a debugging proxy for Windows, macOS and Linux. Your apps send their requests through it, and it shows you each one: headers, bodies, timing and TLS details. You can also hold, change, mock and repeat them.

![The first screen: the proxy is running, then trust the certificate and point your programs at it](../../site/public/img/docs/welcome.webp)

## Where to start

- **New here?** [Install WireCraft](install.md), then [capture your first request](first-steps.md).
- **Only see tunnels, no content?** [Trust the root certificate](certificate.md).
- **Want to debug a phone?** See [Phones and tablets](phones.md).
- **Want to fake a response?** See [Rules](rules.md) and [Scripts](scripts.md).

## What works today

WireCraft is alpha software. Capturing, inspecting and every rule tool work end to end and are tested through the real proxy, but expect rough edges.

It reads HTTP/1.1, HTTP/2, WebSocket and gRPC, and accepts connections as an HTTP, SOCKS4 or SOCKS5 proxy. It can't do these yet:

- HTTP/3 and other traffic over UDP
- Charles' binary `.chls` files and Proxyman sessions; export HAR or JSON from those apps instead

## About this guide

It describes the newest source code, the `main` branch. A release you downloaded earlier may lack some of what you read here. The version is at the bottom right of the window.

Shortcuts are given for Windows and Linux.
