# What is left to do

What works is described in the [guide](docs/guide/index.md). Done work is in the git history and the
[releases](https://github.com/GetAppCraft-Inc/wirecraft/releases).

- HTTP/3 and SOCKS5 UDP ASSOCIATE: traffic over UDP isn't captured.
- Charles' binary `.chls` and Proxyman's session files can't be read. Both apps export HAR, and Charles also JSON.
- A GraphQL endpoint at a path without `graphql` in it is shown as JSON: the classifier looks at the path only.
- The system proxy of Linux desktops other than GNOME and KDE has to be set by hand.
- GNOME and KDE: switching the system proxy off turns it off, and doesn't bring back another proxy that was set before.
- Windows installers and the macOS app aren't signed by a registered publisher yet.
