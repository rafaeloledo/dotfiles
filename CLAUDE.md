# dotfiles

Cross-platform dotfiles for Linux (Arch + Hyprland) and Windows.

## Layout

- `shared/` — configs used on both Linux and Windows (nvim, fish, atuin, tmux, yazi, lazygit, herdr, firefox, sublime-text).
- `linux/` — Linux-only: Hyprland, `xmrig-blade-ui` (with `katana`, `whisper-hud`, `yorhabar`, `ddc-slider`, and `yorha-ui` maintained in `github.com/rafaeloledo/yorha`), mako, GTK, system scripts & Arch provisioning (`fhs/`).
- `windows/` — Windows-only: Alacritty, PowerShell profile, psmux, komorebi, autohotkey, Windows Terminal, setup scripts.
- `nix/` — Separate NixOS / Home Manager flake configuration.

## Symlinking

- Linux: `just archlinux-link` (see `justfile`).
- Windows: `windows\setup.ps1` (must run as admin — uses real symlinks, not junctions).

## Terminals

- **Linux:** Ghostty primary.
- **Windows:** **Alacritty** is the terminal. Prefer running TUIs inline in the current terminal.

## Yazi (Windows notes)

- Config lives in `shared/terminal/yazi/yazi.toml` and is symlinked to `%APPDATA%\yazi\config\` by `setup.ps1`.
- Windows has no `file(1)`, so MIME detection uses the `mime-ext` plugin (configured in `yazi.toml`). Install once: `ya pkg add yazi-rs/plugins:mime-ext`.
