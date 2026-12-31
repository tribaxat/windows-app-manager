#ifndef ReleaseVersion
  #error Use packaging/Build.ps1 to supply ReleaseVersion.
#endif
[Setup]
AppId=AppManager.Rust.Tauri
AppName=Windows App Manager
AppVersion={#ReleaseVersion}
VersionInfoVersion={#ReleaseVersion}.0
DefaultDirName={localappdata}\Programs\AppManagerRust
PrivilegesRequired=lowest
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64
ArchitecturesInstallIn64BitMode=x64
MinVersion=10.0.22000
WizardStyle=modern
OutputDir=..\artifacts
OutputBaseFilename=Windows-App-Manager-Setup-x64
SetupIconFile=..\src-tauri\icons\icon.ico
UninstallDisplayIcon={app}\app-manager-rust.exe
CloseApplications=yes
RestartApplications=no
Compression=lzma2/fast
SolidCompression=yes

[Tasks]
Name: daily; Description: "Check daily at 10:00 AM while signed in"; GroupDescription: "Background checks"; Flags: checkedonce
Name: desktopicon; Description: "Create a desktop shortcut"; Flags: unchecked

[Files]
Source: "..\artifacts\{#ReleaseVersion}\Windows-App-Manager\*"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\Windows App Manager"; Filename: "{app}\app-manager-rust.exe"
Name: "{userdesktop}\Windows App Manager"; Filename: "{app}\app-manager-rust.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\app-manager-rust.exe"; Parameters: "--enable-check"; Flags: runhidden waituntilterminated; Tasks: daily
Filename: "{app}\app-manager-rust.exe"; Parameters: "--disable-check"; Flags: runhidden waituntilterminated; Tasks: not daily
Filename: "{app}\app-manager-rust.exe"; Description: "Launch Windows App Manager"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{app}\app-manager-rust.exe"; Parameters: "--disable-check"; Flags: runhidden waituntilterminated; RunOnceId: "RemoveAppManagerRustTask"
