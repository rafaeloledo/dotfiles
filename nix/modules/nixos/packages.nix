{
  config,
  pkgs,
  ...
}:

{
  # System-wide fonts (mirrors `archlinux.toml` [packages.fonts] + pacman Nerd Fonts + Ghostty CommitMono)
  fonts = {
    fontDir.enable = true;
    packages = with pkgs; [
      noto-fonts
      noto-fonts-cjk-sans
      noto-fonts-cjk-serif
      noto-fonts-color-emoji
      roboto-mono
      commit-mono
      nerd-fonts.fira-code
      nerd-fonts.jetbrains-mono
      nerd-fonts.roboto-mono
      nerd-fonts.ubuntu
    ];
  };

  # System-level utilities, hardware tooling, and icon/cursor themes
  environment.systemPackages = with pkgs; [
    # Base & build tools
    git
    vim
    neovim
    wget
    curl
    just
    pkg-config
    gnumake
    gcc
    patch
    efibootmgr

    # Hardware, storage, display & power diagnostics
    config.boot.kernelPackages.cpupower
    config.boot.kernelPackages.turbostat
    usbutils
    smartmontools
    ntfs3g
    chntpw
    gparted
    ddcutil
    brightnessctl
    vulkan-tools
    clinfo
    android-file-transfer
    scrcpy
    qmk

    # Audio & desktop integration helpers
    alsa-utils
    pamixer
    playerctl
    libnotify
    wl-clipboard
    networkmanagerapplet

    # Themes (GTK / Mako / Cursor)
    papirus-icon-theme
    kdePackages.breeze-icons
    kdePackages.breeze
  ];
}
