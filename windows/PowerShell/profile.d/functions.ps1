Remove-Alias cat -ErrorAction SilentlyContinue
function cat {
    bat --plain --color=always @args
}

Remove-Alias history -ErrorAction SilentlyContinue
function history {
    cat (Get-PSReadlineOption).HistorySavePath
}

function tree {
    eza -lA --tree --git-ignore --color=always --color-scale=all --color-scale-mode=gradient -F=always --icons=always -I="node_modules" @args
}

function ll {
    eza -lA --color=always --color-scale=all --color-scale-mode=gradient -F=always --icons=always -I="node_modules" @args
}

function which ($command) {
    Get-Command $command -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Path -ErrorAction SilentlyContinue
}

function pics    { Set-Location "$env:USERPROFILE\OneDrive\Imagens\Capturas de tela" }
function vids    { Set-Location "$env:USERPROFILE\Videos" }
function roaming { Set-Location $env:APPDATA }
function appdata { Set-Location $env:LOCALAPPDATA }
function config  { Set-Location "$env:USERPROFILE\.config" }

# Run yazi in the current Alacritty window at 2x font size.
# Uses `alacritty msg config` to live-update the running instance, then resets on exit.
function yazi {
    try {
        alacritty msg config "font.size=24" 2>$null
        yazi.exe @args
    } finally {
        alacritty msg config --reset 2>$null
    }
}
