{
  config,
  username,
  ...
}:

let
  inherit (config.lib.file) mkOutOfStoreSymlink;
  dotfilesDir = "${config.home.homeDirectory}/dotfiles";
in
{
  imports = [
    ./packages.nix
    ./shell.nix
    ./terminal.nix
    ./desktop
    ./firefox.nix
    ./editors.nix
    ./services.nix
  ];

  home = {
    inherit username;
    homeDirectory = "/home/${username}";

    # Do not change after initial Home Manager activation.
    stateVersion = "25.11";

    # Mirrors `linux/system/environment.d/session-vars.conf` & `shared/shell/fish/config.fish`
    sessionVariables = {
      EDITOR = "nvim";
      GTK_SCALE = "1";
      ELECTRON_OZONE_PLATFORM_HINT = "wayland";
    };

    # Mirrors PATH entries from `shared/shell/fish/config.fish`
    sessionPath = [
      "$HOME/bin"
      "$HOME/.local/bin"
      "$HOME/.local/scripts"
      "$HOME/.cargo/bin"
      "$HOME/.npm-global/bin"
      "$HOME/go/bin"
      "$HOME/.config/emacs/bin"
      "$HOME/.lmstudio/bin"
    ];

    # Out-of-store symlinks for live scripts & wallpapers (mirrors `just archlinux-link`)
    file = {
      ".local/scripts".source = mkOutOfStoreSymlink "${dotfilesDir}/linux/system/scripts";
      "wallpapers".source = mkOutOfStoreSymlink "${dotfilesDir}/linux/wallpapers";
    };
  };

  # Mirrors `~/.config/environment.d/session-vars.conf` for systemd user units
  systemd.user.sessionVariables = {
    GTK_SCALE = "1";
    ELECTRON_OZONE_PLATFORM_HINT = "wayland";
  };

  xdg.enable = true;

  programs.home-manager.enable = true;
}
