{
  lib,
  ...
}:

{
  # Generic OpenGL / Vulkan graphics acceleration (Mesa works out-of-the-box for AMD & Intel iGPUs;
  # host-specific extras like AMD ROCm or NVIDIA drivers can extend `hardware.graphics.extraPackages`)
  hardware.graphics = {
    enable = true;
    enable32Bit = true;
  };

  # Broad firmware support for laptop Wi-Fi, Bluetooth, and GPUs
  hardware.enableRedistributableFirmware = lib.mkDefault true;

  # Expose /dev/i2c-* devices to the `i2c` group for ddcutil / ddc-slider
  hardware.i2c.enable = true;

  # QMK / Vial keyboard udev rules (e.g., Silakka54)
  hardware.keyboard.qmk.enable = true;

  # Bluetooth stack (`bluetooth.service` + `blueman`)
  hardware.bluetooth = {
    enable = true;
    powerOnBoot = true;
  };
  services.blueman.enable = true;

  # Power & CPU frequency management (`power-profiles-daemon`, `cpupower.service`)
  services.power-profiles-daemon.enable = true;
  powerManagement.cpuFreqGovernor = lib.mkDefault "schedutil";

  # Removable storage & MTP / GNOME virtual filesystems
  services.udisks2.enable = true;
  services.gvfs.enable = true;

  # Mirrors `/etc/udev/rules.d/50-epomaker.rules` & `50-mechlands.rules`
  services.udev.extraRules = ''
    # Epomaker keyboard HID/USB uaccess
    KERNEL=="hidraw*", SUBSYSTEM=="hidraw", ATTRS{idVendor}=="0c45", ATTRS{idProduct}=="8006", MODE="0660", TAG+="uaccess"
    SUBSYSTEM=="usb", ATTR{idVendor}=="0c45", ATTR{idProduct}=="8006", MODE="0660", TAG+="uaccess"

    # Mechlands keyboard HID/USB uaccess
    KERNEL=="hidraw*", SUBSYSTEM=="hidraw", ATTRS{idVendor}=="3151", ATTRS{idProduct}=="5025", MODE="0660", TAG+="uaccess"
    SUBSYSTEM=="usb", ATTR{idVendor}=="3151", ATTR{idProduct}=="5025", MODE="0660", TAG+="uaccess"
  '';
}
