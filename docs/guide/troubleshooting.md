---
title: Troubleshooting
description: Common problems and what to do about them.
---
## Nothing shows up

- Look at the status bar at the bottom. It should say **Listening on** and show the port. Press `Ctrl+R` if recording is off.
- The app may not use the proxy. Try `curl -x http://127.0.0.1:9090 http://example.com`. If that shows up, [connect the app](connect.md).
- A filter may hide it. Press `Esc` in the table to clear it.
- Apps often skip the proxy for `localhost`. Use your computer's name or network address in the URL.

## Only tunnels, or certificate errors

The app doesn't trust the root certificate. [Trust it](certificate.md), then restart the app. Firefox, Node.js, Python and Java have [lists of their own](certificate.md#chrome-and-firefox).

## One app fails and others work

The app probably pins its certificate: it accepts only the one its makers built in. Banking apps and some system services do this. Right-click the host and choose **Never decrypt this host**, so that the app works again. You won't see what it sends.

## curl on Windows says the revocation check failed

Windows' own curl asks whether a certificate was revoked, and a certificate made on your computer has nobody to ask. Add `--ssl-no-revoke`.

## No internet after quitting

WireCraft puts the system proxy back when it quits. If it was ended by force, it couldn't: start it again and quit it. If you set the proxy by hand, turn it off in the [system's settings](connect.md#the-system-proxy) or [on the phone](phones.md#when-youre-done).

## The port is in use

Another program listens on 9090. Close it, or [choose another port](connect.md#another-port).

## The phone can't connect

- Turn on **Allow other devices** in the proxy settings.
- Allow WireCraft in the computer's firewall. Windows asks the first time.
- Check that both are on the same network, and that it isn't a guest network.

## The window stays blank on Linux

WireCraft draws with the graphics card and needs a Vulkan driver. On Debian and Ubuntu it is in the package `mesa-vulkan-drivers`.

## Report a problem

[Open an issue](https://github.com/GetAppCraft-Inc/wirecraft/issues) with your system, the version and what you did. The log helps: press `Ctrl+K` and choose **Open the logs folder**. Read it first and take out anything private.
