{ lib, ... }:

{
  # Mirrors `docker.service` (policy = "required" in archlinux.toml)
  virtualisation.docker.enable = true;

  # Mirrors `libvirtd.service` (policy = "optional" in archlinux.toml)
  # Flip to `true` when you need full QEMU/KVM virtual machines.
  virtualisation.libvirtd = {
    enable = lib.mkDefault false;
    qemu = {
      swtpm.enable = true;
    };
  };

  virtualisation.spiceUSBRedirection.enable = true;
  programs.virt-manager.enable = true;
}
