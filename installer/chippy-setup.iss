;===============================================================================
; Chippy Setup Script for Inno Setup
; Build:  iscc installer/chippy-setup.iss
;===============================================================================

#define MyAppName "Chippy"
#define MyAppVersion "0.1.0"
#define MyAppPublisher "App Engineers"
#define MyAppURL "https://github.com/App-Engineers/Chippy"
#define MyAppExe "chippy-ui.exe"
#define MyServerExe "chippy-server.exe"

[Setup]
AppId={{5A1B2C3D-E4F5-6789-ABCD-EF0123456789}}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
AppUpdatesURL={#MyAppURL}
VersionInfoVersion={#MyAppVersion}
; Per-user install by default; no admin required unless install dir needs it
DefaultDirName={localappdata}\Chippy
DefaultGroupName=Chippy
AllowNoIcons=yes
LicenseFile=LICENSE
OutputDir=installer\output
OutputBaseFilename=Chippy-setup
Compression=lzma
SolidCompression=yes
WizardStyle=modern
PrivilegesRequired=low
UninstallDisplayIcon={app}\{#MyAppExe}
ChangesEnvironment=false

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Descr: "&Create a desktop shortcut"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "quicklaunchicon"; Descr: "&Create a Quick Launch icon"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Dirs]
Name: "{app}"
Name: "{localappdata}\Chippy"

[Files]
; The application binaries
Source: "target\release\{#MyAppExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "target\release\{#MyServerExe}"; DestDir: "{app}"; Flags: ignoreversion
; License
Source: "LICENSE"; DestDir: "{app}"; Flags: ignoreversion
; Branding asset (cookie mark) used by the app
Source: "assets\icon\chippy_cookie.svg"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Chippy"; Filename: "{app}\{#MyAppExe}"
Name: "{group}\{cm:UninstallProgram, Chippy}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\Chippy"; Filename: "{app}\{#MyAppExe}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExe}"; Description: "{cm:LaunchProgram,Chippy}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; Remove installed program files and shortcuts
Type: filesanddirs; Name: "{app}"
; Do NOT delete user data (settings, conversation history, token). Those live
; in %LOCALAPPDATA%\Chippy\ and are preserved across uninstall/reinstall.

[Code]
function InitializeSetup(): Boolean;
begin
  Result := True;
end;

function CurStepChanged(CurStep: TInstallStep): Boolean;
begin
  Result := True;
  if CurStep = ssDone then
  begin
    { No auto-launch here; handled by [Run] section }
  end;
end;

procedure CurUninstallChanged(CurUninstall: TUninstallStep);
begin
  { Keep user data: do not delete %LOCALAPPDATA%\Chippy\ }
end;