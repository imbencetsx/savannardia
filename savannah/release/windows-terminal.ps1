# Checks that the terminal is off at first, turns it on, opens it in the installed browser with its key,
# types in it, and ends the browser.
# The agent there only starts a shell, as npm's script for one would be installed.
param([string]$Installed, [string]$Data, [string]$Work)
$ErrorActionPreference = 'Stop'
$npm = "$Work/appdata/npm"
New-Item -ItemType Directory "$npm/node_modules/fake" -Force | Out-Null
"@ECHO off`r`n`"node`"  `"%dp0%\node_modules\fake\cli.js`" %*`r`n" | Set-Content "$npm/claude.cmd" -NoNewline
@'
const { spawn } = require("node:child_process");
const shell = spawn("cmd.exe", ["/d", "/q"], { stdio: "inherit" });
require("node:fs").writeFileSync(__dirname + "/pids", process.pid + " " + shell.pid);
shell.on("exit", () => process.exit(0));
'@ | Set-Content "$npm/node_modules/fake/cli.js"
'{"terminalAgents":{"default":["claude"]}}' | Set-Content "$Data/savannah.json" -NoNewline
Add-Type -Namespace Win -Name Keys -MemberDefinition @'
[DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
[DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
[DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
[DllImport("user32.dll")] public static extern uint MapVirtualKeyW(uint key, uint how);
'@
function Send-Keys([int[]]$keys) {
    foreach ($key in $keys) { [Win.Keys]::keybd_event($key, [Win.Keys]::MapVirtualKeyW($key, 0), 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 30 }
    [array]::Reverse($keys)
    foreach ($key in $keys) { [Win.Keys]::keybd_event($key, [Win.Keys]::MapVirtualKeyW($key, 0), 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 30 }
}
function Wait-For($what, $seconds, [scriptblock]$is) {
    $late = (Get-Date).AddSeconds($seconds)
    while ((Get-Date) -lt $late) {
        $found = & $is
        if ($found) { return $found }
        Start-Sleep -Milliseconds 300
    }
    throw "Never came: $what"
}
function Save-Picture($name) {
    Add-Type -AssemblyName System.Windows.Forms, System.Drawing
    $screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $picture = New-Object System.Drawing.Bitmap $screen.Width, $screen.Height
    [System.Drawing.Graphics]::FromImage($picture).CopyFromScreen($screen.Location, [System.Drawing.Point]::Empty, $screen.Size)
    $picture.Save("$Work/$name.png")
}
$start = New-Object System.Diagnostics.ProcessStartInfo "$Installed/Ardia.exe"
$start.UseShellExecute = $false
foreach ($name in 'ARDIA_BACKGROUND', 'ARDIA_TEST_INPUT') { $start.EnvironmentVariables.Remove($name) | Out-Null }
$start.EnvironmentVariables['ARDIA_DATA_DIR'] = $Data
$start.EnvironmentVariables['APPDATA'] = (Resolve-Path "$Work/appdata").Path
$browser = [System.Diagnostics.Process]::Start($start)
$program = (Resolve-Path "$Installed/Resources/Savannah/terminal/terminal.exe").Path
$running = { Get-Process terminal -ErrorAction SilentlyContinue | Where-Object Path -eq $program }
try {
    $window = Wait-For 'the window' 60 { $browser.Refresh(); if ($browser.MainWindowHandle -ne 0) { $browser.MainWindowHandle } }
    Start-Sleep 5
    Wait-For 'the window in front' 20 {
        # Windows lets a program put a window in front only after a key.
        Send-Keys 0x12
        [Win.Keys]::SetForegroundWindow($window) | Out-Null
        Start-Sleep -Milliseconds 300
        # The page has the keyboard in a window of its own.
        $process = [uint32]0
        [Win.Keys]::GetWindowThreadProcessId([Win.Keys]::GetForegroundWindow(), [ref]$process) | Out-Null
        $process -eq $browser.Id
    } | Out-Null
    # Ctrl+Win+A
    Send-Keys 0x11, 0x5B, 0x41
    Start-Sleep 4
    if (& $running) { throw 'The terminal opened without being turned on' }
    '{"terminal":true,"terminalAgents":{"default":["claude"]}}' | Set-Content "$Data/savannah.json" -NoNewline
    Start-Sleep 3
    Send-Keys 0x11, 0x5B, 0x41
    Wait-For 'the terminal after Ctrl+Win+A' 20 $running | Out-Null
    $ids = Wait-For 'the agent' 30 { Get-Content "$npm/node_modules/fake/pids" -ErrorAction SilentlyContinue }
    Start-Sleep 2
    # ver>p
    foreach ($key in 0x56, 0x45, 0x52) { Send-Keys $key }
    Send-Keys 0x10, 0xBE
    Send-Keys 0x50
    Send-Keys 0x0D
    Wait-For 'what was typed' 20 { (Get-Content "$Data/terminal/files/p" -ErrorAction SilentlyContinue) -match 'Windows' } | Out-Null
    Save-Picture 'terminal'
} catch {
    Save-Picture 'failed'
    throw
} finally {
    $browser.Kill()
}
$left = { !(& $running) -and !(Get-Process -Id ($ids -split ' ') -ErrorAction SilentlyContinue) }
Wait-For 'the end of all in the terminal' 15 $left | Out-Null
Get-Process Ardia -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq (Join-Path $Installed 'Ardia.exe') } | Stop-Process -Force
Start-Sleep 2
Write-Host 'Off until turned on, then Ctrl+Win+A opened the terminal, a shell in it took what was typed, and nothing stayed'
