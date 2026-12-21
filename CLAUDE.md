# dotfiles

Linux dotfiles (Arch + Hyprland and NixOS / Home Manager). Windows dotfiles live in `github.com/rafaeloledo/windows-dotfiles`.

## Layout

- `apps/` — app configs (`antigravity-cli`, `gamepad`).
- `desktop/` — Hyprland, `xmrig-blade-ui` (`katana`, `whisper-hud`, `yorhabar`, `ddc-slider`, and `yorha-ui` live in `github.com/rafaeloledo/yorha`), mako, GTK.
- `nvim/`, `sublime-text/` — editors.
- `fish/`, `atuin/` — shell and history.
- `ghostty/`, `tmux/`, `yazi/`, `lazygit/`, `herdr/` — terminal and CLI tools.
- `system/` — environment.d, wireplumber, scripts, and Arch provisioning (`fhs/`).
- `wallpapers/` — desktop wallpapers.
- `nix/` — NixOS / Home Manager flake configuration.

## Symlinking

- `just archlinux-link` (see `justfile`).

## Terminal

- **Ghostty** is the primary terminal.
