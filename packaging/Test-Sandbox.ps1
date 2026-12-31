# Execute only in a disposable Windows Sandbox beside Windows-App-Manager-Setup-x64.exe.
$ErrorActionPreference='Stop'
if ($env:USERNAME -ne 'WDAGUtilityAccount') {throw 'This test requires a fresh Windows Sandbox.'}
$setup = Join-Path $PSScriptRoot 'Windows-App-Manager-Setup-x64.exe'
$install = Join-Path $env:LOCALAPPDATA 'Programs\AppManagerRust'
$data = Join-Path $env:LOCALAPPDATA 'AppManagerRust\Data'
$sid = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$task = "AppManagerRust-Daily-$sid"
if ((Test-Path $install) -or (Test-Path $data) -or (Get-ScheduledTask -TaskName $task -ErrorAction SilentlyContinue)) {throw 'Start with a clean sandbox.'}
function Invoke-SmokeProcess([string]$Executable,[string[]]$Arguments) {
    $process = Start-Process -FilePath $Executable -ArgumentList $Arguments -WindowStyle Hidden -PassThru
    if (!$process.WaitForExit(330000)) {throw "Timeout for $Executable"}
    if ($process.ExitCode -ne 0) {throw "Exit $($process.ExitCode) for $Executable"}
}
function Assert-Checker {
    $jobs = @(Get-ScheduledTask -TaskName $task)
    if ($jobs.Count -ne 1 -or $jobs[0].Actions[0].Execute -ne (Join-Path $install 'app-manager-checker.exe')) {throw 'Incorrect task target.'}
}
$options=@('/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/TASKS=daily')
Invoke-SmokeProcess $setup $options
Assert-Checker
$probe = Join-Path $env:TEMP 'RustSandbox'
Invoke-SmokeProcess (Join-Path $install 'app-manager-checker.exe') @('--diagnostics',('"' + $probe + '"'))
Get-Content (Join-Path $probe 'sources.txt')
Invoke-SmokeProcess (Join-Path $install 'app-manager-rust.exe') @('--smoke',('"' + $probe + '"'))
if (@(Get-Content (Join-Path $probe 'views.txt')).Count -lt 8) {throw 'Desktop did not render eight views.'}
New-Item -ItemType Directory -Path $data -Force | Out-Null
$keep=Join-Path $data 'preserve.txt'
Set-Content -LiteralPath $keep -Value 'Preserve'
Invoke-SmokeProcess $setup $options
Assert-Checker
Invoke-SmokeProcess (Join-Path $install 'unins000.exe') @('/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART')
Start-Sleep -Seconds 5
if (Get-ScheduledTask -TaskName $task -ErrorAction SilentlyContinue) {throw 'Task remained after uninstall.'}
if ((Test-Path (Join-Path $install 'app-manager-rust.exe')) -or (Test-Path (Join-Path $install 'app-manager-checker.exe'))) {throw 'Program files remained.'}
if ((Get-Content -LiteralPath $keep) -ne 'Preserve') {throw 'App data was removed.'}
Write-Output 'PASS: Rust setup, daily task, checker, desktop, repeat setup, removal and data retention.'
