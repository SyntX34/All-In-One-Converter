; Inno Setup Script for OmniConvert
; Developed by SyntX34 - Copyright (C) 2026 SyntX34

#ifndef MyAppVersion
  #define MyAppVersion "0.3.0"
#endif
#ifndef MyVariant
  #define MyVariant "GUI"
#endif
#ifndef MyArch
  #define MyArch "x64"
#endif
#ifndef MyAppExeName
  #define MyAppExeName "omni-gui.exe"
#endif
#ifndef MySourceDir
  #define MySourceDir "..\..\dist\stage-web-x64"
#endif
#ifndef MyOutputDir
  #define MyOutputDir "..\..\dist\out-x64"
#endif

#define MyAppName "OmniConvert"
#define MyAppPublisher "SyntX34"
#define MyAppURL "https://github.com/SyntX34/All-In-One-Converter"

[Setup]
AppId={{4A9E2C1F-8B34-4D72-A6E1-9F3C5B82E034}
AppName={#MyAppName} ({#MyVariant})
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}/issues
AppUpdatesURL={#MyAppURL}/releases
AppCopyright=Copyright (C) 2026 SyntX34. Licensed under Apache-2.0.
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
AllowNoIcons=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
OutputDir={#MyOutputDir}
OutputBaseFilename=OmniConvertSetup-{#MyVariant}-{#MyAppVersion}-{#MyArch}
SetupIconFile=..\..\resources\icons\app_icon.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
LicenseFile=..\..\LICENSE
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
#if MyVariant == "GUI"
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "autostart"; Description: "Launch OmniConvert automatically when Windows starts"; GroupDescription: "System Integration:"; Flags: unchecked
#endif
Name: "addpath"; Description: "Add omni-cli to user PATH"; GroupDescription: "System Integration:"

[Files]
Source: "{#MySourceDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
#if MyVariant == "GUI"
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon
#endif
Name: "{group}\{cm:UninstallProgram,{#MyAppName}}"; Filename: "{uninstallexe}"

#if MyVariant == "GUI"
[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "OmniConvert"; ValueData: """{app}\{#MyAppExeName}"""; Flags: uninsdeletevalue; Tasks: autostart

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
#endif
