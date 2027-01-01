# Mochi Desk Cat

Ultra-lightweight chubby doodle-style **Desktop Pet & Keyboard Cat** written in pure Rust (`x11rb` + `ksni`).

## Features

- **Smooth 30 FPS Procedural Vector Rendering** — Crisp anti-aliased mochi-doodle calico cats rendered directly in memory with zero heavy frameworks.
- **Expressive Faces & Animations** — Sparkling kawaii eyes (`Sparkle`) while typing, sitting idle, and walking; cheerful `^ω^` expression while jumping; natural blinking; cozy short walking legs.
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
./installer.sh --no-autostart   # Install without adding an autostart entry
./installer.sh --uninstall      # Remove desktop launcher, autostart entry, and icon
```

Launch **Mochi Desk Cat** from your application menu or run:

```bash
./run.sh
```

### Wayland Global Input Tip

On Wayland desktops, add your user to the `input` group so the cat can react to keyboard presses and cursor movement while other apps are focused:

```bash
sudo usermod -aG input "$USER"
```

Log out and log back in for the group change to take effect.

## Inspiration & Attribution

- Visual style inspired by **@midnightzooomies** — <https://www.instagram.com/reel/DgQYanaoaG7/>
- Classic dust-cloud scuffle gag inspired by *Tom and Jerry* cartoon tropes.

## Contributors

- **adjieputnug** (Creator & Maintainer)
- **Patricia Hamdoyo** (Contributor)

## License

This project is licensed under the [MIT License](LICENSE).
