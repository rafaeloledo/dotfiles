# NixOS & Home Manager Configuration

Declarative Nix Flake replicating the current Arch Linux + Hyprland workstation, structured to support both your **desktop** (`archlinux`) and any **generic notebook** (`notebook`).

## Structure

```text
nix/
├── flake.nix                         # Flake entrypoint (`mkHost` / `mkHome`, desktop, notebook, installer ISO)
├── iso/
│   └── default.nix                   # Custom bootable installer ISO with dotfiles + `install-notebook` script
├── pkgs/                             # Local Rust derivations (../linux/desktop/*)
│   ├── default.nix                   # Overlay exporting yorhabar, katana, ddc-slider, xmrig-blade-ui
│   ├── ddc-slider.nix
│   ├── katana.nix
│   ├── yorhabar.nix
│   └── xmrig-blade-ui.nix
├── hosts/
│   ├── notebook/
│   │   └── default.nix               # Generic portable notebook (auto-resolves disk/CPU/hardware)
│   └── archlinux/
│       ├── default.nix               # Desktop host composition + AMD ROCm
│       └── hardware-configuration.nix# Desktop Ryzen 5 5600G + NVMe UUIDs
├── modules/
│   └── nixos/                        # Hardware-agnostic system modules mirroring /etc/* & archlinux.toml
│       ├── hardware-generic.nix      # Imports /etc/nixos/hardware-configuration.nix or falls back to disk labels
│       ├── laptop.nix                # UPower battery, lid switch, thermald, lock-on-login, UTC RTC
│       ├── boot.nix                  # systemd-boot, latest kernel, i2c-dev, zram (zstd, 50%/8GiB), fstrim
│       ├── locale.nix                # America/Bahia, en_US.UTF-8, console/XKB keymap
│       ├── hardware.nix              # Generic Mesa Vulkan/OpenGL, firmware, i2c, QMK, Bluetooth, udev rules
│       ├── audio.nix                 # PipeWire + WirePlumber + ALSA 32-bit + Pulse + rtkit
│       ├── desktop.nix               # SDDM Wayland -> Hyprland, portals, keyring, hyprlock PAM, nix-ld
│       ├── networking.nix            # NetworkManager, Tailscale, OpenSSH, timesyncd, firewall
│       ├── virtualization.nix        # Docker (enabled), libvirtd/QEMU (optional), virt-manager
│       ├── services.nix              # Nix flakes/GC, Flatpak
│       ├── users.nix                 # rgnh55 user, fish shell, hardware & container groups
│       └── packages.nix              # System utilities + Noto/CJK/Emoji/CommitMono/Nerd fonts + themes
└── home/                             # Home Manager modules (native Nix syntax)
    ├── default.nix                   # User env vars (GTK_SCALE, ELECTRON_OZONE_PLATFORM_HINT), scripts & wallpapers
    ├── packages.nix                  # Categorized packages mirroring archlinux.toml + pacman -Qe
    ├── shell.nix                     # Fish aliases/plugins, Zoxide, FZF, Bat, Eza, Git (.gitconfig), Lazygit
    ├── terminal.nix                  # Ghostty (+ custom.css), WezTerm, Tmux, Yazi, Herdr (TOML)
    ├── desktop/
    │   ├── hyprland.nix              # Generic monitor fallback + DP-1 override, brightnessctl/DDC fallback, lid lock, Hypridle, Hyprlock
    │   ├── mako.nix                  # YoRHa Mako notifications & urgency/app rules
    │   ├── gtk.nix                   # Breeze dark GTK3/GTK4 + breeze_cursors + colors.css
    │   └── yorhabar.nix              # YoRHa Bar TOML config, live style.css symlink, Wofi config
    ├── firefox.nix                   # Firefox enterprise policies (AdBlocker Ultimate), user.js, userChrome.css
    ├── editors.nix                   # Neovim (LazyVim symlink + LSP tools) + IDEs/editors
    └── services.nix                  # User systemd units (Sunshine/Apollo, optional Syncthing & Beszel templates)
```

