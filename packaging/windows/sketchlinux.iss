; SPDX-FileCopyrightText: 2026 SketchLinux contributors
; SPDX-License-Identifier: GPL-3.0-or-later
;
; Inno Setup script of the Windows installer; packaging/windows/build.sh passes Version, Source
; (the dist/SketchLinux folder) and Icon. Installs for all users or only the current one,
; adds a Start menu entry, opens .skl documents with SketchLinux and can be uninstalled.

#ifndef Version
  #define Version "0.0.0"
#endif

[Setup]
AppId={{0A2B0F20-8119-4399-BD6E-EE02E0E2F76E}
AppName=SketchLinux
AppVersion={#Version}
AppPublisher=SketchLinux contributors
AppPublisherURL=https://github.com/InzLukaszFuszara/SketchLinux
AppSupportURL=https://github.com/InzLukaszFuszara/SketchLinux/issues
DefaultDirName={autopf}\SketchLinux
DefaultGroupName=SketchLinux
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
LicenseFile={#Source}\LICENSE
SetupIconFile={#Icon}
UninstallDisplayIcon={app}\sketchlinux.ico
ChangesAssociations=yes
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
OutputBaseFilename=SketchLinux-x86_64-setup

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "pl"; MessagesFile: "compiler:Languages\Polish.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#Source}\*"; DestDir: "{app}"; Flags: recursesubdirs ignoreversion
Source: "{#Icon}"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\SketchLinux"; Filename: "{app}\bin\sketchlinux.exe"; IconFilename: "{app}\sketchlinux.ico"
Name: "{autodesktop}\SketchLinux"; Filename: "{app}\bin\sketchlinux.exe"; IconFilename: "{app}\sketchlinux.ico"; Tasks: desktopicon

[Registry]
Root: HKA; Subkey: "Software\Classes\.skl"; ValueType: string; ValueName: ""; ValueData: "SketchLinux.Document"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\SketchLinux.Document"; ValueType: string; ValueName: ""; ValueData: "SketchLinux document"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\SketchLinux.Document\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\sketchlinux.ico"
Root: HKA; Subkey: "Software\Classes\SketchLinux.Document\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\bin\sketchlinux.exe"" ""%1"""

[Run]
Filename: "{app}\bin\sketchlinux.exe"; Description: "{cm:LaunchProgram,SketchLinux}"; Flags: nowait postinstall skipifsilent
