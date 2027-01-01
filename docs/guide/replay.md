---
title: Repeat, compare and save
description: Send requests again, compare two of them, copy them as code, and save or import sessions.
---
## Send a request again

- `R` repeats the selected request as it was.
- `E` opens it in Compose, where you can change the method, URL, headers and body. `Ctrl+Enter` sends it.

**Compose** in the toolbar starts with an empty request.

## Compare two requests

Select two rows with `Ctrl` and a click, then press `D` or choose **Compare** in the toolbar. Headers and bodies are compared line by line, and each tab shows how many lines differ.

## Copy as code

Right-click a request and choose **Copy as** for cURL, PowerShell, fetch, Python, Go, reqwest or HTTPie. `Ctrl+Shift+C` copies it as cURL.

> **Look before you share it.** The copy has everything that was sent, including cookies and tokens. The same goes for HAR files.

## Sessions

Captured traffic is held in memory and is gone when you quit. To keep it, save a session with the save button next to **Sessions** in the sidebar. A session is a HAR file in [WireCraft's data folder](privacy.md#where-your-files-are).

WireCraft holds up to 200,000 requests.

## Import and export

`Ctrl+E` exports everything as HAR, a format that browsers and other proxies read. To export a few requests, select them and use the right-click menu.

`Ctrl+O`, or dropping a file on the window, reads:

- HAR files from browsers and other tools
- Charles sessions saved as JSON (`.chlsj`)

It can't read Charles' binary `.chls` files. Export them from Charles as JSON or HAR first.
