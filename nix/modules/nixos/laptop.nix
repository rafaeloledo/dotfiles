# Notebook-specific power, battery, lid, and thermal defaults
{ lib, ... }:

{
  # Battery & power state reporting over D-Bus (used by yorhabar & desktop tools)
  services.upower = {
    enable = true;
    percentageLow = 20;
    percentageCritical = 10;
    percentageAction = 5;
    criticalPowerAction = "Hibernate";
  };

  # Proactive Intel CPU thermal management (harmless no-op on AMD notebooks)
  services.thermald.enable = lib.mkDefault true;

  # Laptop lid behavior: suspend on battery, lock when plugged in
  services.logind.settings.Login = {
    HandleLidSwitch = lib.mkDefault "suspend";
    HandleLidSwitchExternalPower = lib.mkDefault "lock";
    HandleLidSwitchDocked = lib.mkDefault "ignore";
  };

  # Better security on a portable notebook: prompt for password at SDDM by default
  # (mkOverride 900 beats mkDefault 1000 from desktop.nix, while host files at priority 100 can still override it)
  services.displayManager.autoLogin.enable = lib.mkOverride 900 false;

  # Standard UTC hardware clock by default on notebooks (set to `true` in host config if dual-booting Windows)
  time.hardwareClockInLocalTime = lib.mkOverride 900 false;
}
