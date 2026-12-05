{
  lib,
  pkgs,
  username,
  ...
}:

{
  # Mirrors `/etc/sddm.conf.d/*`: SDDM on Wayland with Hyprland default session
  services.displayManager = {
    sddm = {
      enable = true;
      wayland.enable = true;
    };
    defaultSession = "hyprland";
    autoLogin = {
      enable = lib.mkDefault true;
      user = username;
    };
  };

  # Hyprland compositor + XWayland
  programs.hyprland = {
    enable = true;
    xwayland.enable = true;
  };

  # XDG Desktop Portals (Hyprland + GTK fallback)
  xdg.portal = {
    enable = true;
    extraPortals = with pkgs; [
      xdg-desktop-portal-hyprland
      xdg-desktop-portal-gtk
    ];
  };

  # PAM integration required for hyprlock authentication
  security.pam.services.hyprlock = { };

  # Polkit, D-Bus, dconf, and GNOME Keyring (mirrors `gnome-keyring-daemon.socket`)
  security.polkit.enable = true;
  services.dbus.enable = true;
  programs.dconf.enable = true;
  services.gnome.gnome-keyring.enable = true;

  # Allow running dynamically linked unpatched Linux binaries (e.g., mise, AI CLIs)
  programs.nix-ld.enable = true;
}
