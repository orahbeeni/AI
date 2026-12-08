# wifishare

Use one keyboard and mouse across computers on the same network, Deskflow/Synergy style, with
the clipboard (text, rich text, images and files) shared both ways, and optionally one
computer's sound played on the other. An Android app sends files between your phone and these
computers (see [Android phones](#android-phones)). It is built to survive
flaky Wi-Fi: take the server out of range, put it to sleep, or let it come back with a
different IP, and the client reconnects on its own within a second of the server reappearing.

It has a window for everyday use (status, screen arrangement, pairing, copying files, synced
folders, settings) and a command line for scripting and headless machines. Synced folders run
on [Mutagen](https://mutagen.io), which wifishare installs and manages; the full Mutagen tool
set (port forwarding, projects, per-session settings) is in its own *Sync manager* window.

![Screens on the computer that shares its keyboard: the laptop and its two monitors sit to the right](docs/server.png)

| | macOS | Windows | Linux (X11 and Wayland) |
|---|---|---|---|
| Client (is controlled) | yes | yes | yes, via uinput |
| Server (shares its keyboard/mouse) | yes | yes | not yet (clipboard-only) |
| Clipboard sync | yes | yes | yes (X11/XWayland) |
| Send its sound to the other | not yet | not yet | yes (PipeWire/PulseAudio) |
| Play the other's sound | yes | yes | yes |

Tested here: the Linux client (uinput injection, GNOME Wayland) plus every networking and
clipboard path end to end. The macOS and Windows backends compile but have not run on real
machines yet, so expect rough edges there and please report them.

## Build

You need Rust 1.88 or newer (`rustup`) and Node.js 20 or newer. The window is a web page
(`ui/`, Svelte) shown by [Tauri](https://tauri.app) in the system's web view, and the build runs
npm for it. Ubuntu also needs the WebKitGTK development files:

```sh
sudo apt install nodejs npm libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev
```

Then, in this folder:

```sh
cargo build --release          # binary: target/release/wifishare (the page is built into it)
```

Or build and install in one go. Either script restarts a running copy on the new build, and
`--no-build` skips the build.

```sh
./install_mac.sh      # /Applications/wifishare.app, plus `wifishare` in /usr/local/bin
./install_ubuntu.sh   # ~/.local/bin/wifishare, the applications menu entry, the uinput udev rule
```

On the Mac, every rebuild gets a new ad hoc signature. If the cursor will not cross over
afterwards, remove wifishare under Privacy & Security > Accessibility and add it again.

CI (`.github/workflows/wifishare.yml`) builds macOS, Windows and Linux binaries and keeps them
as downloadable artifacts.

## Set up (macOS server, Ubuntu client)

1. **Quit Deskflow** on both machines so two tools are not fighting over the input.
2. **Mac:** run `wifishare` (no arguments opens the window) and choose **Share this computer**.
   macOS asks for **Accessibility** access for the app that started it (Terminal, if you
   launched it from there). The window has a button that opens that settings page. Enable it,
   then press Stop and Start. macOS 15+ may also ask to let it find devices on the local
   network: allow it, because that is how the client finds the Mac after an IP change.
3. **Ubuntu:** run `wifishare` and choose **Be controlled**. The Mac shows up under *Servers on
   this network*. Press **Pair**. Both windows show the same 6-digit code: confirm on Ubuntu,
   allow on the Mac. You only pair once.
4. **Mac:** in *Screens*, drag the ThinkPad to the side of the Mac's screen where it physically
   sits. The change applies immediately.

Closing the window keeps wifishare running in the top bar (tray on Ubuntu, menu bar on the Mac,
notification area on Windows). Click the icon to reopen it; its menu also starts and stops
sharing and pauses or resumes all synced folders. Settings > Startup can start it at login and add it to the applications menu.

The Linux client needs write access to `/dev/uinput`. The window (or `wifishare info`) says
whether it has it and gives the one-time udev rule if not.

![The laptop's view: connected, a clipboard copy just arrived, one synced folder](docs/client.png)

### Without the window

The same steps from a terminal: `wifishare server [--side left]` on the Mac (pairing requests
are approved in that terminal), `wifishare pair [192.168.1.25]` then `wifishare client` on
Ubuntu. Layout lives in `config.toml` (`wifishare init` writes a commented one):

```toml
[[server.clients]]
name = "omar-ThinkPad-P50"   # the client's host name
side = "left"                # left, right, top or bottom of the Mac's screens
```

For running without a desktop session, `packaging/` has a systemd user unit (Ubuntu client) and
a launchd agent (macOS server). Under launchd, grant Accessibility to the binary itself.

## How it stays connected

When a Deskflow server drops off the network, the client often stays stuck. The likely cause is
that the old TCP connection never errors out, so the server refuses the client's new connection
while it still believes the old one is alive. wifishare is built around that failure:

- **Heartbeats** both ways every second. A link silent for 4 s (`network.timeout_ms`) is
  dropped at once, and the client releases every key and button it was holding, so no Ctrl
  gets stuck. The server takes its cursor back if the client had it.
- **A reconnect replaces the old link.** The server never refuses a client because it thinks
  the client is still connected. If the client had control, it keeps it.
- **Never gives up, never waits long.** Backoff is capped at 2 s. Every attempt dials all known
  addresses at once: the configured host name (re-resolved each time), the last address that
  worked, and the latest discovery beacons.
- **Discovery.** The server broadcasts a beacon every second, plus one immediately when its
  network changes. The client also probes while disconnected. A beacon from the server ends any
  backoff, so the client reconnects as soon as the Mac is back, even on a new IP.
- **Network changes and sleep.** Both sides watch their own interfaces and notice waking from
  sleep. If the client's address disappears, it drops the link immediately instead of waiting
  for a timeout.
- **Wi-Fi priority.** Input packets are marked DSCP EF (Wi-Fi's voice queue) and bypass Nagle.
  Clipboard payloads travel on separate connections, so a large file copy never delays a mouse
  movement. Mouse moves that pile up behind a stall are merged into the latest position rather
  than replayed.

## Clipboard

Anything copied on either machine is available to paste on the other right away. Text keeps
its HTML formatting where the apps provide it, and images are sent as PNG.

**Files and folders** are sent when they are copied (up to `clipboard.max_files_mb`, default
2 GB). They land in a cache folder, and the clipboard on the other machine points at them, so
pasting in Finder/Nautilus/Explorer copies them from there. Only the last three received sets
are kept. A copy made while the machines were apart is re-sent when they reconnect, if it is
newer than what the other side has.

## Shared folders

Each computer can publish folders for the other to browse and copy from, in both directions.
In the window, the **Files** tab shows this computer on the left and the other one on the
right. Open a folder on the right, select files, press **Get** to copy them into the folder
open on the left, or select files on the left and press **Send** to copy them into the folder
on the right. Folders are copied whole.

- **Choosing what to share.** Open the folder you want on the left and press *Folders I share*.
  A folder is read-only by default; *Let the other computer add files and folders* lets it send
  files in. The other computer can never overwrite or delete anything: a name that is taken
  gets a number (`report (2).pdf`).
- **Safe by construction.** Only the folders you chose are reachable. Every path is resolved
  and checked on the computer that owns the files, so `..` and symlinks cannot lead out of a
  shared folder, and read-only is enforced there too, not just in the window.
- **Wi-Fi proof.** A copy that is cut off (server out of range, laptop asleep) pauses and
  carries on by itself from the bytes already on disk when the other side is back. An
  unfinished file is kept as `name.wifishare-part` until it is complete.
- **From the command line.** `wifishare files share ~/Documents --name Documents [--write]`,
  `files unshare NAME`, and on a client `files ls [SHARE/PATH]`, `files get SHARE/PATH [DEST]`,
  `files put SHARE/DIR FILE...`.

Opening a remote file and saving straight back to it is not built; copy it, edit it, send it
back.

## Synced folders

The **Sync** tab keeps folders identical between computers: change a file on either side and
the other follows within a second, in both directions. It is a front end for
[Mutagen](https://mutagen.io), which does the syncing over SSH (or between local folders, or
into Docker containers).

- **Install.** The first time, *Install Mutagen* downloads the latest release from GitHub,
  checks it and starts it. It goes into wifishare's own folder; a `mutagen` already on the PATH
  is used too. *Other versions…* picks another release or a binary of your own.
- **New synced folder.** Pick the folder here and the one on the other computer
  (`user@host:~/path`, using your normal SSH setup), and how conflicts are settled. The list
  shows each session's state, progress, conflicts and problems, with pause, resume, flush,
  reset and delete.
- **Sync manager.** The button at the top opens a second window with everything else Mutagen
  does: port forwarding, `mutagen.yml` projects, the daemon, saved endpoints, a console for any
  `mutagen` command, and full per-session settings.

Each computer needs SSH reachable from the one that creates the session; Mutagen copies its own
small agent to the other side over SSH. Your SSH keys and `~/.ssh/config` are used as they are.

## Android phones

The Android app (`../android/wifishare`, built on this crate's networking code) moves files
between your phone and the Mac or Ubuntu machine, one computer at a time.

- **Share menu.** In any app (Photos, Files, a browser), tap Share, then *wifishare: send to
  computer*, then pick the computer. The files go to its Downloads folder (`phone.inbox` changes
  that). The phone cannot see what is in that folder; it can only add to it.
- **Browsing the computer.** The phone shows the folders the computer shares (the same ones as
  the Files tab, with the same read-only and *may add files* rules). Select files and folders
  and tap *Save to phone* to copy them into the phone's Download folder, or *Send files here*
  to copy files into a folder that allows it.
- **Browsing the phone.** Once the phone is linked, it shows up in the Files tab's computer list
  (and under *Phones* on Overview, where *Browse* opens it). The phone shares all of its storage
  as one folder, "Phone". Computers may add files there unless that is switched off on the
  phone, and nothing is ever overwritten or deleted.
- **Switching computers.** Tap the computer's name at the top of the app and pick another one.
  The phone links to one computer at a time.

Phones work whichever mode the computer runs in (sharing its keyboard, or being controlled),
because the phone always does the dialling. While sharing runs, the computer listens and
announces itself on **port + 1** (24901), separately from computer-to-computer traffic. Allow
that port through a firewall if you have one (Ubuntu: `sudo ufw allow 24901`). Pairing works as
for computers: pick the computer in the app (or type its address), then compare the 6-digit
codes on both screens. *Forget* under Phones unpairs a phone. `[phone] enabled = false` turns
phone connections off.

## Sound

On Ubuntu, tick **Play this computer's sound on …** in the window's Sound card (or set
`audio.send = true`). Everything Ubuntu plays then comes out of the Mac's speakers or
headphones, typically 50–100 ms later. That is fine for music, videos and calls, though lip-sync
may drift slightly.

- While sending, Ubuntu's own output is switched to a virtual "wifishare" device, so its
  speakers go quiet. Tick *Keep playing it here too* to hear it on both machines.
- When sending stops, or the Mac leaves the network, Ubuntu's previous output comes back. A
  small watchdog process restores it even if wifishare crashes.
- The sound is uncompressed 48 kHz stereo (about 1.5 Mbit/s, nothing silent is sent) over UDP,
  encrypted with a key agreed over the paired link. The Mac buffers `audio.buffer_ms` (40 ms by
  default) to ride out Wi-Fi hiccups; raise it if the sound crackles on a busy network.

## Keyboard

Keys are sent as physical key positions, so the receiving machine's keyboard layout decides
the character. Between a Mac and a non-Mac, **Cmd and Ctrl are swapped** by default, so Cmd+C
on the Mac keyboard is Ctrl+C on Ubuntu. Turn it off with `swap_cmd_ctrl = false` under
`[server]` or per client.

## Security

Machines pair once, comparing a 6-digit code derived from a Noise (`XX_25519_ChaChaPoly`)
handshake, so nobody in the middle can impersonate either side. After that, only paired keys
are accepted and everything (keystrokes included) is encrypted. Keys live in the config folder
(`identity.key`, `peers.toml`). `wifishare forget <name>` unpairs a machine.

## Commands

```
wifishare                 # open the window (same as `wifishare gui`)
wifishare server [--side left|right|top|bottom] [--no-input]
wifishare client [SERVER]
wifishare pair [SERVER]
wifishare info            # key, paired machines, monitors, permission problems
wifishare init            # write a commented config.toml
wifishare forget NAME
wifishare files share|unshare|ls|get|put ...   # shared folders (see above)
wifishare test-inject     # move the pointer in a square to check injection
```

Add `-v` for debug logging. `--config-dir DIR` keeps everything in one folder, for running
several instances on one machine.

## Known limits

- Linux cannot be a server yet: capturing input on Wayland needs the InputCapture portal.
- The Windows server leaves the cursor visible, parked in the middle of the screen, while a
  client is in control.
- macOS ignores event taps while a password field has Secure Input on. Typing a password on the
  Mac itself is unaffected, but keys do not reach the client during that time.
- Media keys (volume, play) on the Mac keyboard still act on the Mac.
- Sound goes from Linux to the others only. Sending a Mac's or a Windows PC's sound is not
  built yet, and neither is microphone sharing.
- Shared folders: the window copies files and folders but does not open them in place, and
  dragging files between the window and the file manager is not supported (use the buttons).
  A server cannot be browsed from a client's command line, only from the window.
- Phones: Android only. Only one computer is linked at a time, and switching stops copies that
  are still running with the computer you leave. A computer in *Be controlled* mode accepts
  phones only after it has been paired with a server.
- The window, tray and Sync pages have only run on Linux so far. The Windows build compiles;
  the macOS one is built by CI only. Expect rough edges on both.
- Synced folders need SSH set up between the computers by hand; wifishare's pairing does not
  set it up yet.

## Tests

```sh
cargo test --workspace   # switching logic, key tables, encryption, framing, dead-link detection, pairing, Mutagen parsing
scripts/run_e2e.sh       # Linux/macOS: two local instances, file-backed clipboards, logged input
scripts/xsession.sh start   # Linux: the window on a hidden X display (Xvfb), isolated settings
```

`scripts/xsession.sh` runs the window with a temporary HOME, port 24970 and fake input,
clipboard and sound, so it never touches the real setup; `shot` takes a screenshot, `drive`
clicks and types (`scripts/xdrive.py`), `stop` cleans up.

The end-to-end script pairs two instances, then checks clipboard text and files both ways, a
large clipboard over a bulk connection, a frozen server (detected, reconnected, still syncing),
replay after a restart, finding the server by its beacon alone, and shared folders (browsing,
copying both ways, read-only refusal, refusing paths outside a share, and a large copy that
carries on after the server is stopped and started again).
