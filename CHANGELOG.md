# Changelog

## 0.1.6 (2026-12-09)

- Tauri 2.13 and the other dependencies brought up to date.
- serde_json 1.0.157, which closes RUSTSEC-2026-0649, RUSTSEC-2026-0650 and
  RUSTSEC-2026-0659. A crafted JSON could overflow the stack or slip invalid
  JSON past a check. Roost's own code is not affected; the JSON Tauri reads is,
  among it the file the update is learned from.
- The menu bar icon changes between resting and connected in one step, without
  a flicker.

After the update Roost asks to install its helper again, which takes an
administrator password: the helper is of the app's version.

## 0.1.5 (2026-11-26)

- Roost updates itself. It looks for a newer version when it opens and every
  six hours after, and offers it in the sidebar. A click installs it and
  restarts Roost.
- Roost lives on GitHub now, at https://github.com/krakazyabra/roost, under the
  MIT license. The releases are built and published there.

This version is still installed by hand. The ones after it come through the
update.

## 0.1.4 (2026-11-26)

- The traffic graphs are thin smooth lines over a light grid, and go back five
  minutes, an hour or a day. The history is kept for as long as Roost runs.
- A graph also draws the delay to the connection's peers, as a dashed line.
- Roost can open at login, in the menu bar with its window closed. The switch
  is in Settings, and it is off until turned on.
- A notification when a connection goes down by itself: its session expired, it
  was signed out, or it failed.
- Every push is checked in CI: svelte-check, rustfmt, clippy and the tests that
  run on Linux.

After the update Roost asks to install its helper again, which takes an
administrator password: the helper is of the app's version.

## 0.1.3 (2026-11-26)

The first release.

- One stock `netbird` daemon per network, all connected at the same time. No
  connection is the main one.
- A dashboard of every connection with its traffic and peers, and a page per
  connection: peers, routed networks, DNS, settings, details.
- A menu bar icon. Closing the window leaves Roost running there.
- DNS through `/etc/resolver`, a file per domain while its connection is up.
- The daemons' own settings, a column per connection.
- The daemons run only while Roost does. Sign-ins stay, and the connections set
  to connect on startup come back when Roost opens.
