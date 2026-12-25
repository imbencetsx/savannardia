$ErrorActionPreference = 'Stop'
$out = (New-Item -ItemType Directory dist/screenshots -Force).FullName
$app = 'D:\app'
Start-Process (Get-ChildItem dist/savannardia-windows-x64.exe).FullName -Wait -ArgumentList "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /DIR=`"$app`""
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -Namespace Win -Name Keys -MemberDefinition @'
[DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
[DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
[DllImport("user32.dll")] public static extern IntPtr GetWindow(IntPtr window, uint what);
[DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr window, System.Text.StringBuilder name, int most);
[DllImport("user32.dll")] public static extern uint MapVirtualKeyW(uint key, uint how);
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
[DllImport("user32.dll")] public static extern void mouse_event(uint flags, int dx, int dy, uint data, UIntPtr extra);
'@
function Keys([int[]]$keys) {
    foreach ($key in $keys) { [Win.Keys]::keybd_event($key, [Win.Keys]::MapVirtualKeyW($key, 0), 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 40 }
    [array]::Reverse($keys)
    foreach ($key in $keys) { [Win.Keys]::keybd_event($key, [Win.Keys]::MapVirtualKeyW($key, 0), 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 40 }
}
function Click($x, $y) { [Win.Keys]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 100; [Win.Keys]::mouse_event(2,0,0,0,[UIntPtr]::Zero); [Win.Keys]::mouse_event(4,0,0,0,[UIntPtr]::Zero); Start-Sleep 1 }
function Shot($name) { $s = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $p = New-Object System.Drawing.Bitmap $s.Width, $s.Height; [System.Drawing.Graphics]::FromImage($p).CopyFromScreen($s.Location, [System.Drawing.Point]::Empty, $s.Size); $p.Save("$out/$name.png") }
function Name($h) { $b = New-Object System.Text.StringBuilder 100; [Win.Keys]::GetClassName($h, $b, 100) | Out-Null; "$b" }
function Front { $f = [Win.Keys]::GetForegroundWindow(); $o = [Win.Keys]::GetWindow($f, 4); "front=$(Name $f) owner=$(Name $o)" }
$npm = 'D:\work\appdata\npm'
New-Item -ItemType Directory "$npm/node_modules/fake" -Force | Out-Null
"@ECHO off`r`n`"node`"  `"%dp0%\node_modules\fake\cli.js`" %*`r`n" | Set-Content "$npm/claude.cmd" -NoNewline
'const s = require("node:child_process").spawn("cmd.exe", ["/d", "/q"], { stdio: "inherit" }); s.on("exit", () => process.exit(0));' | Set-Content "$npm/node_modules/fake/cli.js"
$me = [System.Security.Principal.WindowsIdentity]::GetCurrent().User.Value
function Try-It($name, $url, [scriptblock]$before, [int[]]$keys = @(0x11, 0x5B, 0x54)) {
    $data = "D:\work\$name"
    New-Item -ItemType Directory $data -Force | Out-Null
    icacls $data /inheritance:r /grant:r "*${me}:(OI)(CI)F" '*S-1-5-18:(OI)(CI)F' '*S-1-5-32-544:(OI)(CI)F' | Out-Null
    '{"version":1,"startedAt":1,"completedAt":1}' | Set-Content "$data/onboarding.json" -NoNewline
    '{"sharing":false,"installId":null,"decidedAt":1,"askDoneAt":1}' | Set-Content "$data/telemetry.json" -NoNewline
    '{"version":2,"profiles":{"default":{"id":"default","name":"Demo","color":"#2F8F6B","icon":null,"createdAt":1}},"profileOrder":["default"],"windows":[{"id":"w1","profileId":"default","incognito":false,"sidebarOpen":true,"frame":[0,0,1000,700],"createdAt":1,"tabIds":[],"activeTabIds":{}}],"windowOrder":["w1"],"focusedWindowId":"w1","tabs":[],"groups":[],"splits":[],"closedTabs":[],"closedWindows":[],"closedGroups":[],"cleanedTabs":[],"settings":{"defaultProfileId":"default","onboardingCompleted":true,"warnBeforeQuitting":false,"appearance":"light"}}' | Set-Content "$data/session.json" -NoNewline
    '{"terminal":true,"terminalAgents":{"default":["claude"]}}' | Set-Content "$data/savannah.json" -NoNewline
    $env:ARDIA_DATA_DIR = $data; $env:APPDATA = 'D:\work\appdata'; $env:RUST_LOG = 'info'
    $p = Start-Process "$app/Ardia.exe" -PassThru -RedirectStandardError "$out/$name.err" -RedirectStandardOutput "$out/$name.out"
    foreach ($i in 1..60) { $p.Refresh(); if ($p.MainWindowHandle -ne 0) { break }; Start-Sleep 1 }
    Start-Sleep 7
    [Win.Keys]::SetForegroundWindow($p.MainWindowHandle) | Out-Null
    if ($url) { Keys 0x11, 0x54; Start-Sleep 1; foreach ($k in 0x45,0x58,0x41,0x4D,0x50,0x4C,0x45,0xBE,0x43,0x4F,0x4D,0x0D) { Keys $k }; Start-Sleep 5 }
    & $before
    Start-Sleep 1
    $f = Front
    Keys $keys
    $found = $false
    Start-Sleep 1; Shot "$name-1"
    foreach ($i in 1..12) { if (Get-Process terminal -ErrorAction SilentlyContinue) { $found = $true; break }; Start-Sleep 1 }
    Shot $name
    Write-Host "ok    $name terminal=$found $f"
    $p.Kill(); Get-Process Ardia, terminal -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2
}
(New-Object -ComObject Shell.Application).MinimizeAll()
Write-Host "ok    program there: $(Test-Path $app/Resources/Savannah/terminal/terminal.exe) os: $([Environment]::OSVersion.Version)"
$source = @'
using System; using System.Windows.Forms; using System.Collections.Generic;
public class Heard : Form {
  public static List<string> Keys_ = new List<string>();
  protected override void WndProc(ref Message m) { if (m.Msg == 0x100 || m.Msg == 0x104) Keys_.Add(((int)m.WParam).ToString("X2")); base.WndProc(ref m); }
}
'@
Add-Type -TypeDefinition $source -ReferencedAssemblies System.Windows.Forms, System.Windows.Forms.Primitives, System.ComponentModel.Primitives, System.Collections, System.Runtime
$form = New-Object Heard; $form.TopMost = $true; $form.Show(); $form.Activate(); [Win.Keys]::SetForegroundWindow($form.Handle) | Out-Null
function Pump($ms) { $t = (Get-Date).AddMilliseconds($ms); while ((Get-Date) -lt $t) { [System.Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 5 } }
Pump 1000; Click ($form.Left + 60) ($form.Top + 100); Pump 300
foreach ($combo in @(@('A', 0x11, 0x5B, 0x41), @('J', 0x11, 0x5B, 0x4A), @('K', 0x11, 0x5B, 0x4B), @('E', 0x11, 0x5B, 0x45), @('G', 0x11, 0x5B, 0x47), @('I', 0x11, 0x5B, 0x49), @('H', 0x11, 0x5B, 0x48), @('P', 0x11, 0x5B, 0x50), @('R', 0x11, 0x5B, 0x52), @('U', 0x11, 0x5B, 0x55), @('W', 0x11, 0x5B, 0x57), @('X', 0x11, 0x5B, 0x58), @('Y', 0x11, 0x5B, 0x59), @('Z', 0x11, 0x5B, 0x5A), @('B', 0x11, 0x5B, 0x42), @('T', 0x11, 0x5B, 0x54), @('ctrl-shift-9', 0x11, 0x10, 0x39), @('ctrl-shift-y', 0x11, 0x10, 0x59))) {
  [Win.Keys]::SetForegroundWindow($form.Handle) | Out-Null; Click ($form.Left + 60) ($form.Top + 100); Pump 200; [Heard]::Keys_.Clear(); $down = $combo[1..9] | Where-Object { $_ }
  foreach ($k in $down) { $e = if ($k -eq 0x5B) { 1 } else { 0 }; [Win.Keys]::keybd_event($k, [Win.Keys]::MapVirtualKeyW($k, 0), $e, [UIntPtr]::Zero); Pump 60 }
  foreach ($k in $down[($down.Count-1)..0]) { $e = if ($k -eq 0x5B) { 3 } else { 2 }; [Win.Keys]::keybd_event($k, [Win.Keys]::MapVirtualKeyW($k, 0), $e, [UIntPtr]::Zero); Pump 60 }
  Pump 200
  Write-Host "ok    $($combo[0]) heard: $([Heard]::Keys_ -join ' ')"
}
$form.Close()
Get-ChildItem $out/*.err, $out/*.out | ForEach-Object { Write-Host "      $($_.Name): $((Select-String -Path $_ -Pattern 'savannah|hook|error' | Select-Object -First 6 | ForEach-Object Line) -join ' | ')" }
