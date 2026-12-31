#Requires -Version 7.2
[CmdletBinding()]
param([switch]$SkipInstaller,[switch]$Offline)
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path -Parent $PSScriptRoot)
function Assert-Step([string]$Step) {
    if ($LASTEXITCODE -ne 0) {throw "$Step failed ($LASTEXITCODE)"}
}
function Get-CheckedArchive([string]$Url,[string]$File,[string]$Hash) {
    if (!(Test-Path -LiteralPath $File)) {
        if ($Offline) { throw "Missing $File for offline build." }
        Invoke-WebRequest -Uri $Url -OutFile $File
    }
    if ((Get-FileHash -LiteralPath $File).Hash -ne $Hash) {throw "Invalid checksum for $File"}
}
$version = & ./packaging/Test-Version.ps1
$out = "artifacts/$version/Windows-App-Manager"
New-Item -ItemType Directory -Path .tools,native,$out -Force | Out-Null
function Install-WinGetRuntime {
    Get-CheckedArchive 'https://api.nuget.org/v3-flatcontainer/microsoft.windowspackagemanager.inproccom/1.30.320/microsoft.windowspackagemanager.inproccom.1.30.320.nupkg' '.tools/winget.zip' '684C01087800AD9F92720853A51497AC933EEB91E1643CF4562B0759D70224BE'
    $archive = [IO.Compression.ZipFile]::OpenRead((Resolve-Path '.tools/winget.zip').Path)
    try {
        $base='runtimes/win-x64/native/'
        foreach ($file in 'Microsoft.Management.Deployment.InProc.dll','WindowsPackageManager.dll','Microsoft.Management.Deployment.winmd','NOTICE.txt') {
            $entry = if ($file -eq 'NOTICE.txt') { $file } else { $base+$file }
            $dest = Join-Path (Resolve-Path native) ($file.Replace('.InProc.dll','.dll'))
            [IO.Compression.ZipFileExtensions]::ExtractToFile($archive.GetEntry($entry),$dest,$true)
        }
    } finally { $archive.Dispose() }
}
Install-WinGetRuntime
if ($Offline) { $env:CARGO_NET_OFFLINE = 'true' }
if (!$Offline -or !(Test-Path 'node_modules/.bin/tsc.cmd')) {
    $flags = @('--no-audit','--no-fund')
    if ($Offline) { $flags+='--offline' }
    npm.cmd ci @flags
    Assert-Step 'Install frontend dependencies'
}
npm.cmd run build
Assert-Step 'Frontend build'
npm.cmd test
Assert-Step 'UI tests'
cargo test --workspace --release --locked
Assert-Step 'Rust tests'
cargo build --workspace --release --locked
Assert-Step 'Rust build'

$targetRoot = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
foreach ($file in 'app-manager-rust.exe','app-manager-checker.exe','Microsoft.Management.Deployment.dll','WindowsPackageManager.dll') {
    Copy-Item -LiteralPath "$targetRoot/release/$file" -Destination $out
}
Copy-Item -LiteralPath native/NOTICE.txt -Destination "$out/WinGet-NOTICE.txt"
Copy-Item -LiteralPath LICENSE -Destination "$out/LICENSE.txt"
Copy-Item -LiteralPath packaging/QuickStart.txt -Destination "$out/QuickStart.txt"
node packaging/Write-Notices.mjs "$out/ThirdPartyNotices.txt"
Assert-Step 'License collection'
$expected = @('app-manager-rust.exe','app-manager-checker.exe','Microsoft.Management.Deployment.dll',
    'WindowsPackageManager.dll','WinGet-NOTICE.txt','LICENSE.txt','QuickStart.txt','ThirdPartyNotices.txt')
if (Compare-Object $expected (Get-ChildItem -LiteralPath $out -Force).Name) {
    throw "Unexpected file in $out. Use a clean staging folder."
}
$portable = 'artifacts/Windows-App-Manager-Portable-x64.zip'
Compress-Archive -LiteralPath $out -DestinationPath $portable -Force
$archive = [IO.Compression.ZipFile]::OpenRead((Resolve-Path $portable).Path)
try {
    foreach ($file in $expected) {
        $stream = $archive.GetEntry("Windows-App-Manager/$file").Open()
        try { $hash = (Get-FileHash -InputStream $stream).Hash } finally { $stream.Dispose() }
        if ($hash -ne (Get-FileHash -LiteralPath "$out/$file").Hash) { throw "ZIP verification failed for $file" }
    }
} finally { $archive.Dispose() }
$assets = @($portable)
if (!$SkipInstaller) {
    $compiler = '.tools/inno/tools/ISCC.exe'
    if (!(Test-Path $compiler)) {
        Get-CheckedArchive 'https://api.nuget.org/v3-flatcontainer/tools.innosetup/6.7.3/tools.innosetup.6.7.3.nupkg' '.tools/inno.zip' 'F780898E402FF80612CC8D9FCB8C6E02932BD1CB4C900FFDAA31F9341CFB49F4'
        Expand-Archive -LiteralPath .tools/inno.zip -DestinationPath .tools/inno -Force
    }
    if ((Get-AuthenticodeSignature -LiteralPath $compiler).Status -ne 'Valid') { throw 'Invalid installer compiler signature.' }
    & $compiler /Q "/DReleaseVersion=$version" packaging/AppManagerRust.iss
    Assert-Step 'Installer build'
    $assets += 'artifacts/Windows-App-Manager-Setup-x64.exe'
}
$sums = foreach ($asset in $assets) {
    $item = Get-Item -LiteralPath $asset
    if ($item.Length -eq 0) { throw "Empty release asset $asset" }
    "$((Get-FileHash -LiteralPath $asset -Algorithm SHA256).Hash.ToLowerInvariant())  $($item.Name)"
}
Set-Content -LiteralPath artifacts/SHA256SUMS.txt -Encoding ascii -Value $sums
Get-Content -LiteralPath artifacts/SHA256SUMS.txt
