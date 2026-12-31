#Requires -Version 7.2
[CmdletBinding()]
param([string]$Tag)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$version = (Get-Content -LiteralPath "$root/package.json" -Raw | ConvertFrom-Json).version
if ($version -cnotmatch '^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$' -or
    ($version.Split('.') | Where-Object { [int]$_ -gt 65535 })) {
    throw 'Expected a numeric major.minor.patch version suitable for Windows file metadata.'
}
$lock = Get-Content -LiteralPath "$root/package-lock.json" -Raw | ConvertFrom-Json -AsHashtable
$tauri = Get-Content -LiteralPath "$root/src-tauri/tauri.conf.json" -Raw | ConvertFrom-Json
$cargo = Get-Content -LiteralPath "$root/Cargo.toml" -Raw
$workspace = [regex]::Match($cargo, '(?ms)^\[workspace\.package\]\s*?[^[]*?^version\s*=\s*"([^"]+)"').Groups[1].Value
foreach ($other in @($workspace, $tauri.version, $lock.version, $lock.packages[''].version)) {
    if ($version -cne $other) { throw "Version mismatch. Expected $version but found '$other'." }
}
if ($PSBoundParameters.ContainsKey('Tag') -and $Tag -cne "v$version") {
    throw "Expected tag v$version for this commit. Found '$Tag'."
}
$version
