; Per user, beside a stock Ardia: the names here are those of `windows` in savannah/src/app.rs.
#define Name "Savannardia"
#define Id "imbencetsx.Savannardia"
#define Html "SavannardiaHTM"
#define Client "Software\Clients\StartMenuInternet\Savannardia"
#define Run "Software\Microsoft\Windows\CurrentVersion"
#define Open "{app}\Savannardia.exe"
#define Icon "{app}\Ardia.exe"

[Setup]
AppId=imbencetsx.savannardia
AppName={#Name}
AppVersion={#Version}
AppVerName={#Name} {#Version}
AppPublisher=imbencetsx
AppPublisherURL=https://github.com/eefochu/savannardia
AppSupportURL=https://github.com/eefochu/savannardia
VersionInfoVersion={#Version}
DefaultDirName={localappdata}\Programs\Savannardia
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
UninstallFilesDir={app}\Uninstall
UninstallDisplayIcon={#Icon}
UninstallDisplayName={#Name}
SetupIconFile={#SetupIcon}
OutputBaseFilename=savannardia-windows-x64
#ifdef Small
Compression=lzma2/fast
LZMAUseSeparateProcess=yes
LZMANumBlockThreads=4
SolidCompression=yes
#else
; To check, it is packed once and unpacked three times on machines beside each other. Only a release has to be small.
Compression=none
SolidCompression=no
#endif
DisableProgramGroupPage=yes
DisableWelcomePage=no
; It is asked to quit first, which keeps its tabs. Its helpers have no window to be asked by, and are closed.
CloseApplications=force
RestartApplications=no
ChangesAssociations=yes

[Messages]
WelcomeLabel2=This installs [name/ver] on your computer.%n%nThis Windows version is experimental: usable, but not ready to be your everyday browser yet. It goes beside an installed Ardia and keeps its own data.
ReadyLabel1=This Windows version is experimental: usable, but not ready to be your everyday browser yet.

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked

[InstallDelete]
; The first thing after Windows has closed the browser.
Type: filesandordirs; Name: "{app}\Resources\Savannah"; BeforeInstall: WaitUntilGone

[Files]
Source: "{#Stage}\*"; DestDir: "{app}"; Flags: recursesubdirs ignoreversion

[Icons]
Name: "{userprograms}\{#Name}"; Filename: "{#Open}"; IconFilename: "{#Icon}"; AppUserModelID: "{#Id}"
Name: "{userdesktop}\{#Name}"; Filename: "{#Open}"; IconFilename: "{#Icon}"; AppUserModelID: "{#Id}"; Tasks: desktopicon

[Run]
Filename: "{#Open}"; Description: "Open {#Name}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: files; Name: "{app}\debug.log"
Type: dirifempty; Name: "{app}"

[Registry]
; A browser Windows can offer as the default one. Links open our launcher, never Ardia.exe by itself.
Root: HKCU; Subkey: "Software\Classes\{#Html}"; ValueType: string; ValueData: "{#Name} HTML Document"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\{#Html}"; ValueType: string; ValueName: "AppUserModelId"; ValueData: "{#Id}"
Root: HKCU; Subkey: "Software\Classes\{#Html}\Application"; ValueType: string; ValueName: "ApplicationName"; ValueData: "{#Name}"
Root: HKCU; Subkey: "Software\Classes\{#Html}\Application"; ValueType: string; ValueName: "ApplicationIcon"; ValueData: "{#Icon},0"
Root: HKCU; Subkey: "Software\Classes\{#Html}\Application"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "Browse the web"
Root: HKCU; Subkey: "Software\Classes\{#Html}\Application"; ValueType: string; ValueName: "ApplicationCompany"; ValueData: "imbencetsx"
Root: HKCU; Subkey: "Software\Classes\{#Html}\Application"; ValueType: string; ValueName: "AppUserModelId"; ValueData: "{#Id}"
Root: HKCU; Subkey: "Software\Classes\{#Html}\DefaultIcon"; ValueType: string; ValueData: "{#Icon},0"
Root: HKCU; Subkey: "Software\Classes\{#Html}\shell\open\command"; ValueType: string; ValueData: """{#Open}"" --single-argument %1"
Root: HKCU; Subkey: "{#Client}"; ValueType: string; ValueData: "{#Name}"; Flags: uninsdeletekey
Root: HKCU; Subkey: "{#Client}\DefaultIcon"; ValueType: string; ValueData: "{#Icon},0"
Root: HKCU; Subkey: "{#Client}\shell\open\command"; ValueType: string; ValueData: """{#Open}"""
Root: HKCU; Subkey: "{#Client}\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "{#Name}"
Root: HKCU; Subkey: "{#Client}\Capabilities"; ValueType: string; ValueName: "ApplicationIcon"; ValueData: "{#Icon},0"
Root: HKCU; Subkey: "{#Client}\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "Browse the web"
Root: HKCU; Subkey: "{#Client}\Capabilities\StartMenu"; ValueType: string; ValueName: "StartMenuInternet"; ValueData: "{#Name}"
Root: HKCU; Subkey: "{#Client}\Capabilities\URLAssociations"; ValueType: string; ValueName: "http"; ValueData: "{#Html}"
Root: HKCU; Subkey: "{#Client}\Capabilities\URLAssociations"; ValueType: string; ValueName: "https"; ValueData: "{#Html}"
#define File(str Kind) \
  'Root: HKCU; Subkey: "' + Client + '\Capabilities\FileAssociations"; ValueType: string; ValueName: "' + Kind + '"; ValueData: "' + Html + '"' + NewLine + \
  'Root: HKCU; Subkey: "Software\Classes\' + Kind + '\OpenWithProgids"; ValueType: string; ValueName: "' + Html + '"; ValueData: ""; Flags: uninsdeletevalue'
{#File(".htm")}
{#File(".html")}
{#File(".shtml")}
{#File(".svg")}
{#File(".webp")}
{#File(".xht")}
{#File(".xhtml")}
Root: HKCU; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "{#Name}"; ValueData: "{#Client}\Capabilities"; Flags: uninsdeletevalue
; What the browser itself writes: its notifications' name, and open at login.
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\{#Id}"; ValueType: none; Flags: dontcreatekey uninsdeletekey
Root: HKCU; Subkey: "{#Run}\Run"; ValueType: none; ValueName: "savannardia"; Flags: dontcreatekey uninsdeletevalue
Root: HKCU; Subkey: "{#Run}\Explorer\StartupApproved\Run"; ValueType: none; ValueName: "savannardia"; Flags: dontcreatekey uninsdeletevalue

[Code]
function Running: Boolean;
var
  Path: String;
  Locator, Service, Found: Variant;
begin
  Result := False;
  Path := ExpandConstant('{app}\Ardia.exe');
  StringChangeEx(Path, '\', '\\', True);
  StringChangeEx(Path, '''', '\''', True);
  try
    Locator := CreateOleObject('WbemScripting.SWbemLocator');
    Service := Locator.ConnectServer('.', 'root\CIMV2');
    Found := Service.ExecQuery('SELECT ProcessId FROM Win32_Process WHERE ExecutablePath = ''' + Path + '''');
    Result := Found.Count > 0;
  except
    Log('Whether Savannardia runs could not be checked: ' + GetExceptionMessage);
  end;
end;

{ The browser may still be on its way out when Windows says it is closed, and its files can't be replaced then. }
procedure WaitUntilGone;
var
  Waited: Integer;
begin
  Waited := 0;
  while Running and (Waited < 20000) do
  begin
    Sleep(250);
    Waited := Waited + 250;
  end;
end;

function InitializeUninstall: Boolean;
begin
  Result := True;
  while Result and Running do
    Result := SuppressibleMsgBox('Quit Savannardia first, then press OK. Your tabs and settings are kept.', mbInformation, MB_OKCANCEL, IDCANCEL) = IDOK;
end;
