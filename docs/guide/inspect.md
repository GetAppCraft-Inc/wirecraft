---
title: Find and read requests
description: The request table, the filter language and what the inspector shows.
---
The sidebar groups traffic by app, domain or device. The table has one row per request. The inspector on the right shows the selected one, with the request above the response.

Move with the arrow keys. `Space` pauses the table while WireCraft keeps recording, and `End` follows new traffic again.

## Filter

Press `Ctrl+L` and type. Terms are combined: a row has to match all of them. Put `-` in front of a term to leave its matches out. A word without a key is looked for in the URL.

```
status:5xx host:*.example.com -type:img
```

| Key | Finds | Examples |
|---|---|---|
| `status` | Status code, class or range | `status:404`, `status:4xx,5xx`, `status:pending` |
| `method` | HTTP method | `method:POST,PUT` |
| `host` | Host name | `host:api`, `host:*.example.com` |
| `path` | Path and query | `path:/v1/*` |
| `url` | The whole address | `url:login` |
| `type` | Kind of content | `type:json`, `type:ws`, `type:grpc`, `type:gql` |
| `body` | Text in either body | `body:"card declined"` |
| `client` | App that sent it | `client:curl` |
| `size` | Response size | `size:>10kb` |
| `dur` | Duration | `dur:>500ms` |
| `is` | State | `is:error`, `is:pinned`, `is:live`, `is:tunnel` |

With `*`, the pattern has to match the whole value. Without it, a part is enough. `*.example.com` also finds `example.com`.

The buttons beside the field are quick filters by kind.

## Bodies

Bodies are decompressed for you (gzip, deflate, brotli and zstd). Depending on the content you can switch between pretty, raw, hex and a preview of images. Parts of JSON fold in and out with the arrows beside the line numbers.

WireCraft keeps up to 16 MB of a body for you to read. The app always gets all of it.

## Tokens

The **Auth** tab shows the credentials of a request and decodes JSON Web Tokens.

## WebSockets

A WebSocket is one row. Select it to see its messages in both directions as they arrive.

## gRPC and protobuf

Messages are taken out of their frames and decompressed. There is no support for `.proto` files yet, so you see field numbers and types. Nested messages are guessed from the bytes, and a guess can be wrong.

## Which app sent it

On Linux, WireCraft looks up the process behind a connection. On Windows and macOS, and for phones, it goes by the user agent that the app sends.
