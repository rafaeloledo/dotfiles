{
  config,
  lib,
  pkgs,
  ...
}:

{
  # Mirrors `syncthing.service` (policy = "optional" in archlinux.toml)
  # Flip to `true` to enable continuous peer-to-peer file synchronization.
  services.syncthing.enable = lib.mkDefault false;

  # User systemd services replicated from `~/.config/systemd/user/` on Arch Linux.
  # Sunshine replaces `apollo.service` (Apollo is a Sunshine fork available in AUR).
  systemd.user.services = {
    sunshine = {
      Unit = {
        Description = "Sunshine game/desktop streaming host (Apollo upstream equivalent)";
        After = [ "graphical-session.target" ];
        PartOf = [ "graphical-session.target" ];
      };
      Service = {
        ExecStart = "${pkgs.sunshine}/bin/sunshine";
        Restart = "on-failure";
        RestartSec = 5;
      };
      Install = {
        WantedBy = [ "graphical-session.target" ];
      };
    };

    # Optional monitoring & bridge user units present on the Arch host.
    # Enable by uncommenting or moving into a host-specific secret/local module.
    #
    # beszel-hub = {
    #   Unit = {
    #     Description = "Beszel Hub";
    #     After = [ "network-online.target" ];
    #     Wants = [ "network-online.target" ];
    #   };
    #   Service = {
    #     Type = "simple";
    #     WorkingDirectory = "${config.home.homeDirectory}/.local/share/beszel/hub";
    #     Environment = [ "APP_URL=http://100.86.95.26:8090" ];
    #     ExecStart = "${config.home.homeDirectory}/.local/bin/beszel serve --http 0.0.0.0:8090";
    #     Restart = "always";
    #     RestartSec = 3;
    #   };
    #   Install.WantedBy = [ "default.target" ];
    # };
    #
    # beszel-agent = {
    #   Unit = {
    #     Description = "Beszel Agent";
    #     After = [ "network-online.target" "beszel-hub.service" ];
    #     Wants = [ "network-online.target" ];
    #   };
    #   Service = {
    #     Type = "simple";
    #     WorkingDirectory = "${config.home.homeDirectory}/.local/share/beszel/agent";
    #     Environment = [
    #       "LISTEN=127.0.0.1:45876"
    #       "DATA_DIR=${config.home.homeDirectory}/.local/share/beszel/agent"
    #     ];
    #     # Supply KEY via EnvironmentFile (e.g. managed with sops-nix / agenix)
    #     ExecStart = "${config.home.homeDirectory}/.local/bin/beszel-agent";
    #     Restart = "always";
    #     RestartSec = 3;
    #   };
    #   Install.WantedBy = [ "default.target" ];
    # };
  };
}
