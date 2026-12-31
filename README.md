# Drive Gauge

A panel or dock applet for the COSMIC desktop. It shows one small gauge per drive, like XFCE's fsguard.

- **Fills up** as the drive does: blue, amber from 80%, red from 90%
- **Hover** for the numbers: free space, total and percent
- **Click** to open the drive's top folder in the file manager
- The system drive (`/`) has a small triangle on top; the others have a bar

It finds the drives by itself and checks every 20 seconds. USB sticks appear when mounted. Network shares and boot partitions are left out. For ZFS it shows the whole pool, including all datasets. There are no settings.

## Install

Needs COSMIC and, on Arch: `sudo pacman -S --needed rust git`

    ./install.sh

That builds it (a few minutes the first time) and installs it for your user only:

- `~/.local/bin/cosmic-applet-drive-gauge`
- `~/.local/share/applications/com.alvarogil.CosmicAppletDriveGauge.desktop`

Then add **Drive Gauge** in COSMIC Settings, Desktop, Panel or Dock, Configure applets.
To remove it, take it off the panel and run `./install.sh remove`.

## If something's wrong

- `cosmic-applet-drive-gauge --list` prints what it sees.
- `journalctl --user -b | grep -i drivegauge` shows its messages.

## How it works

`src/mounts.rs` reads `/proc/self/mounts`. `src/drives.rs` picks one entry per drive and gets the space from `zfs list` or `statvfs`. `src/main.rs` draws the gauges. `Cargo.lock` pins the toolkit commit used by COSMIC 1.12.0. Run the tests with `cargo test --locked`.

It doesn't use the network or write any files. The only programs it runs are `zfs list` and `xdg-open`.

License: GPL-3.0, same as System76's own applets. Written with Claude Code, December 2026.
