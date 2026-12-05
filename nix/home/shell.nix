{ pkgs, ... }:

{
  # Mirrors `shared/shell/fish/config.fish`
  programs.fish = {
    enable = true;

    shellAliases = {
      l = "eza -lga --icons";
      ll = "eza -lga --icons";
      lt = "eza --tree";

      cls = "clear";
      cat = "bat -p";

      v = "nvim";

      t = "tmux";
      ta = "tmux a";
      td = "tmux detach";

      g = "git";
      gc = "git checkout -b";
      gci = "git commit";
      gst = "git status";
      gps = "git push";
      gpl = "git pull";
      gl = "git log --graph";
      gw = "git worktree";
      gcl = "git clone";
      gco = "git checkout";
      gbr = "git branch";
      gd = "git diff";
      gaa = "git add .";
      gf = "git fetch";
      gs = "git stash";
      grm = "git rm";

      db = "distrobox";
      cd = "z";
    };

    interactiveShellInit = ''
      set fish_greeting ""
      set fish_user_automatic_suggestion_verbose 1

      set -g theme_color_scheme terminal-dark
      set -g fish_prompt_pwd_dir_length 1
      set -g theme_display_user yes
      set -g theme_hide_hostname no
      set -g theme_hostname always
    '';

    # Mirrors `shared/shell/fish/fish_plugins` (`jethrokuan/z`, `jethrokuan/fzf`)
    plugins = [
      {
        name = "fzf-fish";
        src = pkgs.fishPlugins.fzf-fish.src;
      }
      {
        name = "z";
        src = pkgs.fishPlugins.z.src;
      }
    ];
  };

  programs.zoxide = {
    enable = true;
    enableFishIntegration = true;
  };

  programs.fzf = {
    enable = true;
    enableFishIntegration = true;
  };

  programs.bat.enable = true;
  programs.eza.enable = true;

  # Mirrors `.gitconfig`
  programs.git = {
    enable = true;
    lfs.enable = true;

    settings = {
      user = {
        name = "rafaeloledo";
        email = "rafaeloliveiraledo@gmail.com";
      };

      core = {
        excludesfile = "~/.gitignore";
        editor = "nvim";
        ignorecase = false;
      };

      push = {
        default = "simple";
      };

      color = {
        status = "auto";
        diff = "auto";
        branch = "auto";
        interactive = "auto";
        grep = "auto";
        ui = "auto";
      };

      diff = {
        tool = "nvimdiff";
      };

      difftool.nvimdiff = {
        cmd = ''nvim -d "$LOCAL" "$REMOTE"'';
        path = "";
      };

      mergetool.nvimdiff = {
        cmd = ''nvim -d "$LOCAL" "$REMOTE" -ancestor "$BASE" -merge "$MERGED"'';
        trustExitCode = true;
      };

      ghq = {
        root = "~/.ghq";
      };

      safe = {
        directory = "/home/rgnh55/repos/actions-runner/_work/my-app/my-app";
      };

      alias = {
        f = "fetch";
        a = "!git status --short | fzf | awk '{print $2}' | xargs git add";
        d = "diff";
        l = "!git log --graph --oneline --decorate --parents";
        ds = "diff --staged";
        co = "checkout";
        ci = "commit";
        ca = "commit -a";
        ps = "!git push origin $(git rev-parse --abbrev-ref HEAD)";
        pl = "!git pull origin $(git rev-parse --abbrev-ref HEAD)";
        st = "status";
        br = "branch";
        ba = "branch -a";
        bm = "branch --merged";
        bn = "branch --no-merged";
        df = "!git hist | fzf | awk '{print $2}' | xargs -I {} git diff {}^ {}";
        hist = ''log --pretty=format:"%Cgreen%h %Creset%cd %Cblue[%cn] %Creset%s%C(yellow)%d%C(reset)" --graph --date=relative --decorate --all'';
        llog = ''log --graph --name-status --pretty=format:"%C(red)%h %C(reset)(%cd) %C(green)%an %Creset%s %C(yellow)%d%Creset" --date=relative'';
        open = "!hub browse";
        type = "cat-file -t";
        dump = "cat-file -p";
        find = ''!f() { git log --pretty=format:"%h %cd [%cn] %s%d" --date=relative -S'pretty' -S"$@" | fzf | awk '{print $1}' | xargs -I {} git diff {}^ {}; }; f'';
        edit-unmerged = "!f() { git ls-files --unmerged | cut -f2 | sort -u ; }; vim `f`";
        add-unmerged = "!f() { git ls-files --unmerged | cut -f2 | sort -u ; }; git add `f`";
      };
    };
  };

  # Mirrors `shared/terminal/lazygit/config.yml`
  programs.lazygit = {
    enable = true;
    settings = {
      customCommands = [
        {
          key = "C";
          command = "git cz";
          description = "commit with commitizen";
          context = "files";
          loadingText = "opening commitizen commit tool";
          output = "terminal";
        }
      ];
    };
  };
}
