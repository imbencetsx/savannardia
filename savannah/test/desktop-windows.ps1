# On a Windows test machine that is thrown away afterwards: installs SETUP where it goes by itself, drives the
# browser in a visible window (desktop.mjs), then upgrades it while it is open and takes it out.
#   ./savannah/test/desktop-windows.ps1 SETUP OUT [-Part window|upgrade]   one of the two halves, for a machine each
param([Parameter(Mandatory)][string]$Setup, [Parameter(Mandatory)][string]$Out, [ValidateSet('all', 'window', 'upgrade')][string]$Part = 'all')
$ErrorActionPreference = 'Stop'
$Setup = (Resolve-Path $Setup).Path
$Out = (New-Item -ItemType Directory $Out -Force).FullName
$app = "$env:LOCALAPPDATA\Programs\Savannardia"
$classes = 'HKCU:\Software\Classes'
$clients = 'HKCU:\Software\Clients\StartMenuInternet'
$login = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$script:failed = $false
$script:setups = 0
function Note($line) { Write-Host $line; Add-Content "$Out/installer.txt" $line }
function Is($what, [scriptblock]$holds) {
    try { $said = & $holds } catch { $said = $null; $what += ": $_" }
    if ($said) { Note "ok    $what" } else { Note "FAIL  $what"; $script:failed = $true }
}
function Default($key) { (Get-Item -LiteralPath $key).GetValue('') }
function Run-Setup($program) {
    $log = "$Out\setup-$((++$script:setups)).log"
    $run = Start-Process $program -Wait -PassThru -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=`"$log`""
    if ($run.ExitCode) { Get-Content $log -Tail 12 | ForEach-Object { Write-Host "      $_" } }
    $run.ExitCode
}
function Ours { Get-Process Ardia -ErrorAction SilentlyContinue | Where-Object Path -eq "$app\Ardia.exe" }
function Entry { Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*' | Where-Object DisplayName -eq 'Savannardia' }

# What a stock Ardia registers, which ours must leave as it is.
New-Item "$classes\ArdiaHTM\shell\open\command" -Force | Set-Item -Value '"C:\stock\Ardia.exe" --single-argument %1'
New-Item "$clients\Ardia\shell\open\command" -Force | Set-Item -Value '"C:\stock\Ardia.exe"'
New-Item 'HKCU:\Software\RegisteredApplications' -Force -ErrorAction SilentlyContinue | Out-Null
Set-ItemProperty 'HKCU:\Software\RegisteredApplications' Ardia 'Software\Clients\StartMenuInternet\Ardia\Capabilities'
if (!(Test-Path $login)) { New-Item $login -Force | Out-Null }
Set-ItemProperty $login Ardia '"C:\stock\Ardia.exe"'
function Stock {
    (Default "$classes\ArdiaHTM\shell\open\command") -like '"C:\stock*' -and (Default "$clients\Ardia\shell\open\command") -like '"C:\stock*' -and
        (Get-ItemProperty $login).Ardia -like '"C:\stock*' -and (Get-ItemProperty 'HKCU:\Software\RegisteredApplications').Ardia -like '*\Ardia\Capabilities'
}

Is 'it installs' { (Run-Setup $Setup) -eq 0 -and (Test-Path "$app\Savannardia.exe") }
Is 'Installed apps has its name, publisher and version' {
    $version = (Get-Content version.env -Raw | ConvertFrom-StringData).ARDIA_VERSION
    $entry = Entry
    Note "      $($entry.DisplayName) $($entry.DisplayVersion), $($entry.Publisher)"
    $entry.Publisher -eq 'imbencetsx' -and $entry.DisplayVersion -eq $version -and (Test-Path ($entry.DisplayIcon -split ',')[0])
}
Is 'Windows can offer it as the default browser, by its own name' {
    $capabilities = (Get-ItemProperty 'HKCU:\Software\RegisteredApplications').Savannardia
    (Get-ItemProperty "HKCU:\$capabilities").ApplicationName -eq 'Savannardia' -and
        (Get-ItemProperty "HKCU:\$capabilities\URLAssociations").https -eq 'SavannardiaHTM' -and
        (Get-ItemProperty "HKCU:\$capabilities\FileAssociations").'.html' -eq 'SavannardiaHTM' -and
        (Default "$classes\SavannardiaHTM\shell\open\command") -eq "`"$app\Savannardia.exe`" --single-argument %1"
}
Is 'its shortcut has our identity' {
    $link = (New-Object -ComObject Shell.Application).NameSpace("$env:APPDATA\Microsoft\Windows\Start Menu\Programs").ParseName('Savannardia.lnk')
    $link.ExtendedProperty('System.AppUserModel.ID') -eq 'imbencetsx.Savannardia'
}
Is 'there is no command that leads nowhere' { !(Test-Path "$app\savannardia.cmd") -and [Environment]::GetEnvironmentVariable('Path', 'User') -notlike '*Savannardia*' }
Is 'a stock Ardia is as it was' { Stock }

try { Set-DisplayResolution -Width 1440 -Height 900 -Force } catch { Write-Host "The screen stays at its own size: $_" }
(New-Object -ComObject Shell.Application).MinimizeAll()
$work = Join-Path $env:RUNNER_TEMP 'savannah-desktop'
New-Item -ItemType Directory $work -Force | Out-Null
# The browser refuses a profile folder others can write to.
$me = [System.Security.Principal.WindowsIdentity]::GetCurrent().User.Value
icacls $work /inheritance:r /grant:r "*${me}:(OI)(CI)F" '*S-1-5-18:(OI)(CI)F' '*S-1-5-32-544:(OI)(CI)F' | Out-Null
if ($Part -ne 'upgrade') {
    node savannah/test/desktop.mjs "$app\Savannardia.exe" "$work" "$Out"
    if ($LASTEXITCODE) { $script:failed = $true }
}
if ($Part -eq 'window') {
    if ($script:failed) { throw 'Some checks failed (above)' }
    exit
}

$env:LOCALAPPDATA, $local = $work, $env:LOCALAPPDATA
Start-Process "$app\Savannardia.exe"
$env:LOCALAPPDATA = $local
foreach ($i in 1..60) { if (Ours | Where-Object MainWindowHandle -ne 0) { break }; Start-Sleep 1 }
Is 'it is not taken out while it is open' { (Ours) -and (Run-Setup "$app\Uninstall\unins000.exe") -ne 0 -and (Test-Path "$app\chrome.dll") }
Set-Content "$app\Resources\Savannah\of-an-older-one" 'old'
Set-ItemProperty $login savannardia "`"$app\Savannardia.exe`""
Is 'an upgrade closes it and installs' { (Run-Setup $Setup) -eq 0 -and !(Ours) }
Is 'and leaves nothing old in our folder' { !(Test-Path "$app\Resources\Savannah\of-an-older-one") -and (Test-Path "$app\Resources\Savannah\plugin\plugin.json") }
Is 'and is there once' { @(Entry).Count -eq 1 }
Is 'it is taken out' { (Run-Setup "$app\Uninstall\unins000.exe") -eq 0 }
foreach ($i in 1..30) { if (!(Get-ChildItem $app -Recurse -Force -ErrorAction SilentlyContinue)) { break }; Start-Sleep 1 }
Is 'with all it put here' {
    # The folder itself may stay behind, empty.
    if ((Test-Path $app) -and !(Get-ChildItem $app -Recurse -Force)) { Remove-Item $app -Recurse }
    $left = @($app, "$classes\SavannardiaHTM", "$clients\Savannardia", "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Savannardia.lnk") | Where-Object { Test-Path $_ }
    foreach ($path in $left) { Note "      left: $path $(if ($path -eq $app) { (Get-ChildItem $app -Recurse -Force | Select-Object -Last 5).FullName })" }
    !$left -and !(Get-ItemProperty $login).savannardia -and !(Get-ItemProperty 'HKCU:\Software\RegisteredApplications').Savannardia -and !(Entry)
}
Is 'the profile stays' { Test-Path "$work\savannardia\savannah.json" }
Is 'a stock Ardia is still as it was' { Stock }
if ($script:failed) { throw 'Some checks failed (above)' }
