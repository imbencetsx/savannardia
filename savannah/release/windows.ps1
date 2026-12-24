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
$plugin = "$stage/Resources/Savannah/plugin"
New-Item -ItemType Directory -Path "$stage/Resources/Savannah" -Force | Out-Null
Copy-Item savannah/plugin/savannah $plugin -Recurse
$manifest = Get-Content "$plugin/plugin.json" -Raw | ConvertFrom-Json
$manifest.contributes.slots = @($manifest.contributes.slots | Where-Object view -ne 'src/terminal.tsx')
$manifest | ConvertTo-Json -Depth 20 | Set-Content "$plugin/plugin.json" -Encoding utf8NoBOM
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
pwsh -NoProfile -File scripts/windows/smoke-gpui.ps1 -App $installed -Out "$work/smoke" -ExpectedVersion $release.ARDIA_VERSION -NoFeatures
if ($LASTEXITCODE) { throw 'Windows smoke test failed' }
$grants = Get-Content "$work/smoke/scratch-data/PluginsV3/grants.json" -Raw | ConvertFrom-Json
if (!$grants.plugins.savannah.enabled) { throw 'Savannah plugin did not start' }

$uninstall = Start-Process "$installed/Uninstall/unins000.exe" -Wait -PassThru -ArgumentList '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART'
if ($uninstall.ExitCode -or (Test-Path "$installed/Ardia.exe")) { throw 'Windows uninstall failed' }
