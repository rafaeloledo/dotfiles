dots := env_var('HOME') / "dotfiles"
cfg  := env_var('HOME') / ".config"
home := env_var('HOME')

# Symlink all dotfiles into place.
archlinux-link:
    #!/usr/bin/env bash
    set -eu

    for src in \
        hypr yorhabar mako gtk-3.0 gtk-4.0 \
        environment.d wireplumber \
        ghostty tmux yazi lazygit \
        nvim fish atuin
    do
        ln -nfs "{{dots}}/$src" "{{cfg}}/$(basename "$src")"
    done

    mkdir -p "{{cfg}}/herdr"
    ln -nfs "{{dots}}/herdr/config.toml" "{{cfg}}/herdr/config.toml"

    mkdir -p "{{cfg}}/sublime-text/Packages/User"
    ln -nfs "{{dots}}/sublime-text/Packages/User/Preferences.sublime-settings" \
            "{{cfg}}/sublime-text/Packages/User/Preferences.sublime-settings"

    mkdir -p "{{home}}/.gemini/antigravity-cli"
    ln -nfs "{{dots}}/antigravity-cli/settings.json" \
            "{{home}}/.gemini/antigravity-cli/settings.json"

    mkdir -p "{{home}}/.gemini/config"
    ln -nfs "{{dots}}/gemini/skills" "{{home}}/.gemini/config/skills"

    mkdir -p "{{home}}/.local/bin"
    for f in "{{dots}}/bin/"*; do
        ln -nfs "$f" "{{home}}/.local/bin/$(basename "$f")"
    done
    ln -nfs "{{dots}}/wallpapers" "{{home}}/wallpapers"
    ln -nfs "{{dots}}/.gitconfig" "{{home}}/.gitconfig"

# Build and install all Rust desktop tools (yorha suite + xmrig-blade-ui).
desktop-install: yorha-install xmrig-blade-ui-install

# Build and install the YoRHa desktop suite (katana, whisper-hud, yorhabar, ddc-slider).
yorha-install:
    cargo install --git https://github.com/rafaeloledo/yorha --locked --force

# Build and install the YoRHa GTK4 overlay & askpass for xmrig-blade.
xmrig-blade-ui-install:
    cargo install --path "{{dots}}/xmrig-blade-ui" --locked --force
