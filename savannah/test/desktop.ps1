# The screen, the clipboard and the keys for desktop.mjs: one order a line, its parts between tabs.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -Namespace Desktop -Name User -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
[DllImport("user32.dll")] public static extern void mouse_event(uint flags, int dx, int dy, uint data, System.UIntPtr extra);
[DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, System.UIntPtr extra);
[DllImport("user32.dll")] public static extern uint MapVirtualKey(uint key, uint kind);
'@
[Desktop.User]::SetProcessDPIAware() | Out-Null
function Press($key, $flags) {
    $code = [Convert]::ToByte($key, 16)
    [Desktop.User]::keybd_event($code, [byte][Desktop.User]::MapVirtualKey($code, 0), $flags, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 30
}
function Click($x, $y, $down, $up) {
    [Desktop.User]::SetCursorPos([int]$x, [int]$y) | Out-Null
    Start-Sleep -Milliseconds 100
    [Desktop.User]::mouse_event($down, 0, 0, 0, [UIntPtr]::Zero)
    [Desktop.User]::mouse_event($up, 0, 0, 0, [UIntPtr]::Zero)
}
while ($null -ne ($line = [Console]::In.ReadLine())) {
    $order, $rest = $line -split "`t"
    $rest = @($rest)
    try {
        switch ($order) {
            'shoot' {
                $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
                $bitmap = New-Object System.Drawing.Bitmap $bounds.Width, $bounds.Height
                $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
                $graphics.CopyFromScreen(0, 0, 0, 0, $bitmap.Size)
                $bitmap.Save($rest[0], [System.Drawing.Imaging.ImageFormat]::Png)
                $graphics.Dispose(); $bitmap.Dispose()
            }
            'copy' { Set-Clipboard -Value ([Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($rest[0]))) }
            'move' { [Desktop.User]::SetCursorPos([int]$rest[0], [int]$rest[1]) | Out-Null }
            'click' { Click $rest[0] $rest[1] 2 4 }
            'rightclick' { Click $rest[0] $rest[1] 8 16 }
            'keys' {
                foreach ($key in $rest) { Press $key 0 }
                [array]::Reverse($rest)
                foreach ($key in $rest) { Press $key 2 }
            }
        }
        [Console]::Out.WriteLine('done')
    } catch { [Console]::Out.WriteLine("$_" -replace '\s+', ' ') }
}
