function ExportPath {
    param(
        [Parameter(Mandatory)][string]$PathToAdd,
        [ValidateSet('User', 'Machine')][string]$Scope = 'User'
    )
    $existing = [Environment]::GetEnvironmentVariable('Path', $Scope)
    $entries = @($existing -split ';' | Where-Object { $_ -ne '' })
    if ($entries -notcontains $PathToAdd) {
        $updated = ($entries + $PathToAdd) -join ';'
        [Environment]::SetEnvironmentVariable('Path', $updated, $Scope)
    }
}

function ExportCurrentPath {
    ExportPath -PathToAdd $pwd.Path -Scope 'User'
}

function GlobalExport {
    param([Parameter(Mandatory)][string]$PathToAdd)
    ExportPath -PathToAdd $PathToAdd -Scope 'Machine'
}
