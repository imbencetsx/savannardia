# Run from the checkout after ./savannah.sh tree in a fresh Windows CI job.
$ErrorActionPreference = 'Stop'
$root = (Get-Location).Path
$out = "$root/dist"
$work = Join-Path $env:RUNNER_TEMP 'savannah'
$stage = "$work/app"
New-Item -ItemType Directory -Path $work, $out -Force | Out-Null
Set-Location build/tree
# Git for Windows checks out our source link as a text file.
if ((Get-Item savannah).LinkType) { throw 'Use core.symlinks=false for the CI checkout' }
if ((Get-Content savannah -Raw) -ne '../../savannah') { throw 'Unexpected source link' }
Remove-Item -LiteralPath savannah
Copy-Item "$root/savannah" savannah -Recurse
$release = Get-Content version.env -Raw | ConvertFrom-StringData
$env:ARDIA_RELEASE_VERSION = $release.ARDIA_VERSION
$env:CARGO_INCREMENTAL = '0'
cargo build --locked --release -p ardia-app-host --target x86_64-pc-windows-msvc
if ($LASTEXITCODE) { throw 'Windows host build failed' }
& ./scripts/windows/fetch-engine.ps1 -Cpu x64 -Out "$work/engine"
& ./scripts/windows/update-verify.ps1 -Cpu x64 -Out "$work/verify"
& ./scripts/windows/assemble-gpui.ps1 -Engine "$work/engine" -AppDll target/x86_64-pc-windows-msvc/release/ardia_app_host.dll `
  -UboDir "$env:RUNNER_TEMP/gpui-ubo/ubo/ext" -UpdateVerify "$work/verify/ardia-update-verify.exe" `
  -Out $stage -Shippable -Version $release.ARDIA_VERSION -Build $release.ARDIA_BUILD
pwsh -NoProfile -File scripts/windows/dependency-check.ps1 -App $stage
if ($LASTEXITCODE) { throw 'Missing runtime dependencies' }
# Stock Ardia's feed must never replace the fork.
Remove-Item "$stage/ardia-update-verify.exe", "$stage/windows-update.pem"
rustc -O --edition=2024 --target x86_64-pc-windows-msvc "$root/savannah/windows/launch.rs" -o "$stage/Savannardia.exe"
if ($LASTEXITCODE) { throw 'Windows launcher compilation failed' }
$plugin = "$stage/Resources/Savannah/plugin"
New-Item -ItemType Directory -Path "$stage/Resources/Savannah" -Force | Out-Null
Copy-Item savannah/plugin/savannah $plugin -Recurse
# The workflow built and tested it before this.
Copy-Item "$root/build/windows-terminal" "$stage/Resources/Savannah/terminal" -Recurse
$env:GITHUB_SHA | Set-Content "$plugin/.savannah-build" -Encoding ascii
Copy-Item LICENSE, LICENSE.Apache-2.0, NOTICE -Destination $stage
. ./scripts/windows/inno-compiler.ps1
$iscc = Find-InnoCompiler (Get-InnoCandidates $work) { param($exe) Test-InnoCompiler $exe $work }
if (!$iscc) {
    # Use the same portable installer and digest as Ardia's Windows packaging job.
    $package = "$work/innosetup.exe"
    Invoke-WebRequest 'https://github.com/jrsoftware/issrc/releases/download/is-6_7_4/innosetup-6.7.4.exe' -OutFile $package
    if ((Get-FileHash $package -Algorithm SHA256).Hash -ne 'a549929319f9120716677c685535ca4671e4b937b5fdc87e2585f32d8eb30e8c') {
        throw 'Inno Setup 6.7.4 digest mismatch'
    }
    $run = Start-Process $package -Wait -PassThru -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/CURRENTUSER', '/NOICONS', '/PORTABLE=1', "/DIR=`"$work/inno`""
    if ($run.ExitCode) { throw 'Inno Setup unavailable' }
    $iscc = "$work/inno/ISCC.exe"
}
& $iscc /Qp "/O$out" "/DStage=$stage" "/DVersion=$($release.ARDIA_VERSION)" "$root/savannah/release/setup.iss"
if ($LASTEXITCODE) { throw 'Installer compilation failed' }
$installed = "$work/installed"
$setup = Start-Process "$out/savannardia-windows-x64.exe" -Wait -PassThru -ArgumentList "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /DIR=`"$installed`""
if ($setup.ExitCode) { throw "Install failed: $($setup.ExitCode)" }
if (Test-Path "$installed/ardia-update-verify.exe") { throw 'Unexpected stock updater' }
foreach ($part in 'terminal.exe', 'blind.md', 'fonts/OFL.txt', 'licences/ghostty-LICENSE') {
    if (!(Test-Path "$installed/Resources/Savannah/terminal/$part")) { throw "The terminal has no $part" }
}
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

$launchPsi = New-Object System.Diagnostics.ProcessStartInfo
$launchPsi.FileName = "$installed/Savannardia.exe"
$launchPsi.UseShellExecute = $false
$launchPsi.EnvironmentVariables.Remove('ARDIA_DATA_DIR') | Out-Null
$launchPsi.EnvironmentVariables['LOCALAPPDATA'] = $fakeLocal
$launchPsi.EnvironmentVariables['ARDIA_BACKGROUND'] = '1'
$launched = [System.Diagnostics.Process]::Start($launchPsi)
$forkProfile = Join-Path $fakeLocal 'savannardia'
$deadline = (Get-Date).AddSeconds(60)
while ((Get-Date) -lt $deadline) {
    if ((Test-Path "$forkProfile/Chromium") -and (Test-Path "$forkProfile/PluginsV3/grants.json")) { break }
    Start-Sleep -Milliseconds 500
}
if (!(Test-Path "$forkProfile/Chromium")) { throw 'Windows shortcut launch did not open savannardia/Chromium' }
if (!(Test-Path "$forkProfile/PluginsV3/grants.json")) { throw 'Windows shortcut launch did not start Savannah plugin' }
$forkGrants = Get-Content "$forkProfile/PluginsV3/grants.json" -Raw | ConvertFrom-Json
if (!$forkGrants.plugins.savannah.enabled) { throw 'Savannah plugin did not start on shortcut launch' }
Get-Process -Name Ardia -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq (Join-Path $installed 'Ardia.exe') } | Stop-Process -Force
Start-Sleep -Seconds 2

& "$root/savannah/release/windows-terminal.ps1" -Installed $installed -Data $smokeData -Work "$work/terminal"

$uninstall = Start-Process "$installed/Uninstall/unins000.exe" -Wait -PassThru -ArgumentList '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART'
if ($uninstall.ExitCode -or (Test-Path "$installed/Ardia.exe")) { throw 'Windows uninstall failed' }