## Installing on a Notebook (One-Command Custom ISO — No Manual Git Clone)

You can build a custom bootable NixOS Installer ISO with your dotfiles and an automated `install-notebook` script baked straight into the image:

### 1. Build & Flash the Custom ISO

```bash
cd ~/dotfiles/nix
nix build .#iso --impure
```

This creates `result/iso/nixos-notebook-installer.iso`. Flash it to a USB stick (or copy it onto a Ventoy drive):

```bash
sudo dd if=result/iso/nixos-notebook-installer.iso of=/dev/sdX bs=4M status=progress oflag=sync
```

### 2. Boot Your Notebook from USB & Install

1. Connect to Wi-Fi (if not on Ethernet):
   ```bash
   nmtui
   ```
2. Run the bundled installer:
   ```bash
   sudo install-notebook
   ```
   It will interactively:
   - List disks and ask which one to wipe (GPT: 512 MiB `BOOT` + ext4 `NIXOS`)
   - Auto-detect your notebook's hardware (`nixos-generate-config`)
   - Copy the bundled dotfiles directly into `/home/rgnh55/dotfiles` (no `git clone` required)
   - Install `notebook` with Home Manager & Hyprland
   - Prompt you to set your `rgnh55` login password
3. Remove the USB drive and `reboot`.

> **Dual-booting on your notebook?** Mount your target partitions manually at `/mnt` and `/mnt/boot`, then run `sudo install-notebook --mounted`. If dual-booting Windows, set `time.hardwareClockInLocalTime = true;` in `hosts/notebook/default.nix`.

### Alternative: Using an Official NixOS ISO

If you install base NixOS from the official Graphical ISO instead, `modules/nixos/hardware-generic.nix` automatically imports the generated `/etc/nixos/hardware-configuration.nix`:

```bash
git clone git@github.com:rafaeloledo/dotfiles ~/dotfiles
cd ~/dotfiles/nix
sudo nixos-rebuild switch --flake .#notebook --impure
```

## Everyday Commands

> **Note on `--impure`:** Required because (1) local Rust crates live in `../linux/desktop/*` outside `nix/`, and (2) `notebook` reads the target machine's `/etc/nixos/hardware-configuration.nix`.

### Rebuild NixOS

```bash
cd ~/dotfiles/nix
sudo nixos-rebuild switch --flake .#notebook --impure   # Generic notebook
sudo nixos-rebuild switch --flake .#archlinux --impure  # Desktop
```

### Standalone Home Manager (also works on Arch Linux)

```bash
cd ~/dotfiles/nix
home-manager switch --flake .#rgnh55@notebook --impure
home-manager switch --flake .#rgnh55@archlinux --impure
```

### Build a local Rust desktop app with Nix

```bash
cd ~/dotfiles/nix
nix build .#yorhabar --impure
nix build .#katana --impure
nix build .#ddc-slider --impure
nix build .#xmrig-blade-ui --impure
```

## Notes on Arch / AUR Differences

- **Apollo (`apollo-git`)**: AUR-only fork of Sunshine; mapped to upstream `pkgs.sunshine` + `systemd.user.services.sunshine`.
- **EasyEffects**: Available natively in nixpkgs (`pkgs.easyeffects`, included in `home/packages.nix`) in addition to `services.flatpak.enable = true`.
- **Hyprland monitors & brightness**: `home/desktop/hyprland.nix` includes `", preferred, auto, auto"` so any notebook panel (`eDP-1`) works automatically alongside the `DP-1` desktop override, and brightness keys automatically try `brightnessctl` (internal backlight) before falling back to `ddcutil` (`~/.local/scripts/monitor-brightness`).
- **AUR-only tools without nixpkgs packages**: `herdr-bin` (config still generated by `home/terminal.nix`), `antigravity`/`antigravity-cli`, `bt-dualboot`, `auto-subs`, `deepseek-cli`, `grok-bot-bin`, `wacli`.
