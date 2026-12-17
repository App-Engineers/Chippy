; Chippy Setup Script for Inno Setup 7
; Professional installer with custom branding

#define MyAppName "Chippy"
#define MyAppVersion "0.1.0"
#define MyAppPublisher "App-Engineers"
#define MyAppURL "https://github.com/App-Engineers/Chippy"
#define MyAppExeName "chippy-ui.exe"
#define MyAppServerExeName "chippy-server.exe"

[Setup]
; AppId removed — optional for simple installers
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
AppUpdatesURL={#MyAppURL}
DefaultDirName={localappdata}\Chippy
DefaultGroupName={#MyAppName}
AllowNoIcons=yes
LicenseFile=
OutputDir=D:\DesktopApps\chippy\installer
OutputBaseFilename=chippy-setup
Compression=lzma
SolidCompression=yes
WizardStyle=modern
PrivilegesRequired=lowest
ChangesAssociations=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "quicklaunchicon"; Description: "{cm:CreateQuickLaunchIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "C:\Users\Aiden\AppData\Local\Chippy\chippy-server.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "C:\Users\Aiden\AppData\Local\Chippy\chippy-ui.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{group}\{cm:UninstallProgram,{#MyAppName}}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "Launch Chippy"; Flags: nowait postinstall skipifsilent

[Code]
function InitializeSetup(): Boolean;
begin
  Result := True;
end;
