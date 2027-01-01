---
title: Install
description: Install WireCraft on Windows, macOS or Linux, get past the first-start warning, and remove it.
---
Downloads are on the [releases page](https://github.com/GetAppCraft-Inc/wirecraft/releases). If there is none for your system, you can [build WireCraft from source](build.md).

## Windows

You need Windows 10 or 11, 64-bit.

1. Run `WireCraft-windows-x64-setup.exe`, or the `.msi` if you prefer that.
2. If Windows shows "Windows protected your PC", choose **More info**, then **Run anyway**. The warning appears because the installer isn't signed by a registered publisher yet.
3. Start WireCraft from the Start menu.

## macOS

The download runs on Apple silicon and Intel. It is added to a release some time after the others, so it may be missing from a new one.

1. Open `WireCraft-macos-universal.dmg` and drag WireCraft to Applications.
2. Open WireCraft once. macOS refuses, because the app isn't signed by a registered developer yet.
3. Go to **System Settings ▸ Privacy & Security** and choose **Open Anyway**.

## Linux

You need a 64-bit system as new as Ubuntu 22.04 or Debian 12.

**AppImage:** make it executable, then start it.

```sh
chmod +x WireCraft-linux-x64.AppImage
./WireCraft-linux-x64.AppImage
```

**Debian and Ubuntu:**

```sh
sudo apt install ./WireCraft-linux-x64.deb
```

**Fedora:**

```sh
sudo dnf install ./WireCraft-linux-x64.rpm
```

If the window stays blank, see [Troubleshooting](troubleshooting.md#the-window-stays-blank-on-linux).

## Check a download

`SHA256SUMS.txt` on the releases page has the checksum of every file.

```sh
sha256sum --check --ignore-missing SHA256SUMS.txt
```

## Update

WireCraft looks for a new version every six hours and downloads it. When it is ready, **Restart to update** appears in the toolbar. Your settings, sessions and root certificate stay; captured requests are lost unless you save them as a session first.

This works for the Windows setup program, the AppImage and the macOS app. With a `.deb`, `.rpm` or `.msi`, WireCraft only tells you about the new version. Download it and install it over the old one.

To switch this off, open **Setup & settings ▸ Updates**.

## Remove

1. Turn off the system proxy and remove the proxy from your phones, so they don't look for WireCraft when it is gone.
2. Remove **WireCraft Root CA** from every system, browser and device that trusts it.
3. Uninstall the app, then delete [its folders](privacy.md#where-your-files-are).
