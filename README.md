# Mochi Desk Cat

Ultra-lightweight chubby doodle-style **Desktop Pet & Keyboard Cat** written in pure Rust (`x11rb` + `ksni`).

## Features

- **Smooth 30 FPS Procedural Vector Rendering** — Crisp anti-aliased mochi-doodle calico cats rendered directly in memory with zero heavy frameworks.
- **Expressive Faces & Animations** — Sparkling kawaii eyes (`Sparkle`) while typing, sitting idle, watching popcorn, and walking; cheerful `^ω^` expression while jumping and chewing popcorn; natural blinking; cute short walking legs.
- **Multi-Cat Cozy Row & Taskbar Alignment** — Add multiple cats from the system tray; their desks sit snugly side-by-side and align flush above your taskbar using `_NET_WORKAREA`.
- **Media-Aware Modes** — Automatically reacts to playing videos (eating popcorn) and music (dancing, playing **Gibson Les Paul**, **Fender Telecaster**, **Fender Stratocaster**, DJ turntable, synth keyboard with keys facing the cat, and drum kit).
- **Tom & Jerry Scuffles & Bed-Rest Care** — Colliding roaming cats occasionally burst into a classic swirling dust cloud with angry heads, whipping tails, and flailing paws poking out. Losing cats get dizzy with counter-rotating `@_@` spiral eyes and orbiting stars, and after repeated losses rest in bed right where they fought while another cat comes over to care for them.

## Universal Linux Installation

The included [`installer.sh`](installer.sh) works across Linux distributions (`apt-get`, `dnf5`/`dnf`, `rpm-ostree` immutable distros, `pacman`, `zypper`, `xbps-install`, `apk`, `eopkg`, `emerge`, and NixOS guidance). It checks for Rust `>= 1.85` (required for Rust Edition 2024) and installs/updates it via `rustup` automatically when needed.

```bash
git clone https://github.com/adjieputnug/mochi-desk-cat.git
cd mochi-desk-cat
./installer.sh
```

Options:

```bash
./installer.sh --no-autostart               # Install without adding an autostart entry
./installer.sh --install-lockscreen         # Auto-detect DE and install lockscreen integration
./installer.sh --lockscreen-de <TARGET>     # Choose: auto, kde, gnome, x11, wlroots, or all
./installer.sh --uninstall                  # Remove launcher, autostart, icon, and lockscreen files
```

Launch **Mochi Desk Cat** from your application menu or run:

```bash
./run.sh
```

## Multi-DE Lockscreen & Screensaver Support

You can access lockscreen features directly by right-clicking the system tray icon → **Lockscreen**:
- **Number of Cats / Scale / Cat Models** — Quick controls synced straight to your lockscreen config (KDE `kscreenlockerrc`, GNOME `gsettings`, and wlroots wallpaper).
- **Open Lockscreen Settings** — Opens your desktop environment's lockscreen/screensaver settings UI.
- **Install / Update Lockscreen** — Runs `./installer.sh --install-lockscreen` for your current DE.
- **Preview Lockscreen** — Previews the lockscreen animation (`kscreenlocker_greet --testing` on KDE Plasma 6, or fullscreen `--screensaver` elsewhere).

Mochi Desk Cat supports lockscreen/screensaver integration across major Linux Desktop Environments & Compositors:

| Desktop Environment | Integration | Features |
| :--- | :--- | :--- |
| **KDE Plasma 6** *(Wayland & X11)* | Native `Plasma/Wallpaper` QML plugin (`lockscreen/kde-plasma6/`) | Full animations + GUI settings for cat count (`1–6`), scale, and individual cat models directly in **System Settings → Screen Locking → Configure Appearance…** |
| **GNOME** *(45–48, Wayland & X11)* | Native GNOME Shell `unlock-dialog` extension (`lockscreen/gnome-shell/`) | Full animations directly on the GNOME lockscreen + Adwaita preferences (`prefs.js`) for cat count (`1–6`), scale, and individual cat models |
| **XFCE / MATE / Cinnamon** *(X11)* | Native `--screensaver` (`-window-id` / `XSCREENSAVER_WINDOW`) module | Full 30 FPS animations running inside `xfce4-screensaver`, `mate-screensaver`, or `xscreensaver` lockscreen |
| **Hyprland / Sway** *(Wayland)* | Fullscreen pre-lock `--screensaver` + static wallpaper generator (`lockscreen/wlroots/`) | Safe integration keeping native `hyprlock`/`swaylock` PAM authentication intact |

### Useful Lockscreen CLI Flags

```bash
# Run animated lockscreen/screensaver mode (standalone fullscreen or embedded X11 window)
mochi-desk-cat --screensaver --count 3 --cats white_calico,orange_white,black_calico --bg-color "#1b2230"
mochi-desk-cat --screensaver -window-id 0x1a0004f

# Export animated PNG frames for KDE/GNOME lockscreen plugins
mochi-desk-cat --export-lockscreen-assets ./assets

# Export a static lockscreen wallpaper PNG for hyprlock/swaylock
mochi-desk-cat --export-lockscreen-wallpaper ./lockscreen-wallpaper.png --width 1920 --height 1080 --count 3 --bg-color "#1b2230"
```

### Wayland Global Input Tip

On Wayland desktops, add your user to the `input` group so the desktop cat can react to keyboard presses and cursor movement while other apps are focused:

```bash
sudo usermod -aG input "$USER"
```

Log out and log back in for the group change to take effect.

## Inspiration & Attribution

- Visual style inspired by **@midnightzooomies** — <https://www.instagram.com/reel/DgQYanaoaG7/>
- Classic dust-cloud scuffle gag inspired by *Tom and Jerry* cartoon tropes.

## License

This project is licensed under the [MIT License](LICENSE).
