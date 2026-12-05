{
  config,
  pkgs,
  ...
}:

let
  inherit (config.lib.file) mkOutOfStoreSymlink;
  dotfilesDir = "${config.home.homeDirectory}/dotfiles";
in
{
  # Mirrors `shared/editor/nvim` (LazyVim setup linked out-of-store so lazy-lock.json stays writable)
  programs.neovim = {
    enable = true;
    defaultEditor = true;
    viAlias = true;
    vimAlias = true;
    withNodeJs = true;
    withPython3 = true;
    withRuby = false;

    extraPackages = with pkgs; [
      gcc
      ripgrep
      fd
      tree-sitter
      lua-language-server
      stylua
      nil
      nixfmt
    ];
  };

  xdg.configFile."nvim".source = mkOutOfStoreSymlink "${dotfilesDir}/shared/editor/nvim";

  # Mirrors `[packages.editors]` in `archlinux.toml` + `pacman -Qen/-Qem`
  home.packages = with pkgs; [
    android-studio
    arduino-ide
    code-cursor
    neovide
    sublime4
    vscode
    zed-editor
  ];
}
