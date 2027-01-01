---
title: Phones and tablets
description: Capture traffic from Android and iOS devices on the same network.
---
The phone and the computer must be on the same network, and the network must let them reach each other. Guest networks often don't.

## Let the phone in

Open the certificate step with `Ctrl+K` and **Root certificate setup…**, then the **Android** or **iOS** tab. Choose **Listen on all interfaces**. Without that, only this computer can connect.

> **Everybody on the network can use the proxy then.** Do this on networks you trust, and switch back to **This computer only** in the proxy settings afterwards.

The tab shows the address and port to enter on the phone, and a QR code for the certificate.

## Android

1. Open the Wi-Fi network's settings and set **Proxy** to **Manual**. Enter the address and port.
2. Scan the QR code to download the certificate.
3. In Settings, search for **CA certificate** and install the file from there.

Since Android 7, apps ignore certificates that the user installed, unless the app allows them. For an app of your own, add this to its network security configuration. It only affects debug builds.

```xml
<network-security-config>
  <debug-overrides>
    <trust-anchors>
      <certificates src="user" />
    </trust-anchors>
  </debug-overrides>
</network-security-config>
```

## iPhone and iPad

1. Open **Settings ▸ Wi-Fi**, tap the ⓘ next to your network, then **Configure Proxy ▸ Manual**. Enter the address and port.
2. Scan the QR code and allow the download.
3. Open **Settings ▸ General ▸ VPN & Device Management** and install **WireCraft Root CA**.
4. Open **Settings ▸ General ▸ About ▸ Certificate Trust Settings** and turn on full trust for it.

The fourth step is easy to miss. Without it, HTTPS requests fail.

## When you're done

Set the phone's proxy back to **Off** or **None**. It stays set after WireCraft quits, and the phone then has no connection on that network.
