# dotfiles

Linux dotfiles (Arch + Hyprland). Windows dotfiles live in `github.com/rafaeloledo/windows-dotfiles` and NixOS / Home Manager dotfiles live in `github.com/rafaeloledo/nix-dotfiles`.

## Layout

- `antigravity-cli/`, `gemini/`, `gamepad/` — app configs and global agent skills.
- `hypr/`, `yorhabar/`, `mako/`, `gtk-3.0/`, `gtk-4.0/` — desktop configs.
- `xmrig-blade-ui/` — YoRHa GTK4 overlay & askpass for `xmrig-blade` (`katana`, `whisper-hud`, `yorhabar`, `ddc-slider`, and `yorha-ui` live in `github.com/rafaeloledo/yorha`).
- `nvim/`, `sublime-text/` — editors.
- `fish/`, `atuin/` — shell and history.
- `ghostty/`, `tmux/`, `yazi/`, `lazygit/`, `herdr/` — terminal and CLI tools.
- `environment.d/`, `wireplumber/`, `bin/`, `lib/`, `fhs/` — system configs, executable scripts, and Arch provisioning.
- `wallpapers/` — desktop wallpapers.

## Symlinking

- `just archlinux-link` (see `justfile`).

## Terminal

- **Ghostty** is the primary terminal.
