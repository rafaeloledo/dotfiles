dots := env_var('HOME') / "dotfiles"
cfg  := env_var('HOME') / ".config"
home := env_var('HOME')

# Symlink all dotfiles into place.
archlinux-link:
    #!/usr/bin/env bash
    set -eu

    for src in \
        linux/desktop/{hypr,wofi,yorhabar,ags,mako,gtk-3.0} \
        linux/system/environment.d \
        shared/terminal/{ghostty,alacritty,tmux,wezterm,zellij,yazi,lazygit} \
        shared/editor/{nvim,sublime-text} \
        shared/shell/fish
    do
        ln -nfs "{{dots}}/$src" "{{cfg}}/$(basename "$src")"
    done

    mkdir -p "{{cfg}}/herdr"
    ln -nfs "{{dots}}/shared/terminal/herdr/config.toml" "{{cfg}}/herdr/config.toml"

    mkdir -p "{{home}}/.local"
    ln -nfs "{{dots}}/linux/system/scripts" "{{home}}/.local/scripts"
    ln -nfs "{{dots}}/linux/wallpapers"     "{{home}}/wallpapers"
    ln -nfs "{{dots}}/.gitconfig"           "{{home}}/.gitconfig"

    # Setup firefox profile prebuilt in a strange way
    for ff_profile in "{{home}}"/.config/mozilla/firefox/*.default* "{{home}}"/.mozilla/firefox/*.default*; do
        [ -d "$ff_profile" ] || continue
        ln -nfs "{{dots}}/linux/apps/firefox/user.js" "$ff_profile/user.js"
        ln -nfs "{{dots}}/linux/apps/firefox/chrome"  "$ff_profile/chrome"
    done

# Build and install the DDC/CI brightness applet.
ddc-slider-install:
    cargo install --path "{{dots}}/linux/desktop/ddc-slider" --force
    rm -f "{{home}}/.cargo/bin/ddc-slider-tui"

# Build and install the Katana command runner overlay.
katana-install:
    cargo install --path "{{dots}}/linux/desktop/katana" --force

# Build and install the YoRHa Bar status bar.
yorhabar-install:
    cargo install --path "{{dots}}/linux/desktop/yorhabar" --force

# Build and install the YoRHa GTK4 overlay & askpass for xmrig-blade.
xmrig-blade-ui-install:
    cargo install --path "{{dots}}/linux/desktop/xmrig-blade-ui" --force

# Install Firefox enterprise policy (uBlock Origin auto-install). Needs sudo.
archlinux-adblocker:
    sudo mkdir -p /etc/firefox/policies
    sudo ln -nfs "{{dots}}/linux/apps/firefox/policies.json" /etc/firefox/policies/policies.json
