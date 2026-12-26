# Run from the checkout after ./savannah.sh tree in a fresh Windows CI job. Makes the installer; windows-check.ps1 tests it.
$ErrorActionPreference = 'Stop'
$root = (Get-Location).Path
$out = "$root/dist"
$work = Join-Path $env:RUNNER_TEMP 'savannah'
$stage = "$work/app"
New-Item -ItemType Directory -Path $work, $out -Force | Out-Null
# Signs only when WINDOWS_CERTIFICATE (a .pfx in base64) and its password are set. The build doesn't get to see them.
$certificate = $env:WINDOWS_CERTIFICATE
$password = $env:WINDOWS_CERTIFICATE_PASSWORD
$env:WINDOWS_CERTIFICATE = $env:WINDOWS_CERTIFICATE_PASSWORD = $null
function Add-Signature([string[]]$files) {
    if (!$certificate) { return }
    $signtool = Get-ChildItem "${env:ProgramFiles(x86)}/Windows Kits/10/bin/*/x64/signtool.exe" | Sort-Object FullName | Select-Object -Last 1
    $pfx = "$work/sign.pfx"
    [IO.File]::WriteAllBytes($pfx, [Convert]::FromBase64String($certificate))
    try {
        & $signtool.FullName sign /q /fd SHA256 /td SHA256 /tr http://timestamp.digicert.com /f $pfx /p $password $files
        if ($LASTEXITCODE) { throw 'Signing failed' }
        & $signtool.FullName verify /q /pa $files
        if ($LASTEXITCODE) { throw 'The signature does not hold' }
    } finally { Remove-Item $pfx }
}
Set-Location build/tree
# Git for Windows checks out our source link as a text file.
if ((Get-Item savannah).LinkType) { throw 'Use core.symlinks=false for the CI checkout' }
if ((Get-Content savannah -Raw) -ne '../../savannah') { throw 'Unexpected source link' }
Remove-Item -LiteralPath savannah
Copy-Item "$root/savannah" savannah -Recurse
$release = Get-Content version.env -Raw | ConvertFrom-StringData
$env:ARDIA_RELEASE_VERSION = $release.ARDIA_VERSION
if (!$env:CARGO_INCREMENTAL) { $env:CARGO_INCREMENTAL = '0' }
# Meanwhile, since most of it waits for the network.
$engine = Start-ThreadJob { & "$using:root/build/tree/scripts/windows/fetch-engine.ps1" -Cpu x64 -Out "$using:work/engine" }
# A push only checks the app, and compiles it in a fraction of the time. A release leaves this empty.
$cargoProfile = if ($env:SAVANNAH_PROFILE) { $env:SAVANNAH_PROFILE } else { 'release' }
$dll = "$root/build/kept/ardia_app_host.dll"
if (Test-Path $dll) { 'With the app an earlier run compiled from the same files' } else {
    cargo build --locked --profile $cargoProfile -p ardia-app-host --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE) { throw 'Windows host build failed' }
    $dll = "target/x86_64-pc-windows-msvc/$cargoProfile/ardia_app_host.dll"
    & "$env:ProgramFiles/Git/bin/bash.exe" ../../savannah/release/kept.sh keep "build/tree/$dll" "build/tree/$($dll -replace 'dll$', 'd')"
    if ($LASTEXITCODE) { throw 'Could not keep the app for the next run' }
}
Receive-Job $engine -Wait -AutoRemoveJob
rustc -O --edition=2024 --target x86_64-pc-windows-msvc "$root/savannah/windows/launch.rs" -o "$work/Savannardia.exe"
if ($LASTEXITCODE) { throw 'Windows launcher compilation failed' }
$lists = "$root/build/kept-blocker"
$ublock = "$env:RUNNER_TEMP/gpui-ubo/ubo/ext"
if (Test-Path $lists) { Copy-Item $lists "$ublock/ardia-seed" -Recurse }
# It wants Ardia's updater too, which is taken out again below: any program will do.
& ./scripts/windows/assemble-gpui.ps1 -Engine "$work/engine" -AppDll $dll `
  -UboDir $ublock -UpdateVerify "$work/Savannardia.exe" `
  -AppIcon "$root/savannah/icons/savannah.ico" -Out $stage -Shippable -Version $release.ARDIA_VERSION -Build $release.ARDIA_BUILD
if (!(Test-Path $lists)) { Copy-Item "$stage/Resources/Extensions/ublock/ardia-seed" $lists -Recurse }
pwsh -NoProfile -File scripts/windows/dependency-check.ps1 -App $stage
if ($LASTEXITCODE) { throw 'Missing runtime dependencies' }
# Stock Ardia's feed must never replace the fork.
Remove-Item "$stage/ardia-update-verify.exe", "$stage/windows-update.pem"
Copy-Item "$work/Savannardia.exe" $stage
# With the type that gave Ardia.exe its icon, which assemble-gpui.ps1 left loaded.
$frames = [ArdiaLauncherIdentity]::ReadIco("$root/savannah/icons/savannah.ico")
[ArdiaLauncherIdentity]::Write("$stage/Savannardia.exe", [ArdiaLauncherIdentity]::Read("$stage/Savannardia.exe"), $frames, $null)
$plugin = "$stage/Resources/Savannah/plugin"
New-Item -ItemType Directory -Path "$stage/Resources/Savannah" -Force | Out-Null
Copy-Item savannah/plugin/savannah $plugin -Recurse
# The workflow built and tested it before this.
Copy-Item "$root/build/windows-terminal" "$stage/Resources/Savannah/terminal" -Recurse
$env:GITHUB_SHA | Set-Content "$plugin/.savannah-build" -Encoding ascii
Copy-Item LICENSE, LICENSE.Apache-2.0, NOTICE -Destination $stage
& "$env:ProgramFiles/Git/bin/bash.exe" "$root/savannah/release/licences.sh" "$stage/Licenses"
if ($LASTEXITCODE) { throw 'Could not collect the licences' }
foreach ($name in 'Savannardia.exe', 'Ardia.exe') {
    if (![ArdiaLauncherIdentity]::SameImages([ArdiaLauncherIdentity]::Read("$stage/$name").First.Images, $frames)) { throw "$name has another icon" }
}
Add-Signature @("$stage/Ardia.exe", "$stage/Savannardia.exe")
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
# Only a release, or trying one, takes the time to make it small.
$small = @(if ($env:SIGN) { '/DSmall' })
& $iscc /Qp @small "/O$out" "/DStage=$stage" "/DVersion=$($release.ARDIA_VERSION)" "/DSetupIcon=$root/savannah/icons/savannah.ico" "$root/savannah/release/setup.iss"
if ($LASTEXITCODE) { throw 'Installer compilation failed' }
Add-Signature @("$out/savannardia-windows-x64.exe")
$(if ($certificate) { 'authenticode' } else { 'unsigned' }) | Set-Content "$out/savannardia-windows.signing" -Encoding ascii
