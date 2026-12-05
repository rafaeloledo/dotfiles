# Generic hardware & disk resolution module for portable NixOS installations.
#
# Resolution order:
#   1. If `/etc/nixos/hardware-configuration.nix` exists on the target machine
#      (generated automatically by the NixOS graphical installer or
#      `nixos-generate-config`), it is imported directly — resolving the exact
#      disks, filesystem UUIDs, CPU microcode, and kernel modules of that machine.
#   2. Otherwise (e.g., fresh label-based install or CI/pure evaluation), falls
#      back to label-based partitions (`/dev/disk/by-label/NIXOS` and
#      `/dev/disk/by-label/BOOT`) with broad notebook/desktop kernel modules.
{
  config,
  lib,
  modulesPath,
  ...
}:

let
  hasLocalHardwareConfig = builtins.pathExists /etc/nixos/hardware-configuration.nix;
in
{
  imports =
    [ (modulesPath + "/installer/scan/not-detected.nix") ]
    ++ lib.optional hasLocalHardwareConfig /etc/nixos/hardware-configuration.nix;

  # Broad initrd drivers covering NVMe, SATA, USB, and common laptop SD/MMC controllers
  boot.initrd.availableKernelModules = lib.mkDefault [
    "nvme"
    "xhci_pci"
    "ahci"
    "usbhid"
    "usb_storage"
    "sd_mod"
    "sdhci_pci"
    "rtsx_pci_sdmmc"
  ];

  # Fallback label-based mounts (overridden automatically when /etc/nixos/hardware-configuration.nix exists)
  fileSystems = lib.mkIf (!hasLocalHardwareConfig) {
    "/" = {
      device = "/dev/disk/by-label/NIXOS";
      fsType = "ext4";
      options = [
        "rw"
        "relatime"
      ];
    };
    "/boot" = {
      device = "/dev/disk/by-label/BOOT";
      fsType = "vfat";
      options = [
        "fmask=0077"
        "dmask=0077"
      ];
    };
  };

  swapDevices = lib.mkDefault [ ];

  networking.useDHCP = lib.mkDefault true;
  nixpkgs.hostPlatform = lib.mkDefault "x86_64-linux";

  # Enable redistributable firmware (Wi-Fi, Bluetooth, GPU) + both AMD & Intel microcode
  hardware = {
    enableRedistributableFirmware = lib.mkDefault true;
    cpu.amd.updateMicrocode = lib.mkDefault config.hardware.enableRedistributableFirmware;
    cpu.intel.updateMicrocode = lib.mkDefault config.hardware.enableRedistributableFirmware;
  };
}
