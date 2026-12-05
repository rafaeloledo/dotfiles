{ lib, ... }:

{
  # Mirrors `archlinux.toml`: timezone = "America/Bahia", local_rtc = true (Windows dual-boot)
  time = {
    timeZone = "America/Bahia";
    hardwareClockInLocalTime = lib.mkDefault true;
  };

  # Mirrors `/etc/locale.conf`
  i18n.defaultLocale = "en_US.UTF-8";

  # Mirrors `/etc/vconsole.conf`
  console = {
    font = "default8x16";
    keyMap = "us";
  };

  # Mirrors `localectl` X11 layout settings
  services.xserver.xkb = {
    layout = "us";
    model = "pc105+inet";
    options = "terminate:ctrl_alt_bksp";
  };
}
