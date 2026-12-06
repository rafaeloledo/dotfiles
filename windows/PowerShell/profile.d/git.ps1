function gc { git checkout -b @args }
function gci { git commit @args }
function gst { git status @args }
function gps { git push @args }
function gpl { git pull @args }
function gl { git log --graph @args }
function gw { git worktree @args }
function gcl { git clone @args }
function gco { git checkout @args }
function gbr { git branch @args }
function gd { git diff @args }
function gaa { git add . @args }
function gf { git fetch @args }
function gs { git stash @args }
function grm { git rm @args }

function Invoke-SubRepoGit {
    param([scriptblock]$Action)
    $origin = Get-Location
    try {
        Get-ChildItem -Directory | Where-Object { Test-Path (Join-Path $_.FullName '.git') } | ForEach-Object {
            Set-Location $_.FullName
            Write-Host $_.BaseName -ForegroundColor Green
            & $Action
        }
    } finally {
        Set-Location $origin
    }
}

function pall { Invoke-SubRepoGit { git pull origin } }
function st   { Invoke-SubRepoGit { git status } }
