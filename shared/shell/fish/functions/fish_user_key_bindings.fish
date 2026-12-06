function fish_user_key_bindings
    bind ctrl-q 'fg 2>&1 | tee ~/fg_output.log > /dev/null; commandline -f repaint'
    bind ctrl-x 'commandline -r fg; commandline -f execute'
    bind ctrl-f tmux_sessionizer

    bind alt-l forward-char
    bind alt-k up-or-search
    bind alt-j down-or-search
    bind ctrl-o yazi
    bind alt-a agy_agent_prompt
    bind ctrl-l 'clear; commandline -f repaint'

    bind \b backward-kill-line
    bind ctrl-alt-d kill-whole-line
    bind ctrl-alt-c fish_clipboard_copy
    bind \e\[3\;5~ kill-word

    # bind --erase --key ctrl-_

    bind --erase \;
    bind --erase \'
    bind --erase \]
    bind --erase \,
    bind --erase \`
    bind --erase \home
    bind --erase \end

    bind alt-left ""
    bind alt-right ""
    bind alt-up ""
    bind alt-down ""

    bind \e\[27\;5\;27~ ""
end
