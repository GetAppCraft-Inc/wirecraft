---
title: The root certificate
description: Why WireCraft needs a root certificate, how to trust it on each system, and how to take that back.
---
HTTPS is encrypted between an app and its server. To show what is inside, WireCraft answers the app in the server's name, with a certificate it makes for that host. Your system accepts it only if it trusts the root certificate that signed it.

WireCraft makes this root certificate on your machine the first time it starts. Nobody else has its private key.

> **Keep the key to yourself.** Whoever has it can read the traffic of every device that trusts the certificate. Don't copy the `ca` folder to other people or machines.

![The certificate step: a tab for each system, the install button, the same command to run by hand, and the trust status](../../site/public/img/docs/certificate.webp)

## Trust it on this computer

Open the certificate step: press `Ctrl+K` and choose **Root certificate setup…**. The install button does this:

| System | What happens |
|---|---|
| Windows | Adds it to your user's trusted root certificates. Windows asks you to confirm |
| macOS | Adds it to the System keychain and asks for your password |
| Linux | Adds it to the system's trust store and asks for your password |

The same step shows the command, if you would rather run it yourself. **Trust status** on the right shows what trusts it already.

To check it, open `https://wirecraft.check` in a browser that uses the proxy. WireCraft answers that address itself.

## Chrome and Firefox

On Windows and macOS, Chrome and Edge use the system's certificates. On Linux, Chrome has its own store: choose **Also trust in Chrome (NSS)**.

Firefox has its own store everywhere. On Linux, the **Firefox** tab imports the certificate into your profiles. That needs `certutil`, from the package `libnss3-tools` or `nss`. Elsewhere, open `about:config` in Firefox and set `security.enterprise_roots.enabled` to `true`, so that it uses the system's certificates. Restart Firefox afterwards.

## Node.js, Python and Java

These often bring their own list of certificates. Save the certificate with the **.pem** button, then point them to it.

```sh
# Node.js
export NODE_EXTRA_CA_CERTS=/path/to/wirecraft-root.pem
# Python with requests
export REQUESTS_CA_BUNDLE=/path/to/wirecraft-root.pem
# Java: import it into the JDK's own store
keytool -importcert -cacerts -alias wirecraft -file /path/to/wirecraft-root.pem
```

## Make a new one

If the key might have leaked, choose **Regenerate…** in the certificate step. WireCraft makes a new root certificate, and everything that trusted the old one must trust the new one. Remove the old one from those systems and devices.
