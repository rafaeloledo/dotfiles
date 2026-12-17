{ ... }:

let
  terminal = "ghostty";
  fileManager = "nautilus";
  menu = "katana";

  # Generate workspace 1..10 switch & move binds (keys 1..9, 0)
  workspaceBinds = builtins.concatLists (
    builtins.genList (
      i:
      let
        ws = i + 1;
        key = toString (if ws == 10 then 0 else ws);
      in
      [
        "ALT, ${key}, workspace, ${toString ws}"
        "ALT CTRL, ${key}, movetoworkspace, ${toString ws}"
      ]
    ) 10
  );
in
{
  # Mirrors `linux/desktop/hypr/hyprland.lua` in idiomatic Home Manager Nix syntax.
  # Note: Dynamic TABLET vs DP-1 monitor handoff during streaming is driven by
  # `~/.local/scripts/sunshine-tablet-connect` & `sunshine-tablet-disconnect`.
  wayland.windowManager.hyprland = {
    enable = true;
    configType = "hyprlang";
    systemd.enable = true;
    xwayland.enable = true;

    settings = {
      monitor = [
        # Generic fallback: auto-configures any notebook panel (eDP-1) or plugged-in monitor
        ", preferred, auto, auto"
        # Desktop 4K display override
        "DP-1, 3840x2160@60, 0x0, 1.5, bitdepth, 10"
        # Streaming tablet display (enabled on demand via sunshine-tablet-connect):
        # "TABLET, 3200x2136@60, 0x0, 1.6"
      ];

      device = [
        {
          name = "touch-passthrough-1";
          output = "TABLET";
        }
        {
          name = "mouse-passthrough-(absolute)";
          output = "TABLET";
        }
        {
          name = "touch-passthrough";
          output = "TABLET";
        }
        {
          name = "pen-passthrough";
          output = "TABLET";
        }
      ];

      env = [
        "XCURSOR_SIZE,24"
        "HYPRCURSOR_SIZE,24"
      ];

      exec-once = [
        "pkill -x ddc-slider 2>/dev/null; pkill -x yorhabar 2>/dev/null; yorhabar"
        "systemctl --user import-environment WAYLAND_DISPLAY HYPRLAND_INSTANCE_SIGNATURE XDG_CURRENT_DESKTOP"
        "hypridle"
        "systemctl --user restart xdg-desktop-portal-hyprland xdg-desktop-portal"
      ];

      general = {
        gaps_in = 1;
        gaps_out = 9;
        border_size = 1;
        "col.active_border" = "rgba(33ccffee) rgba(00ff99ee) 45deg";
        "col.inactive_border" = "rgba(595959aa)";
        resize_on_border = false;
        allow_tearing = false;
        layout = "dwindle";
      };

      render = {
        cm_auto_hdr = 0;
      };

      decoration = {
        rounding = 10;
        rounding_power = 2;
        active_opacity = 1.0;
        inactive_opacity = 1.0;

        shadow = {
          enabled = true;
          range = 4;
          render_power = 3;
          color = "rgba(1a1a1aee)";
        };

        blur = {
          enabled = true;
          size = 3;
          passes = 1;
          vibrancy = 0.1696;
        };
      };

      animations = {
        enabled = false;

        bezier = [
          "easeOutQuint, 0.23, 1, 0.32, 1"
          "easeInOutCubic, 0.65, 0.05, 0.36, 1"
          "linear, 0, 0, 1, 1"
          "almostLinear, 0.5, 0.5, 0.75, 1"
          "quick, 0.15, 0, 0.1, 1"
        ];

        animation = [
          "global, 1, 10, default"
          "border, 1, 5.39, easeOutQuint"
          "windows, 1, 4.79, easeOutQuint"
          "windowsIn, 1, 4.1, easeOutQuint, popin 87%"
          "windowsOut, 1, 1.49, linear, popin 87%"
          "fadeIn, 1, 1.73, almostLinear"
          "fadeOut, 1, 1.46, almostLinear"
          "fade, 1, 3.03, quick"
          "layers, 1, 3.81, easeOutQuint"
          "layersIn, 1, 4, easeOutQuint, fade"
          "layersOut, 1, 1.5, linear, fade"
          "fadeLayersIn, 1, 1.79, almostLinear"
          "fadeLayersOut, 1, 1.39, almostLinear"
          "workspaces, 1, 1.94, almostLinear, fade"
          "workspacesIn, 1, 1.21, almostLinear, fade"
          "workspacesOut, 1, 1.94, almostLinear, fade"
          "zoomFactor, 1, 7, quick"
        ];
      };

      dwindle = {
        preserve_split = true;
      };

      master = {
        new_status = "master";
      };

      misc = {
        force_default_wallpaper = -1;
        disable_hyprland_logo = false;
        key_press_enables_dpms = true;
        mouse_move_enables_dpms = true;
      };

      input = {
        kb_layout = "us,br";
        kb_variant = "";
        kb_model = "";
        kb_options = "grp:alt_shift_toggle,ctrl:nocaps";
        kb_rules = "";
        follow_mouse = 1;
        sensitivity = -0.7;
        touchpad = {
          natural_scroll = false;
        };
      };

      xwayland = {
        force_zero_scaling = true;
      };

      gesture = [
        "3, horizontal, workspace"
      ];

      bind =
        [
          "ALT, Q, exec, ${terminal}"
          "ALT, C, killactive"
          "ALT, Escape, exec, makoctl dismiss --all"
          "ALT, M, exit"
          "ALT, E, exec, ${fileManager}"
          "SUPER, V, togglefloating"
          "ALT, R, exec, ${menu}"
          "SUPER, R, exec, ${menu}"
          "SUPER, P, pseudo"
          "SUPER SHIFT, R, exec, hyprctl reload"
          "ALT SHIFT, A, exec, pavucontrol"
          "ALT, B, exec, brave"
          "SUPER, N, exec, obsidian"
          ''SUPER SHIFT, S, exec, mkdir -p ~/Screenshots && geom=$(slurp) && [ -n "$geom" ] && grim -g "$geom" - | tee ~/Screenshots/screenshot-$(date +%Y%m%d-%H%M%S).png | wl-copy''
          "SUPER, T, exec, pamixer --default-source -t"
          "SUPER, W, exec, pkill -SIGUSR1 -x yorhabar || yorhabar"
          "SUPER, Tab, workspace, previous"

          # Workspace cycling
          "ALT, bracketright, exec, ~/.local/scripts/nextworkspace"
          "ALT, bracketleft, exec, ~/.local/scripts/previousworkspace"
          "ALT, Page_Up, exec, ~/.local/scripts/previousworkspace"
          "ALT, Page_Down, exec, ~/.local/scripts/nextworkspace"
          "SUPER, Left, exec, ~/.local/scripts/previousworkspace"
          "SUPER, Right, exec, ~/.local/scripts/nextworkspace"
          "SUPER, Up, exec, ~/.local/scripts/previousworkspace"
          "SUPER, Down, exec, ~/.local/scripts/nextworkspace"

          # Window state & focus
          "SUPER, F, fullscreen"
          "ALT, F, fullscreen, 1"
          "SUPER, D, togglefloating"
          "SUPER, H, movefocus, l"
          "SUPER, J, movefocus, d"
          "SUPER, K, movefocus, u"
          "SUPER, L, movefocus, r"

          # Fullscreen screenshots
          "SUPER SHIFT, P, exec, grim - | wl-copy"
          ", Print, exec, grim - | wl-copy"

          # Special workspace & scroll switching
          "SUPER, S, togglespecialworkspace, magic"
          "SUPER, mouse_down, workspace, e+1"
          "SUPER, mouse_up, workspace, e-1"

          # App hotkey passthrough (OBS & Discord PTT)
          "CTRL ALT, S, pass, class:^(com\\.obsproject\\.Studio)$"
          ", Control_L, pass, class:^(discord)$"
          ", Control_R, pass, class:^(discord)$"
        ]
        ++ workspaceBinds;

      # Release + non-inhibiting OCR screenshot & Whisper dictation binds
      bindrn = [
        "ALT, O, exec, ~/.local/scripts/extract_text"
        ", F8, exec, whisper-hud"
      ];

      # Mouse move / resize
      bindm = [
        "ALT, mouse:272, movewindow"
        "ALT, mouse:273, resizewindow"
      ];

      # Locked + repeating volume & brightness binds
      # Brightness tries internal laptop backlight (brightnessctl) first, falling back to DDC/CI
      bindel = [
        ", XF86AudioRaiseVolume, exec, pamixer --increase 5 --set-limit 100"
        ", XF86AudioLowerVolume, exec, pamixer --decrease 5"
        ", XF86AudioMute, exec, pamixer -t"
        "SUPER SHIFT, D, exec, pamixer --default-source --toggle-mute"
        ", XF86MonBrightnessUp, exec, sh -c 'brightnessctl -q set 5%+ 2>/dev/null || ~/.local/scripts/monitor-brightness up'"
        ", XF86MonBrightnessDown, exec, sh -c 'brightnessctl -q set 5%- 2>/dev/null || ~/.local/scripts/monitor-brightness down'"
      ];

      # Locked media playback & laptop lid switch binds
      bindl = [
        ", XF86AudioNext, exec, playerctl next"
        ", XF86AudioPause, exec, playerctl play-pause"
        ", XF86AudioPlay, exec, playerctl play-pause"
        ", XF86AudioPrev, exec, playerctl previous"
        ", switch:on:Lid Switch, exec, ~/.local/scripts/lock-screen"
      ];

      windowrulev2 = [
        "suppressevent maximize, class:.*"
        "nofocus, class:^$, title:^$, xwayland:1, floating:1, fullscreen:0, pinned:0"
        "float, class:^(hyprland-run)$"
        "move 20 monitor_h-120, class:^(hyprland-run)$"
        "float, class:^(xmrig-blade-ui)$"
        "center, class:^(xmrig-blade-ui)$"
      ];
    };
  };

  # Mirrors `linux/desktop/hypr/hypridle.conf`
  services.hypridle = {
    enable = true;
    settings = {
      general = {
        lock_cmd = "~/.local/scripts/lock-screen";
        before_sleep_cmd = "~/.local/scripts/lock-screen --wait";
        after_sleep_cmd = "hyprctl dispatch dpms on";
      };

      listener = [
        {
          timeout = 120;
          on-timeout = ''hyprctl -j monitors | grep -Eq '"name":[[:space:]]*"TABLET"' || (sleep 1 && hyprctl dispatch dpms off)'';
          on-resume = ''hyprctl dispatch dpms on && (hyprctl -j monitors | grep -Eq '"name":[[:space:]]*"DP-1"' && ~/.local/scripts/monitor-brightness restore || true)'';
        }
        {
          timeout = 300;
          on-timeout = "~/.local/scripts/lock-screen";
        }
      ];
    };
  };

  # Mirrors `linux/desktop/hypr/hyprlock.conf`
  programs.hyprlock = {
    enable = true;
    settings = {
      "$font" = "Monospace";

      general = {
        hide_cursor = false;
      };

      animations = {
        enabled = true;
        bezier = "linear, 1, 1, 0, 0";
        animation = [
          "fadeIn, 1, 5, linear"
          "fadeOut, 1, 5, linear"
          "inputFieldDots, 1, 2, linear"
        ];
      };

      background = [
        {
          monitor = "";
          path = "screenshot";
          blur_passes = 3;
        }
      ];

      input-field = [
        {
          monitor = "";
          size = "20%, 5%";
          outline_thickness = 3;
          inner_color = "rgba(0, 0, 0, 0.0)";

          outer_color = "rgba(33ccffee) rgba(00ff99ee) 45deg";
          check_color = "rgba(00ff99ee) rgba(ff6633ee) 120deg";
          fail_color = "rgba(ff6633ee) rgba(ff0066ee) 40deg";

          font_color = "rgb(143, 143, 143)";
          fade_on_empty = false;
          rounding = 15;

          font_family = "$font";
          placeholder_text = "Input password...";
          fail_text = "$PAMFAIL$FPRINTFAIL";
          dots_spacing = 0.3;

          position = "0, -20";
          halign = "center";
          valign = "center";
        }
      ];

      label = [
        {
          monitor = "";
          text = "$TIME";
          font_size = 90;
          font_family = "$font";
          position = "-30, 0";
          halign = "right";
          valign = "top";
        }
        {
          monitor = "";
          text = ''cmd[update:60000] date +"%A, %d %B %Y"'';
          font_size = 25;
          font_family = "$font";
          position = "-30, -150";
          halign = "right";
          valign = "top";
        }
        {
          monitor = "";
          text = "$LAYOUT[us,br]";
          font_size = 24;
          onclick = "hyprctl switchxkblayout all next";
          position = "250, -20";
          halign = "center";
          valign = "center";
        }
      ];
    };
  };
}
