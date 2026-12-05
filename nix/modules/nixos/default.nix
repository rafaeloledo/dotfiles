{ ... }:

{
  imports = [
    ./boot.nix
    ./locale.nix
    ./hardware.nix
    ./audio.nix
    ./desktop.nix
    ./networking.nix
    ./virtualization.nix
    ./services.nix
    ./users.nix
    ./packages.nix
  ];
}
