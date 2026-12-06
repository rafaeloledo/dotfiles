function fish_prompt -d "Write out the prompt"
    set -l dir (basename (prompt_pwd))
    set -l git_branch (git branch --show-current 2>/dev/null)
    set -l prompt_parts

    if test -n "$git_branch"
        set -a prompt_parts (set_color yellow)"$git_branch"(set_color normal)
    end

    if set -q NIX_SHELL; and test -n "$NIX_SHELL"
        set -a prompt_parts (set_color blue)"󱄅"(set_color normal)
    end

    if set -q TMUX; and test -n "$TMUX"
        set -a prompt_parts (set_color magenta)"(tmux)"(set_color normal)
    end

    if test -n "$dir"
        set -a prompt_parts (set_color brwhite)"$dir"(set_color normal)
    end

    printf '%s\n' (string join " " $prompt_parts)
    printf '%s ' (set_color red)';'(set_color normal)
end
