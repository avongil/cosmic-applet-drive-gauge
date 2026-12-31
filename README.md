# Drive Gauge

A panel or dock applet for the COSMIC desktop. It shows one small gauge per drive, like XFCE's fsguard.

- **Fills up** as the drive does: blue, amber from 80%, red from 90%
- **Hover** for the numbers: free space, total and percent
- **Click** to open the drive's top folder in the file manager
- **Right-click** for a menu of disk and ZFS tools, which you can edit
- The system drive (`/`) has a small triangle on top; the others have a bar

It finds the drives by itself and checks every 20 seconds. USB sticks appear when mounted. Network shares and boot partitions are left out. For ZFS it shows the whole pool, including all datasets. 
## The right-click menu

The standard menu has disk usage viewers (Baobab, ncdu, gdu), GNOME Disks, and ZFS reports: health, space by dataset, snapshots, live activity and scrub. Tools that aren't installed stay hidden, and the ZFS lines only show on ZFS drives. On Arch: `sudo pacman -S --needed baobab ncdu gdu gnome-disk-utility`

To change it, pick **Edit this menu…**, or open `~/.config/drive-gauge/menu.conf`. Each line is one entry:

    Title | kind | command

The file explains the kinds and the parts that get filled in, such as `{path}` and `{pool}`. Changes show the next time the menu opens. Delete the file to get the original back.

- Disk usage scans stay on the drive you clicked. For Baobab that means its list of excluded locations is replaced each time.
- `ncdu` and `gdu` can delete files (the `d` key), and there's no undo.
- Scrub reads the whole pool to check it, and asks for your password. It carries on after the window closes.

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

`src/mounts.rs` reads `/proc/self/mounts`. `src/drives.rs` picks one entry per drive and gets the space from `zfs list` or `statvfs`. `src/menu.rs` reads the menu file and fills in the commands. `src/main.rs` draws the gauges and the menu. `Cargo.lock` pins the toolkit commit used by COSMIC 1.12.0. Run the tests with `cargo test --locked`.

It doesn't use the network. The only file it writes is the menu file, the first time. On its own it runs only `zfs list`; everything else is what you click.

License: GPL-3.0, same as System76's own applets. Written with Claude Code, December 2026.
