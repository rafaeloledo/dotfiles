{
  config,
  pkgs,
  ...
}:

let
  tomlFormat = pkgs.formats.toml { };
  inherit (config.lib.file) mkOutOfStoreSymlink;
  dotfilesDir = "${config.home.homeDirectory}/dotfiles";
in
{
  # Mirrors `linux/desktop/yorhabar/config.toml`
  xdg.configFile."yorhabar/config.toml".source = tomlFormat.generate "yorhabar-config.toml" {
    bar = {
      position = "top";
      layer = "top";
      height = 34;
      exclusive = true;
      left = [
        "clock"
        "sep"
        "window"
      ];
      center = [ "workspaces" ];
      right = [
        "custom:xmrig"
        "custom:ngrok"
        "custom:aur"
        "network"
        "cpu"
        "memory"
        "audio"
        "custom:brightness"
        "battery"
        "tray"
      ];
    };

    monitors.TABLET = {
      height = 46;
      css_class = "tablet";
    };

    clock = {
      format = "%A   %Y-%m-%d   %H · %M · %S";
      interval = 1;
      calendar = true;
      calendar_month_color = "#c8a86a";
      calendar_weekday_color = "#808090";
      calendar_today_color = "#4fc8c8";
    };

    sep = {
      text = "  ·  ";
    };

    window = {
      format = "{class}  {title}";
      empty = "desktop";
      max_length = 64;
    };

    workspaces = {
      show_arrows = true;
      prev_icon = "󰅁";
      next_icon = "󰅂";
      prev_cmd = "~/.local/scripts/previousworkspace";
      next_cmd = "~/.local/scripts/nextworkspace";
    };

    network = {
      interval = 5;
      wifi_format = "󰤨  {essid}";
      ethernet_format = "";
      disconnected_format = "󰤭  offline";
      on_click = "nm-connection-editor";
    };

    cpu = {
      format = "󰍛  {usage:02}%";
      interval = 2;
      warn = 75;
      crit = 90;
    };

    memory = {
      format = "󰘚  {used}G";
      interval = 5;
      warn = 75;
      crit = 90;
    };

    audio = {
      format = "{icon}  {volume}%";
      muted_format = "󰝟  muted";
      scroll_step = 2;
      on_click = "pavucontrol";
      on_right_click = "pamixer -t";
    };

    battery = {
      interval = 10;
      good = 95;
      warn = 30;
      crit = 15;
    };

    tray = {
      icon_size = 14;
      spacing = 8;
    };

    custom = [
      {
        name = "xmrig";
        exec = "~/.local/scripts/xmrig-blade --bar";
        interval = 2;
        signal = 13;
        on_click = "~/.local/scripts/xmrig-blade --ui";
        on_right_click = "~/.local/scripts/xmrig-blade --toggle-pause";
        on_middle_click = "~/.local/scripts/xmrig-blade --stop";
        hide_if_empty = true;
      }
      {
        name = "ngrok";
        exec = "~/.local/scripts/ngrok-ddc --bar";
        interval = 5;
        signal = 12;
        on_click = "~/.local/scripts/ngrok-ddc --click";
        on_right_click = "~/.local/scripts/ngrok-ddc --restart";
        hide_if_empty = true;
      }
      {
        name = "aur";
        exec = "~/.local/scripts/aur-versions";
        interval = 1800;
        signal = 11;
        on_click = "~/.local/scripts/aur-versions --notify";
        hide_if_empty = true;
      }
      {
        name = "brightness";
        exec = "ddc-slider status";
        interval = 0;
        signal = 10;
        on_click = "ddc-slider popup";
        on_scroll_up = "ddc-slider up";
        on_scroll_down = "ddc-slider down";
        hide_if_empty = false;
      }
    ];
  };

  # Symlink live stylesheet so `yorhabar reload` (SIGUSR2) picks up edits immediately
  xdg.configFile."yorhabar/style.css".source =
    mkOutOfStoreSymlink "${dotfilesDir}/linux/desktop/yorhabar/style.css";

  # Mirrors `linux/desktop/wofi/config`
  xdg.configFile."wofi/config".text = ''
    show=run
    width=1200
    height=600
    x-offset=0
    y-offset=0
    anchor=center
  '';
}
