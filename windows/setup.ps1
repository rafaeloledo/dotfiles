#Requires -RunAsAdministrator

$dotfiles = Split-Path -Parent $PSScriptRoot
$config   = "$env:USERPROFILE\.config"

function ln($t, $l) {
    $parent = Split-Path -Parent $l
    if ($parent -and -not (Test-Path $parent)) {
        New-Item -ItemType Directory -Force -Path $parent | Out-Null
    }
    New-Item -ItemType SymbolicLink -Path $l -Target $t -Force | Out-Null
}

ln "$dotfiles\.gitconfig"                                          "$env:USERPROFILE\.gitconfig"
ln "$dotfiles\shared\editor\nvim"                                  "$env:LOCALAPPDATA\nvim"
ln "$dotfiles\shared\shell\atuin"                                  "$config\atuin"
ln "$dotfiles\windows\autohotkey"                                  "$config\autohotkey"
ln "$dotfiles\windows\komorebi"                                    "$config\komorebi"
ln "$dotfiles\windows\PowerShell\Microsoft.PowerShell_profile.ps1" "$env:USERPROFILE\Documents\PowerShell\Microsoft.PowerShell_profile.ps1"
ln "$dotfiles\windows\PowerShell\powershell.config.json"           "$env:USERPROFILE\Documents\PowerShell\powershell.config.json"
ln "$dotfiles\windows\terminal\psmux"                              "$config\psmux"
ln "$dotfiles\shared\terminal\yazi"                                "$env:APPDATA\yazi\config"
ln "$dotfiles\windows\terminal\alacritty"                          "$env:APPDATA\alacritty"
ln "$dotfiles\shared\terminal\herdr\config.toml"                   "$env:APPDATA\herdr\config.toml"

# Windows Terminal — settings.json under the Store package's LocalState.
Get-ChildItem "$env:LOCALAPPDATA\Packages" -Directory -Filter "Microsoft.WindowsTerminal*" -ErrorAction SilentlyContinue |
    ForEach-Object {
        $wtState = Join-Path $_.FullName "LocalState"
        if (Test-Path $wtState) {
            ln "$dotfiles\windows\terminal\windows-terminal\settings.json" "$wtState\settings.json"
        }
    }

# Firefox user.js and chrome into every existing profile.
$ffRoot = "$env:APPDATA\Mozilla\Firefox\Profiles"
if (Test-Path $ffRoot) {
    Get-ChildItem $ffRoot -Directory |
        Where-Object { $_.Name -match '\.default-release$' } |
        ForEach-Object {
            ln "$dotfiles\shared\apps\firefox\user.js" "$($_.FullName)\user.js"
            ln "$dotfiles\shared\apps\firefox\chrome"  "$($_.FullName)\chrome"
        }
}

# Firefox enterprise policy (AdBlocker Ultimate auto-install).
foreach ($ffDir in @("$env:ProgramFiles\Mozilla Firefox", "${env:ProgramFiles(x86)}\Mozilla Firefox")) {
    if (Test-Path "$ffDir\firefox.exe") {
        ln "$dotfiles\shared\apps\firefox\policies.json" "$ffDir\distribution\policies.json"
    }
}
