{ lib, ... }:

{
  # Nix daemon & store hygiene
  nix = {
    settings = {
      experimental-features = [
        "nix-command"
        "flakes"
      ];
      auto-optimise-store = true;
      trusted-users = [
        "root"
        "@wheel"
      ];
    };
    gc = {
      automatic = true;
      dates = "weekly";
      options = "--delete-older-than 14d";
    };
  };

  # Mirrors `[flatpak]` in archlinux.toml (Flathub / EasyEffects)
  services.flatpak.enable = true;

}
