{
  pkgs,
  username,
  ...
}:

{
  programs.fish.enable = true;

  # Mirrors `rgnh55` user, fish login shell, and groups (`i2c`, `video`, `wheel` + docker/networkmanager/libvirtd)
  users.users.${username} = {
    isNormalUser = true;
    shell = pkgs.fish;
    extraGroups = [
      "wheel"
      "video"
      "i2c"
      "docker"
      "networkmanager"
      "libvirtd"
      "input"
    ];
  };
}
