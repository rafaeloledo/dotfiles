# Generic portable notebook host.
#
# Automatically uses `/etc/nixos/hardware-configuration.nix` on whichever
# notebook you install it on (falling back to `/dev/disk/by-label/{NIXOS,BOOT}`
# when that file does not exist).
{ ... }:

{
  imports = [
    ../../modules/nixos/hardware-generic.nix
    ../../modules/nixos
    ../../modules/nixos/laptop.nix
  ];

  # Do not change this value after initial NixOS installation.
  # See https://nixos.org/manual/nixos/stable/options#opt-system.stateVersion
  system.stateVersion = "25.11";
}
