# Installs the finished installer on a fresh Windows machine, runs it as Ardia's own smoke test, by its shortcut and with
# the AI terminal, and removes it. It types with real keys, so it needs a machine with a desktop.
#   ./savannah/release/windows-check.ps1 SETUP
param([Parameter(Mandatory)][string]$Setup)
$ErrorActionPreference = 'Stop'
$Setup = (Resolve-Path $Setup).Path
$root = (Get-Location).Path
$work = Join-Path $env:RUNNER_TEMP 'savannah'
New-Item -ItemType Directory -Path $work -Force | Out-Null
$release = Get-Content version.env -Raw | ConvertFrom-StringData
$installed = "$work/installed"
$install = Start-Process $Setup -Wait -PassThru -ArgumentList "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /DIR=`"$installed`""
if ($install.ExitCode) { throw "Install failed: $($install.ExitCode)" }
if (Test-Path "$installed/ardia-update-verify.exe") { throw 'Unexpected stock updater' }
foreach ($part in 'terminal.exe', 'blind.md', 'fonts/OFL.txt', 'licences/ghostty-LICENSE') {
    if (!(Test-Path "$installed/Resources/Savannah/terminal/$part")) { throw "The terminal has no $part" }
}
foreach ($file in 'LICENSE', 'LICENSE.Apache-2.0', 'NOTICE', 'NOTICE.savannardia', 'SOURCE') {
    if (!(Test-Path "$installed/Licenses/$file")) { throw "The installed app lacks Licenses/$file" }
}
# The daily run builds a merge that has no name on GitHub.
$commit = if ($env:GITHUB_EVENT_NAME -eq 'schedule') { '' } else { $env:GITHUB_SHA }
if (!(Select-String -Quiet -SimpleMatch "/tree/$commit" "$installed/Licenses/SOURCE")) { throw 'SOURCE names another commit' }
$smokeData = Join-Path $work 'smoke/scratch-data'
$fakeLocal = Join-Path $work 'localappdata'
$me = [System.Security.Principal.WindowsIdentity]::GetCurrent().User.Value
foreach ($privateDir in @($smokeData, $fakeLocal)) {
    New-Item -ItemType Directory -Path $privateDir -Force | Out-Null
    & icacls $privateDir /inheritance:r /grant:r "*${me}:(OI)(CI)F" '*S-1-5-18:(OI)(CI)F' '*S-1-5-32-544:(OI)(CI)F' | Out-Null
    if ($LASTEXITCODE) { throw "Could not restrict access to $privateDir" }
}
pwsh -NoProfile -File scripts/windows/smoke-gpui.ps1 -App $installed -Out "$work/smoke" -ExpectedVersion $release.ARDIA_VERSION -NoFeatures
if ($LASTEXITCODE) { throw 'Windows smoke test failed' }
$grants = Get-Content "$smokeData/PluginsV3/grants.json" -Raw | ConvertFrom-Json
if (!$grants.plugins.savannah.enabled) { throw 'Savannah plugin did not start' }

# An icon picked before: the app must make the taskbar's file for it.
$forkProfile = Join-Path $fakeLocal 'savannardia'
New-Item -ItemType Directory -Path $forkProfile -Force | Out-Null
'{"icon":"plum"}' | Set-Content "$forkProfile/app-icon.json" -Encoding utf8NoBOM

$launchPsi = New-Object System.Diagnostics.ProcessStartInfo
$launchPsi.FileName = "$installed/Savannardia.exe"
$launchPsi.UseShellExecute = $false
$launchPsi.EnvironmentVariables.Remove('ARDIA_DATA_DIR') | Out-Null
$launchPsi.EnvironmentVariables['LOCALAPPDATA'] = $fakeLocal
$launchPsi.EnvironmentVariables['ARDIA_BACKGROUND'] = '1'
$launched = [System.Diagnostics.Process]::Start($launchPsi)
$deadline = (Get-Date).AddSeconds(60)
while ((Get-Date) -lt $deadline) {
    if ((Test-Path "$forkProfile/Chromium") -and (Test-Path "$forkProfile/PluginsV3/grants.json") -and (Test-Path "$forkProfile/app-icon-plum.ico")) { break }
    Start-Sleep -Milliseconds 500
}
if (!(Test-Path "$forkProfile/Chromium")) { throw 'Windows shortcut launch did not open savannardia/Chromium' }
if (!(Test-Path "$forkProfile/PluginsV3/grants.json")) { throw 'Windows shortcut launch did not start Savannah plugin' }
if (!(Test-Path "$forkProfile/app-icon-plum.ico")) { throw 'The picked icon did not reach the taskbar' }
$forkGrants = Get-Content "$forkProfile/PluginsV3/grants.json" -Raw | ConvertFrom-Json
if (!$forkGrants.plugins.savannah.enabled) { throw 'Savannah plugin did not start on shortcut launch' }
Get-Process -Name Ardia -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq (Join-Path $installed 'Ardia.exe') } | Stop-Process -Force
Start-Sleep -Seconds 2

& "$root/savannah/release/windows-terminal.ps1" -Installed $installed -Data $smokeData -Work "$work/terminal"

$uninstall = Start-Process "$installed/Uninstall/unins000.exe" -Wait -PassThru -ArgumentList '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART'
if ($uninstall.ExitCode -or (Test-Path "$installed/Ardia.exe")) { throw 'Windows uninstall failed' }
