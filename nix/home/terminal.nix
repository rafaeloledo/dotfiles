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
  # Primary Linux terminal — mirrors `shared/terminal/ghostty/config` & `custom.css`
  programs.ghostty = {
    enable = true;
    enableFishIntegration = true;

    settings = {
      window-decoration = true;
      font-size = 14;
      font-family = "CommitMono";
      window-padding-x = 0;
      window-padding-balance = true;
      mouse-hide-while-typing = true;
      confirm-close-surface = false;
      background = "#000000";
      background-opacity = 1.0;
      gtk-wide-tabs = false;
      gtk-custom-css = "${config.xdg.configHome}/ghostty/custom.css";
      app-notifications = false;
      desktop-notifications = false;
    };
  };

  xdg.configFile."ghostty/custom.css".text = ''
    headerbar {
      min-height: 28px;
      padding: 0px;
      margin: 0px;
      border: none;
      box-shadow: none;
    }

    headerbar entry,
    headerbar button,
    headerbar separator {
      margin: 0px;
      padding: 0px;
      min-height: 20px;
    }

    headerbar button image {
      margin: 0px;
      padding: 0px;
    }

    tabbar tabbox {
      min-height: 24px;
      padding: 0px;
      margin: 0px;
      margin-top: 6px;
    }

    tabbox tab {
      min-height: 24px;
      padding: 1px 6px 1px;
      margin: 0px;
    }

    tabbox tab label {
      padding: 0px;
      margin: 0px;
    }
  '';

  # Secondary terminal (mirrors `shared/terminal/wezterm`)
  programs.wezterm.enable = true;
  xdg.configFile."wezterm/wezterm.lua".source =
    mkOutOfStoreSymlink "${dotfilesDir}/shared/terminal/wezterm/wezterm.lua";

  # Mirrors `shared/terminal/tmux/tmux.conf`
  programs.tmux = {
    enable = true;
    terminal = "tmux-256color";
    prefix = "C-a";
    baseIndex = 1;
    keyMode = "vi";
    mouse = true;
    historyLimit = 64096;
    focusEvents = true;

    extraConfig = ''
      set -ga terminal-overrides ",tmux-256color:Tc"

      unbind C-b
      unbind n
      unbind q

      # New tab
      bind ^C new-window -c "$HOME"
      bind -r t run-shell "tmux new-window -c '#{pane_current_path}'"

      # Basic binds
      bind ^P previous-window
      bind ^N next-window
      bind ^A last-window
      bind ^D detach
      bind c kill-pane
      bind ^S choose-session
      bind : command-prompt
      bind x swap-pane -D
      bind r command-prompt "rename-window %%"
      bind R source-file ~/.config/tmux/tmux.conf

      set-option -g status-interval 5
      set-option -g automatic-rename on
      set-option -g automatic-rename-format '#{b:pane_current_path}'

      # Status bar colors: black background, white foreground
      set-option -g status on
      set-option -g status-style bg=black,fg=white
      set-option -g status-left-style bg=black,fg=white
      set-option -g status-right-style bg=black,fg=white

      set-window-option -g window-status-current-format " #[bold]#I:#W "
      set-window-option -g window-status-current-style bg=black,fg=white

      set-window-option -g window-status-format " #I:#W "
      set-window-option -g window-status-style bg=black,fg=white

      set-option -g pane-border-style fg=colour235
      set-option -g pane-active-border-style fg=white

      # Move tabs
      bind ^Left swap-window -t -1 \; previous-window
      bind ^Right swap-window -t +1 \; next-window

      # Splits
      bind v split-window -h -c "#{pane_current_path}"
      bind s split-window -v -c "#{pane_current_path}"

      # Misc binds
      bind '"' choose-window
      bind * list-clients

      # Resize
      bind -r -T prefix , resize-pane -L 20
      bind -r -T prefix . resize-pane -R 20
      bind -r -T prefix - resize-pane -D 7
      bind -r -T prefix = resize-pane -U 7

      # Select panes
      bind -r h select-pane -L
      bind -r j select-pane -D
      bind -r k select-pane -U
      bind -r l select-pane -R

      # Copy mode (vi keys + wl-clipboard)
      bind Enter copy-mode
      bind -T copy-mode-vi v send-keys -X begin-selection
      bind -T copy-mode-vi y send-keys -X copy-pipe-and-cancel "wl-copy"
      bind -T copy-mode-vi MouseDragEnd1Pane send-keys -X copy-pipe-and-cancel "wl-copy"

      # Misc options
      set -g detach-on-destroy off
      set -g renumber-windows on
      set -g set-clipboard on
      set-option -g @xdg-open 'open'

      # Display lazygit popup
      bind -r ^G display-popup -d '#{pane_current_path}' -w80% -h80% -E lazygit

      # Run Claude Code in a separate session popup
      bind -r ^Y run-shell '\
        SESSION="claude-$(echo #{pane_current_path} | md5sum | cut -c1-8)"; \
        tmux has-session -t "$SESSION" 2>/dev/null || \
        tmux new-session -d -s "$SESSION" -c "#{pane_current_path}" "claude"; \
        tmux display-popup -w80% -h80% -E "tmux attach-session -t $SESSION"'
    '';
  };

  # Mirrors `shared/terminal/yazi/yazi.toml` (Linux native file(1) MIME detection)
  programs.yazi = {
    enable = true;
    enableFishIntegration = true;
    shellWrapperName = "y";
    settings = {
      mgr = {
        show_hidden = true;
      };
      preview = {
        tab_size = 2;
        max_width = 1920;
        max_height = 1080;
        ueberzug_scale = 10;
      };
    };
  };

  # Mirrors `shared/terminal/herdr/config.toml`
  xdg.configFile."herdr/config.toml".source = tomlFormat.generate "herdr-config.toml" {
    onboarding = false;

    theme = {
      name = "terminal";
      custom = {
        panel_bg = "#000000";
        sidebar_bg = "#000000";
        accent = "#ffffff";
      };
    };

    terminal = {
      new_cwd = "follow";
    };

    keys = {
      prefix = "ctrl+a";

      new_tab = "prefix+t";
      previous_tab = "prefix+ctrl+p";
      next_tab = "prefix+ctrl+n";
      rename_tab = "prefix+r";
      move_tab_previous = "prefix+ctrl+left";
      move_tab_next = "prefix+ctrl+right";
      switch_tab = "prefix+1..9";

      split_vertical = "prefix+v";
      split_horizontal = "prefix+s";
      close_pane = "prefix+c";
      last_pane = "prefix+a";
      focus_pane_left = "prefix+h";
      focus_pane_down = "prefix+j";
      focus_pane_up = "prefix+k";
      focus_pane_right = "prefix+l";

      resize_pane_left = "prefix+comma";
      resize_pane_right = "prefix+.";
      resize_pane_down = "prefix+minus";
      resize_pane_up = "prefix+=";
      resize_mode = "prefix+alt+r";

      detach = "prefix+ctrl+d";
      workspace_picker = [
        "prefix+ctrl+s"
        "prefix+w"
      ];
      reload_config = "prefix+shift+r";
      settings = "prefix+shift+s";
      edit_scrollback = "prefix+enter";

      command = [
        {
          key = "prefix+ctrl+c";
          type = "shell";
          command = "herdr tab create --cwd ~ --focus";
        }
        {
          key = "prefix+x";
          type = "shell";
          command = "herdr pane swap --current --direction right || herdr pane swap --current --direction down || herdr pane swap --current --direction left || herdr pane swap --current --direction up";
        }
        {
          key = "prefix+ctrl+g";
          type = "popup";
          command = "lazygit";
          width = "80%";
          height = "80%";
        }
        {
          key = "prefix+ctrl+y";
          type = "popup";
          command = "claude";
          width = "80%";
          height = "80%";
        }
      ];
    };

    ui = {
      mouse_capture = true;
      copy_on_select = true;
      prompt_new_tab_name = false;
      tab_bar_position = "bottom";
      pane_borders = "auto";
      pane_outer_borders = false;
      pane_gaps = false;
      pane_scrollbars = false;
      sidebar_collapsed_mode = "compact";
    };

    advanced = {
      scrollback_limit_bytes = 10000000;
    };
  };
}
