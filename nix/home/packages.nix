{ pkgs, ... }:

let
  # Mirrors `tesseract` + `tesseract-data-{eng,ind,jpn,por}` from archlinux.toml
  tesseractWithLangs = pkgs.tesseract.override {
    enableLanguages = [
      "eng"
      "ind"
      "jpn"
      "por"
    ];
  };

  # Local Rust desktop applications built via `nix/pkgs/*.nix` from `../linux/desktop/*`
  # Note: evaluating paths outside `nix/` requires `--impure` when running from `nix/`.
  localRustApps = [
    pkgs.ddc-slider
    pkgs.katana
    pkgs.whisper-hud
    pkgs.yorhabar
    pkgs.xmrig-blade-ui
  ];
in
{
  # OBS Studio with background removal plugin (mirrors `obs-studio` + `obs-backgroundremoval`)
  programs.obs-studio = {
    enable = true;
    plugins = with pkgs.obs-studio-plugins; [
      obs-backgroundremoval
    ];
  };

  # User packages categorized to mirror `linux/system/fhs/archlinux.toml` + `pacman -Qe`
  home.packages =
    localRustApps
    ++ (with pkgs; [
      # [packages.core] — Essential CLI utilities, shell & file tooling
      bat
      bc
      btop
      eza
      fastfetch
      fzf
      htop
      jq
      less
      ncdu
      ripgrep
      zip
      zoxide

      # [packages.hyprland] — Wayland compositor helpers & screenshots
      grim
      gtk4-layer-shell
      hyprcursor
      hyprpaper
      hyprpicker
      hyprshot
      slurp
      swaybg
      wl-clipboard
      wlogout

      # [packages.dev] — Development CLIs, runtimes, diagramming & databases
      act
      awscli2
      cloudflared
      gcc-arm-embedded
      gh
      graphviz
      mariadb
      mise
      ngrok
      pandoc
      plantuml
      python3
      rustup

      # [packages.ai] — AI coding assistants
      claude-code
      codex
      opencode

      # [packages.containers] — Containers & virtualization helpers
      distrobox

      # [packages.network] — Sync & streaming
      # Note: `apollo-git` (Sunshine fork) is AUR-only; `sunshine` is the upstream nixpkgs equivalent.
      sunshine
      syncthing

      # [packages.audio] — Audio controls & DSP
      easyeffects
      jamesdsp
      pavucontrol
      qpwgraph

      # [packages.media] — Browsers, creative suite, video, OCR & gaming
      ani-cli
      antimicrox
      blender
      brave
      discord
      gimp
      google-chrome
      kdePackages.kdenlive
      keepassxc
      lutris
      mission-center
      nautilus
      obsidian
      spotify
      tesseractWithLangs
      viewnior
      vlc
      wineWow64Packages.stable
      yt-dlp

      # Crypto / compute utilities present on Arch
      monero-gui
      p2pool
      xmrig

      # AUR-only / external tools without upstream nixpkgs packages (install separately or package locally):
      #   - apollo-git (using upstream `sunshine` above)
      #   - herdr-bin (config is still managed declaratively in `home/terminal.nix`)
      #   - antigravity / antigravity-cli
      #   - bt-dualboot
      #   - auto-subs, deepseek-cli, grok-bot-bin, wacli
    ]);
}
