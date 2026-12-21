# dotfiles

Linux dotfiles (Arch + Hyprland and NixOS / Home Manager). Windows dotfiles live in `github.com/rafaeloledo/windows-dotfiles`.

## Layout

- `antigravity-cli/`, `gamepad/` — app configs.
- `hypr/`, `yorhabar/`, `mako/`, `gtk-3.0/`, `gtk-4.0/` — desktop configs.
- `xmrig-blade-ui/` — YoRHa GTK4 overlay & askpass for `xmrig-blade` (`katana`, `whisper-hud`, `yorhabar`, `ddc-slider`, and `yorha-ui` live in `github.com/rafaeloledo/yorha`).
- `nvim/`, `sublime-text/` — editors.
- `fish/`, `atuin/` — shell and history.
- `ghostty/`, `tmux/`, `yazi/`, `lazygit/`, `herdr/` — terminal and CLI tools.
- `environment.d/`, `wireplumber/`, `bin/`, `lib/`, `fhs/` — system configs, executable scripts, and Arch provisioning.
- `wallpapers/` — desktop wallpapers.
- `nix/` — NixOS / Home Manager flake configuration.

## Symlinking

- `just archlinux-link` (see `justfile`).

## Terminal

- **Ghostty** is the primary terminal.
