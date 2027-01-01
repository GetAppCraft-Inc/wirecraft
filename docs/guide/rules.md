---
title: Rules
description: Breakpoints, Map Local, Map Remote, Rewrite, Block and Throttle: change traffic without touching your code.
---
The quickest way to a rule is to right-click a request and choose a tool. The rule then already matches that endpoint. Rules are saved as you type and work on the next request.

Each rule has a checkbox. Breakpoints, Map Local, Map Remote, Rewrite and Scripts also have a switch for the whole tool, which keeps its rules while it is off.

## What a rule matches

| Pattern | Matches |
|---|---|
| `api.example.com` | Every path on that host |
| `api.example.com/v1/*` | Everything below `/v1/` |
| `*/login` | `/login` on any host |
| `https://example.com/*` | HTTPS only |
| empty | Every request |

`*` stands for any text. You can limit a rule to some methods.

## Breakpoints

A breakpoint holds the request before it is sent, the response before the app gets it, or both. Edit it in the inspector, then choose **Continue** or **Abort**. `Ctrl+Enter` continues.

The app is waiting meanwhile and may give up.

Press `B` to set a breakpoint on the selected request's endpoint.

## Map Local

Answers with a status, headers and body of your choice. The server is never contacted. The body is the text you enter or a file on your disk.

## Map Remote

Sends the request to another server, for example from production to `http://localhost:3000`. The path is added to the target's path, unless you choose **Replace the path instead of adding to it**.

## Rewrite

Changes one part of a request or response:

- request and response headers
- query parameters
- the URL
- request and response bodies
- the status code

You can set a value, add or remove one, or find and replace text. With a regular expression, `$1` is the first group.

Rules that change a response wait for the whole response, up to 32 MB, before the app gets it.

## Block

Answers matching requests with `403 Forbidden`.

## Throttle

Adds latency and limits bandwidth, for all hosts or the ones you list.

| Preset | Latency | Download | Upload |
|---|---|---|---|
| 4G | 80 ms | 9,000 kbit/s | 3,000 kbit/s |
| DSL | 20 ms | 2,000 kbit/s | 1,000 kbit/s |
| 3G | 300 ms | 1,600 kbit/s | 750 kbit/s |
| Slow 3G | 2,000 ms | 400 kbit/s | 400 kbit/s |
| Edge | 840 ms | 240 kbit/s | 200 kbit/s |

Remember to switch it off. The status bar shows when it is on.
