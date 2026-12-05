{ hostname, ... }:

{
  networking = {
    hostName = hostname;
    networkmanager.enable = true;

    firewall = {
      enable = true;
      trustedInterfaces = [ "tailscale0" ];
      allowedTCPPorts = [ 22 ];
    };
  };

  # Mirrors `tailscaled.service`
  services.tailscale.enable = true;

  # Mirrors `sshd.service`
  services.openssh = {
    enable = true;
    settings = {
      PermitRootLogin = "no";
      PasswordAuthentication = true;
    };
  };

  # Mirrors `systemd-timesyncd.service`
  services.timesyncd.enable = true;
}
