---
title: Find and read requests
description: The request table, the filter language and what the inspector shows.
---
The sidebar groups traffic by app, domain or device. The table has one row per request. The inspector on the right shows the selected one, with the request above the response.

Move with the arrow keys. `Space` pauses the table while WireCraft keeps recording, and `End` follows new traffic again. In a narrow window the inspector moves below the table.

`Delete` removes the selected requests, and the bin in the toolbar removes all of them. **Undo** brings them back for ten seconds.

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

Messages are taken out of their frames and decompressed. Without more information you see field numbers and types. Nested messages are guessed from the bytes, and a guess can be wrong.

### Use your .proto files

With the `.proto` files of a service, its messages are shown as JSON with the real field names.

1. Open **Setup & settings ▸ Protobuf**.
2. Choose **Add folder…** and pick the folder that `import` lines start from. For a single file without imports, use **Add file…**.
3. Check the list: it says how many services and messages were found, and which files have errors.

gRPC calls are matched by their path, such as `/shop.v1.Catalog/GetProduct`. Other protobuf bodies are matched when their content type names the message, as in `application/x-protobuf; messageType="shop.v1.Product"`. Choose **Read again** after you changed a file.

## Which app sent it

WireCraft looks up the process behind a connection from this computer. For phones and other devices it goes by the user agent that the app sends.
