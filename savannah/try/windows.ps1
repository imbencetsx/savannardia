# On the GitHub machine: its desktop on 127.0.0.1:5900 with the tested package installed and open.
$ErrorActionPreference = 'Stop'
$work = $env:TRY_WORK
function Get-Pinned($url, $file, $hash) {
    Invoke-WebRequest $url -OutFile "$work/$file"
    if ((Get-FileHash "$work/$file" -Algorithm SHA256).Hash -ne $hash) { throw "$file isn't the pinned one" }
}
Get-Pinned 'https://github.com/cloudflare/cloudflared/releases/download/2026.12.2/cloudflared-windows-amd64.exe' cloudflared.exe '6957105acaf646bd45a85f651057bde93738a7124dc41d6324f8abfe530a7264'
Get-Pinned 'https://www.tightvnc.com/download/2.8.85/tightvnc-2.8.85-gpl-setup-64bit.msi' vnc.msi 'd8fbed7b27ebab86df6f780f6e86f723668f3715cee521ccaa4568812aef5f3e'
$msi = Start-Process msiexec -Wait -PassThru -ArgumentList '/i', "`"$(Resolve-Path "$work/vnc.msi")`"", '/quiet', '/norestart', 'ADDLOCAL=Server', 'SERVER_REGISTER_AS_SERVICE=0', 'SERVER_ADD_FIREWALL_EXCEPTION=0'
if ($msi.ExitCode) { throw "The screen server didn't install: $($msi.ExitCode)" }
# No password: only this machine can reach it, and serve.mjs asks for the token.
$settings = 'HKCU:\Software\TightVNC\Server'
New-Item $settings -Force | Out-Null
foreach ($entry in @{ LoopbackOnly = 1; AllowLoopback = 1; UseVncAuthentication = 0; AcceptHttpConnections = 0; RemoveWallpaper = 0; RfbPort = 5900 }.GetEnumerator()) {
    Set-ItemProperty $settings $entry.Key $entry.Value -Type DWord
}
try { Set-DisplayResolution -Width 1920 -Height 1080 -Force } catch { Write-Host "The screen stays at its own size: $_" }

# Without a graphics card Windows 11 leaves out round corners and blur, so this machine wouldn't look like a PC.
New-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\Dwm' ForceEffectMode -Value 2 -PropertyType DWord -Force | Out-Null
New-ItemProperty 'HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Themes\Personalize' EnableTransparency -Value 1 -PropertyType DWord -Force | Out-Null
Get-Process dwm | Stop-Process -Force
Start-Sleep 3

$setup = Start-Process "$work/package/savannardia-windows-x64.exe" -Wait -PassThru -ArgumentList '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART'
if ($setup.ExitCode) { throw "Install failed: $($setup.ExitCode)" }
$data = New-Item -ItemType Directory "$env:LOCALAPPDATA/savannardia" -Force
'{"version":1,"startedAt":1,"completedAt":1}' | Set-Content "$data/onboarding.json" -NoNewline
'{"sharing":false,"installId":null,"decidedAt":1,"askDoneAt":1}' | Set-Content "$data/telemetry.json" -NoNewline

Start-Process "$env:ProgramFiles/TightVNC/tvnserver.exe" -ArgumentList '-run'
(New-Object -ComObject Shell.Application).MinimizeAll()
Start-Process "$env:APPDATA/Microsoft/Windows/Start Menu/Programs/Savannardia.lnk"
$app = "$env:LOCALAPPDATA\Programs\Savannardia\Ardia.exe"
foreach ($i in 1..60) {
    Start-Sleep 1
    $shown = Get-Process Ardia -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $app -and $_.MainWindowHandle -ne 0 }
    $screen = Get-NetTCPConnection -LocalPort 5900 -State Listen -ErrorAction SilentlyContinue
    if ($shown -and $screen) { Write-Host 'savannardia is open'; exit 0 }
}
throw "No window after a minute (app: $([bool]$shown), screen: $([bool]$screen))"
