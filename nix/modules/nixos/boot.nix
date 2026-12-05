{ pkgs, ... }:

{
  boot = {
    # Track latest upstream Linux kernel (closest to Arch's `linux` package)
    kernelPackages = pkgs.linuxPackages_latest;

    # Mirrors `archlinux.toml`: kernel_modules = ["i2c-dev"] for DDC/CI brightness control
    kernelModules = [ "i2c-dev" ];

    loader = {
      systemd-boot = {
        enable = true;
        configurationLimit = 10;
        editor = false;
      };
      efi.canTouchEfiVariables = true;
    };
  };

  # Mirrors `/etc/systemd/zram-generator.conf`:
  #   zram-size = min(ram / 2, 8192)
  #   compression-algorithm = zstd
  zramSwap = {
    enable = true;
    algorithm = "zstd";
    memoryPercent = 50;
    memoryMax = 8192 * 1024 * 1024;
  };

  # Mirrors `fstrim.timer` (weekly SSD TRIM)
  services.fstrim.enable = true;
}
