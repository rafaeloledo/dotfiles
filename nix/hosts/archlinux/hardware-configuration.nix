# Hardware configuration replicated from the live Arch Linux machine:
#   Motherboard: ASUS TUF GAMING B550M-PLUS
#   CPU/iGPU:    AMD Ryzen 5 5600G with Radeon Vega Graphics
#   NIC:         Realtek RTL8125 2.5GbE
#   Storage:     NVMe (ext4 root + FAT32 /boot ESP, dual-booting Windows)
#
# When installing on a new machine or after repartitioning, regenerate with:
#   nixos-generate-config --show-hardware-config
{
  config,
  lib,
  modulesPath,
  ...
}:

{
  imports = [
    (modulesPath + "/installer/scan/not-detected.nix")
  ];

  boot = {
    initrd = {
      availableKernelModules = [
        "nvme"
        "xhci_pci"
        "ahci"
        "usbhid"
        "usb_storage"
        "sd_mod"
      ];
      kernelModules = [ "amdgpu" ];
    };
    kernelModules = [ "kvm-amd" ];
    extraModulePackages = [ ];
  };

  fileSystems."/" = {
    device = "/dev/disk/by-uuid/36ce1da2-bfbc-493a-aa60-7aaca9902678";
    fsType = "ext4";
    options = [
      "rw"
      "relatime"
    ];
  };

  fileSystems."/boot" = {
    device = "/dev/disk/by-uuid/6D5B-AA20";
    fsType = "vfat";
    options = [
      "fmask=0077"
      "dmask=0077"
    ];
  };

  # Swap is provided by zramSwap in modules/nixos/boot.nix
  swapDevices = [ ];

  networking.useDHCP = lib.mkDefault true;

  nixpkgs.hostPlatform = lib.mkDefault "x86_64-linux";
  hardware.cpu.amd.updateMicrocode = lib.mkDefault config.hardware.enableRedistributableFirmware;
}
