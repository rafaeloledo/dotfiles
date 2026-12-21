set fish_greeting ""

set -g fish_prompt_pwd_dir_length 1
set -gx EDITOR nvim
set -gx XDG_CONFIG_HOME $HOME/.config

alias l "eza -lga --icons"
alias ll "eza -lga --icons"
alias lt "eza --tree"

alias cls clear
alias cat "bat -p"
alias v "nvim"

alias t tmux
alias ta "tmux a"
alias td "tmux detach"

alias g git
alias gc "git checkout -b"
alias gci "git commit"
alias gst "git status"
alias gps "git push"
alias gpl "git pull"
alias gl "git log --graph"
alias gw "git worktree"
alias gcl "git clone"
alias gco "git checkout"
alias gbr "git branch"
alias gd "git diff"
alias gaa "git add ."
alias gf "git fetch"
alias gs "git stash"
alias grm "git rm"

alias db "distrobox"
alias cd z

fish_add_path -g \
    ~/bin \
    ~/.local/bin \
    /usr/local/bin \
    ~/.config/emacs/bin \
    ~/.local/scripts \
    ~/.cargo/bin \
    ~/.nix-profile/bin \
    ~/.npm-global/bin \
    ~/go/bin \
    ~/.lmstudio/bin

if status is-interactive
    type -q fzf; and fzf --fish | source
    type -q zoxide; and zoxide init fish | source
    type -q atuin; and atuin init fish | source
end
