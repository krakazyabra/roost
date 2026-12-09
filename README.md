# Roost

Several NetBird networks connected at the same time, on macOS.

The NetBird client keeps one profile connected at a time. Roost runs one stock
`netbird` daemon per network, side by side, and gives them a window and a menu
bar icon: a dashboard of all of them with their traffic and peers, connect and
disconnect each on its own, pick routed networks, change the daemons' settings.
No connection is the main one.

Apple silicon, macOS 12 or later. Version 0.1.6, written against NetBird 0.83.

## Install

1. Install NetBird if it is not there yet: `brew install netbird`, or the
   official app. Roost runs its `netbird` binary and does not ship one.
2. Download `Roost_aarch64.app.tar.gz` from the
   [latest release](https://github.com/krakazyabra/roost/releases/latest),
   unpack it and put `Roost.app` in `/Applications`.
3. The build is not notarized, so macOS refuses to open a downloaded copy.
   Clear the mark once:

   ```sh
   xattr -dr com.apple.quarantine /Applications/Roost.app
   ```

4. Open Roost and install the helper. macOS asks for an administrator password,
   this one time.

That is the last download. Roost looks for a newer version of itself and offers
it in the sidebar, and a click installs it.

Then add a connection: a name and the management URL of the network. Connect
opens the browser for sign-in. A setup key works too, from the menu next to the
button.

Closing the window leaves Roost in the menu bar. Quitting Roost takes every
connection down: the daemons run only while Roost does, also when it crashes or
is killed. The sign-ins stay, so the next time Roost opens, the connections set
to connect on startup come back by themselves.

## Settings

The gear at the bottom of the sidebar, or ⌘,, opens the settings the daemons
keep, a column per connection: routes, IPv6, MTU, the firewall switches,
quantum resistance, the pre-shared key, the SSH server. The Settings tab of a
connection has the same for that connection alone. A change is saved in the
daemon at once and applies the next time the connection connects.

A daemon lets only root turn its SSH server on, allow root logins to it, or
stop asking for a network sign-in. For those Roost asks for an administrator
password and runs itself once as root to save the change.

What makes the daemons fit side by side is not in the list, because Roost sets
it: the interface name, the WireGuard port, DNS and the management URL.

## How it works

```
Roost.app ───── gRPC, one unix socket per daemon ─────┐
    │                                                 ▼
    │ /var/run/roost-helper.sock           netbird 1   utun111   :51831
    ▼                                      netbird 2   utun112   :51832
helper (root) ───── launchd jobs ─────▶    …
    │
    └── /etc/resolver/<domain>
```

Every connection is an unmodified `netbird service run` with its own state
directory, socket, `utun` interface and WireGuard port, kept alive by a launchd
job of its own.

The helper is the only part that runs as root. It starts and removes those jobs
and writes the files in `/etc/resolver`. Its socket is open to members of the
`admin` group.

The app keeps a connection to the helper open for as long as it runs. The helper
starts the daemons when the first one opens and stops them when the last one
closes, so nothing is left connected behind an app that is gone, and nothing
connects at boot.

The app talks to each daemon over the daemon's socket, with the gRPC API the
official client uses.

### DNS

A NetBird daemon expects to be the only one managing DNS on the machine, so
Roost switches that off in every daemon and does the job itself. While a
connection is up, each of its domains has a file in `/etc/resolver` that points
at the resolver inside that tunnel, and the file goes away on disconnect.

The domains are the ones the network announces. For a network that announces
none, add your own in the DNS tab. Files in `/etc/resolver` that Roost did not
write are never touched.

## Limits

- A domain is answered by one connection. When two claim the same one, the
  connection that had it first keeps it, and the DNS tab says who answers.
  Self-hosted networks that kept the default `netbird.selfhosted` domain for
  their peers collide like this.
- A daemon tags its routes with a flag to tell them from another daemon's.
  macOS leaves two flags to hand out, so from the third connection on some
  share one, and a daemon that cleans up after itself can then remove routes of
  the connection it shares with. A stock NetBird running next to Roost counts
  as one more.
- Networks whose routes overlap, and exit nodes in more than one connection at
  a time, are left to the routing table to sort out.
- Disconnect the stock NetBird client from a network before connecting to that
  network in Roost. Two tunnels into one network fight over the same routes.

## Where things are

| Path | What |
| --- | --- |
| `/Library/PrivilegedHelperTools/dev.roost.helper` | the helper |
| `/Library/LaunchDaemons/dev.roost.helper.plist` | the helper's launchd job |
| `/var/run/dev.roost.connection.N.plist` | the launchd job of connection N, while Roost runs |
| `/var/lib/roost/` | the list of connections, and each daemon's keys and sign-in |
| `/var/log/roost/` | `helper.log`, and `N.log` for connection N |
| `/var/run/roost-helper.sock`, `/var/run/roost-N.sock` | sockets |
| `/etc/resolver/<domain>` | DNS while connected; the first line reads `# Roost connection N` |

"Uninstall helper…" in Settings removes all of it, connections included.

## Build

Rust, Node and pnpm.

```sh
pnpm install
pnpm tauri build
```

The app lands in `target/release/bundle/macos/Roost.app`, signed ad hoc.
`pnpm tauri dev` runs it from source. `pnpm dev` alone opens the interface in a
browser with sample data and no daemons, which is how to work on its looks.

```
crates/netbird   the daemon's gRPC API
crates/helper    the root helper
src-tauri        the app: state, tray, window
src              the interface (Svelte)
```

## License

MIT, see `LICENSE`. `proto/netbird/daemon.proto` is NetBird's, under
BSD-3-Clause.
