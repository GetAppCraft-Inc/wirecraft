---
title: Your first request
description: From a fresh install to a decrypted HTTPS request in a few minutes.
---
## Set it up

The first start shows three steps.

1. **The proxy.** It is already running on port 9090. If something else uses that port, choose another one.
2. **The certificate.** Choose **Install certificate** and allow the change. [What this does](certificate.md)
3. **Your programs.** Choose **Use as system proxy** to capture everything, [connect a single program](connect.md), or try it with the command below first.

Choose **Start capturing** to close this. You can come back with the settings button in the toolbar.

## Send a request

WireCraft is now listening and recording. Send it something from a terminal:

```sh
curl -x http://127.0.0.1:9090 https://example.com
```

On Windows, call `curl.exe` and add `--ssl-no-revoke`:

```sh
curl.exe --ssl-no-revoke -x http://127.0.0.1:9090 https://example.com
```

A row for `example.com` appears in the table. Select it to see the request at the top right and the response below.

If the row says it is a tunnel, or curl complains about the certificate, the root certificate isn't trusted yet.

## Change a response

1. Right-click the row and choose **Map local…**.
2. Change the body to anything you like. Rules are saved as you type.
3. Close the panel with `Esc` and send the request again.

curl now prints your text. The server wasn't contacted.

## Where to go next

- [Connect your browser and your own apps](connect.md)
- [Filter the table](inspect.md#filter)
- [All rule tools](rules.md)
