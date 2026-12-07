# Manual: sync `cloud_` from macOS to Ubuntu

Keep `/Users/omar/work/cloud_` on the Mac in sync with `/home/omar/work/cloud_` on Ubuntu, using Mutagen GUI.

The app and the Mutagen background service (the daemon) run on the **Mac**. They reach Ubuntu over SSH and set up
Mutagen's helper there automatically, so Ubuntu only needs an SSH server.

> The macOS version of the app has not been run on a real Mac yet. If a screen differs from this manual, the
> CLI command in step 5 does the same thing.

## 1. On Ubuntu (one time)

```sh
sudo apt install openssh-server      # lets the Mac connect
mkdir -p /home/omar/work/cloud_
hostname -I                          # note the IP, e.g. 192.168.1.50
```

## 2. On the Mac: set up an SSH key (one time)

A key lets Mutagen reconnect by itself after sleep or a reboot, without asking for a password.

```sh
ssh-keygen -t ed25519                # press Enter at each question
ssh-copy-id omar@192.168.1.50
ssh omar@192.168.1.50                # answer "yes" once, then type exit
```

Optional: add a short name in `~/.ssh/config`. You can then use `ubuntu` in place of the IP everywhere below.

```
Host ubuntu
    HostName 192.168.1.50
    User omar
```

## 3. On the Mac: install the app

1. Copy the `mutagenGui` folder to the Mac. You need Xcode command line tools (`xcode-select --install`), Node 20
   or later, and Rust.
2. Run `./tools/build-macos.sh`.
3. Open `dist/Mutagen GUI_0.1.0_<arch>.dmg` and drag the app to Applications.
4. The first launch is blocked. Go to *System Settings → Privacy & Security → Open Anyway*.

## 4. In the app: Setup page (⌘7)

1. **Mutagen:** install the latest release from here. A copy that is already installed (from Homebrew, say) is fine
   if the app shows no warning for it. SSH syncing needs Mutagen's helper files, and the app warns when a copy
   doesn't have them.
2. **Daemon:** click **Start**, and turn on **Start at login** so syncing comes back after a reboot.

## 5. Create the sync (⌘N)

| Field | Value |
| --- | --- |
| Name | `cloud` |
| Alpha | **Local**, `/Users/omar/work/cloud_` (or click Browse…) |
| Beta | **SSH**, user `omar`, host `192.168.1.50` (or `ubuntu`), folder `/home/omar/work/cloud_` |
| Sync mode | **Two-way safe** if you edit on both machines; **One-way mirror** if Ubuntu should be an exact copy of the Mac |
| Ignore | click the `.DS_Store` suggestion, plus anything else you don't want copied (`node_modules/`, `*.log`…) |

Click **Create session**. If SSH asks a question, such as a host key or a password, a console window opens so you
can answer it. After the first full pass, the session status changes to **Watching for changes**.

Instead of the SSH tab, you can use the **URL** tab with `omar@192.168.1.50:/home/omar/work/cloud_`. The CLI
equivalent is:

```sh
mutagen sync create --name=cloud --ignore=.DS_Store \
  /Users/omar/work/cloud_ omar@192.168.1.50:/home/omar/work/cloud_
```

## 6. Check that it works

```sh
# Mac
echo hi > /Users/omar/work/cloud_/test.txt
# Ubuntu, a second or two later
cat /home/omar/work/cloud_/test.txt
```

## Day to day

- **Tray icon:** green means everything is in sync, orange means a conflict or problem, grey means the daemon is
  stopped. The tray menu can flush, pause or resume all sessions.
- **Conflicts:** in two-way safe mode, a file changed on both sides gets a notification. Open the session, go to
  **Conflicts**, and choose **Keep alpha** (Mac) or **Keep beta** (Ubuntu).
- **Flush** (⚡ on the session) forces a sync right away. **Pause** stops syncing until you resume.
- **Ubuntu's IP changes:** use **Edit** on the session and enter the new host. Better, give Ubuntu a fixed IP or use
  a hostname such as `ubuntu.local`, which needs `avahi-daemon`, usually installed by default.
- **Upper/lower case:** the Mac treats `File.txt` and `file.txt` as the same file and Linux doesn't. If both exist on
  Ubuntu, Mutagen lists them under the session's **Problems**. Rename one of them.
- **Mac asleep or offline:** the session waits and reconnects by itself. Changes made on either side meanwhile sync
  once both machines can reach each other again.
