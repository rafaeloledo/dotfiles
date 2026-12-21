{
  config,
  lib,
  username,
  dotfilesRoot,
  ...
}:

let
  inherit (config.lib.file) mkOutOfStoreSymlink;
  dotfilesDir = "${config.home.homeDirectory}/dotfiles";
  binFiles = lib.mapAttrs' (
    name: _: lib.nameValuePair ".local/bin/${name}" { source = mkOutOfStoreSymlink "${dotfilesDir}/bin/${name}"; }
  ) (builtins.readDir (dotfilesRoot + "/bin"));
in
{
  imports = [
    ./packages.nix
    ./shell.nix
    ./terminal.nix
    ./desktop
    ./editors.nix
    ./services.nix
  ];

  home = {
    inherit username;
    homeDirectory = "/home/${username}";

    # Do not change after initial Home Manager activation.
    stateVersion = "25.11";

    # Mirrors `environment.d/session-vars.conf` & `fish/config.fish`
    sessionVariables = {
      EDITOR = "nvim";
      GTK_SCALE = "1";
      ELECTRON_OZONE_PLATFORM_HINT = "wayland";
    };

    # Mirrors PATH entries from `fish/config.fish`
    sessionPath = [
      "$HOME/bin"
      "$HOME/.local/bin"
      "$HOME/.cargo/bin"
      "$HOME/.npm-global/bin"
      "$HOME/go/bin"
      "$HOME/.config/emacs/bin"
      "$HOME/.lmstudio/bin"
    ];

    # Out-of-store symlinks for live bin scripts & wallpapers (mirrors `just archlinux-link`)
    file = binFiles // {
      "wallpapers".source = mkOutOfStoreSymlink "${dotfilesDir}/wallpapers";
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
