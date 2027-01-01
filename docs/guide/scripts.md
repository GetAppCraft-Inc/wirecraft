---
title: Scripts
description: Change or answer requests with JavaScript: the two functions, what they get, and the limits.
---
A script runs on every request that [its pattern](rules.md#what-a-rule-matches) matches. It defines `onRequest`, `onResponse` or both. Choose **Rules ▸ Scripts** in the toolbar, or right-click a request and choose **Script…**.

## Change a request

```js
function onRequest(context, request) {
  request.headers["x-trace-id"] = "wc-" + context.flowId;
  return request;
}
```

## Answer without the server

```js
function onRequest(context, request) {
  return { response: { status: 200, body: { mocked: true } } };
}
```

## Change a response

```js
function onResponse(context, request, response) {
  if (!response.headers["content-type"]?.includes("json")) return response;
  const data = JSON.parse(response.body);
  data.patched = true;
  response.body = data; // objects are sent as JSON
  return response;
}
```

## What a script gets

| Object | Fields |
|---|---|
| `request` | `method`, `url`, `scheme`, `host`, `port`, `path`, `query`, `headers`, `body` |
| `response` | `status`, `headers`, `body` |
| `context` | `flowId`, `script`, `client`, `state` |

Header names are in lower case. `body` is text, or `null` when it is binary.

`context.state` keeps its content between runs of the same script, for example to count requests. **Reset state** empties it.

Both functions may be `async`. What you write with `console.log` appears in the console below the code.

## Limits

- A script can't use the network, files or timers.
- It may use 64 MB of memory.
- It has one second per run. You can allow up to 30.
- Response scripts wait for the whole response, up to 32 MB.

When a script fails or takes too long, the request goes through unchanged and is marked in the table.
