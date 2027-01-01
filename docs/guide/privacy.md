---
title: Privacy and files
description: What WireCraft stores, where it is, and what goes over the network.
---
## What leaves your computer

WireCraft has no account and no telemetry. It contacts the servers that your own apps ask for, the targets you enter in rules, and what you send from Compose.

It also asks GitHub every six hours whether there is a new version, and downloads it. The request says nothing about you or your traffic, but GitHub sees your IP address, as with any download. You can switch it off under **Setup & settings ▸ Updates**. An update is installed only if it carries WireCraft's signature.

## What is stored

| What | When |
|---|---|
| Captured traffic | In memory only, until you save a session or export it |
| Saved sessions | HAR files, when you save one. They aren't encrypted |
| Settings and rules | As you change them, including the text of mocked responses and scripts |
| The root certificate and its key | At the first start |
| A log | While WireCraft runs |

## Where your files are

| System | Folder |
|---|---|
| Windows | `%APPDATA%\wirecraft` |
| macOS | `~/Library/Application Support/wirecraft` |
| Linux | `~/.local/share/wirecraft`, and `~/.config/wirecraft` for settings |

Inside, `ca` has the root certificate, `sessions` the saved sessions and `logs` the log.

WireCraft was called xwire before version 0.2.0. Its folders are renamed the first time you start the new version.

## Only inspect what you may

Intercept traffic of your own apps and devices, or with the permission of their owners.
