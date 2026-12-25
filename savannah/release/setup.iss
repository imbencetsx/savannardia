[Setup]
AppId=imbencetsx.savannardia
AppName=Savannardia
AppVersion={#Version}
DefaultDirName={localappdata}\Programs\Savannardia
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
UninstallFilesDir={app}\Uninstall
UninstallDisplayIcon={app}\Ardia.exe
SetupIconFile={#Icon}
OutputBaseFilename=savannardia-windows-x64
Compression=lzma2/fast
SolidCompression=yes
DisableProgramGroupPage=yes
[Files]
Source: "{#Stage}\*"; DestDir: "{app}"; Flags: recursesubdirs ignoreversion
[Icons]
Name: "{userprograms}\Savannardia"; Filename: "{app}\Savannardia.exe"; IconFilename: "{app}\Ardia.exe"
