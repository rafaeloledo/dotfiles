Set-Alias v 'nvim.exe'
Set-Alias t 'psmux'
Set-Alias neo 'neovide.exe'
Set-Alias g git

function l  { eza -lga --icons @args }
function lt { eza --tree @args }
function ta { psmux a @args }
function td { psmux detach @args }
