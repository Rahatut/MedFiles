; Built by the release workflow:  ISCC.exe /DVersion=1.0.0 medfiles.iss
#ifndef Version
  #define Version "0.0.0"
#endif

[Setup]
AppId={{6B1E2C4A-9D37-4F0B-A5C8-3E7D1F2A9B64}
AppName=MedFiles
AppVersion={#Version}
AppPublisher=MedFiles contributors
AppPublisherURL=https://github.com/Loona6/MedFiles
DefaultDirName={autopf}\MedFiles
DisableProgramGroupPage=yes
; Installs for the current user, so no administrator rights are needed.
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\..\dist
OutputBaseFilename=MedFiles-{#Version}-windows-x64-setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked

[Files]
Source: "..\..\target\x86_64-pc-windows-msvc\release\medfiles.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\MedFiles"; Filename: "{app}\medfiles.exe"
Name: "{autodesktop}\MedFiles"; Filename: "{app}\medfiles.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\medfiles.exe"; Description: "Start MedFiles"; Flags: nowait postinstall skipifsilent
