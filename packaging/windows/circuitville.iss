; Circuitville installer for Inno Setup 6.
;
;   iscc /DVersion=0.1.0 /DExe=path\to\circuitville.exe /DGuide=path\to\tutorial\web ^
;        /DIcon=path\to\circuitville.ico /DOutDir=dist packaging\windows\circuitville.iss
;
; Every /D is optional; the defaults below work from a checkout after `cargo build --release -p circuitville` on Windows.
; Icon defaults to none (Inno's own setup icon); the program and its shortcuts still use the icon inside circuitville.exe.
;
; Same behaviour as circuitville.nsi: a per-user install (no administrator rights, nothing outside the user's profile)
; to %LOCALAPPDATA%\Programs\Circuitville, Start menu shortcuts, an optional desktop shortcut, .circuitville files opened by
; Circuitville for this user, and an entry in Settings > Apps with an uninstaller. Uninstalling keeps the user's own data
; (profiles, saved circuits, settings in %USERPROFILE%\.circuitville).
;
; Installed files: circuitville.exe, README.txt, CHANGELOG.txt, LICENSE.txt and the Field Guide (guide\: index.html,
; img\, fonts\ with their OFL licences). circuitville.exe opens guide\index.html from Help > Field Guide; the PDF of the
; guide is not included.

#ifndef Version
  #define Version "0.1.0"
#endif
#ifndef Root
  #define Root "..\.."
#endif
#ifndef Exe
  #define Exe Root + "\target\release\circuitville.exe"
#endif
#ifndef Guide
  #define Guide Root + "\tutorial\web"
#endif
#ifndef OutDir
  #define OutDir Root + "\dist"
#endif

#define App "Circuitville"
#define ProgId "Circuitville.Circuit"

[Setup]
AppId={{6C1E5E8B-1C5F-4E43-9A57-0B7D5A4E2F31}
AppName={#App}
AppVersion={#Version}
AppVerName={#App} {#Version}
AppPublisher=Circuitville contributors
AppCopyright=Apache-2.0 (code), CC-BY (docs and artwork)
VersionInfoVersion={#Version}
VersionInfoDescription={#App} installer
; per user, never asks for administrator rights
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=
DefaultDirName={localappdata}\Programs\{#App}
DisableProgramGroupPage=yes
UsePreviousAppDir=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir={#OutDir}
OutputBaseFilename=Circuitville-{#Version}-Setup
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\circuitville.exe
UninstallDisplayName={#App}
ChangesAssociations=yes
; if Circuitville is running, ask to close it (the user can save first); nothing is force-closed without asking
CloseApplications=yes
RestartApplications=no
#ifdef Icon
SetupIconFile={#Icon}
#endif

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Messages]
WelcomeLabel2=Circuitville is a Raspberry Pi and electronics simulator for beginners: build circuits, watch real voltages and currents, and write Python that controls them.%n%nIt comes with the Circuitville Field Guide, an illustrated tutorial for learners.%n%nCircuitville installs just for you and does not need administrator rights.

[Tasks]
Name: "assoc"; Description: "Open .circuitville circuit files with Circuitville"; GroupDescription: "Options:"
Name: "desktop"; Description: "Create a desktop shortcut"; GroupDescription: "Options:"; Flags: unchecked

[Files]
Source: "{#Exe}"; DestDir: "{app}"; DestName: "circuitville.exe"; Flags: ignoreversion
Source: "{#Root}\README.md"; DestDir: "{app}"; DestName: "README.txt"; Flags: ignoreversion
Source: "{#Root}\CHANGELOG.md"; DestDir: "{app}"; DestName: "CHANGELOG.txt"; Flags: ignoreversion
#if FileExists(Root + "\LICENSE")
Source: "{#Root}\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
#endif
; the Field Guide: the web version only (index.html, img\, fonts\), no PDF
Source: "{#Guide}\index.html"; DestDir: "{app}\guide"; Flags: ignoreversion
Source: "{#Guide}\img\*"; DestDir: "{app}\guide\img"; Flags: ignoreversion recursesubdirs
Source: "{#Guide}\fonts\*"; Excludes: "*.css"; DestDir: "{app}\guide\fonts"; Flags: ignoreversion recursesubdirs

[InstallDelete]
; pictures from an older guide that the new one no longer uses
Type: filesandordirs; Name: "{app}\guide\img"
; left by the app under its old name, PiSim (same AppId, so this upgrades it in place)
Type: files; Name: "{app}\pisim.exe"
Type: files; Name: "{autoprograms}\PiSim.lnk"
Type: files; Name: "{autoprograms}\PiSim Field Guide.lnk"
Type: files; Name: "{autodesktop}\PiSim.lnk"

[Icons]
Name: "{autoprograms}\{#App}"; Filename: "{app}\circuitville.exe"; Comment: "Raspberry Pi circuit simulator"
Name: "{autoprograms}\{#App} Field Guide"; Filename: "{app}\guide\index.html"; IconFilename: "{app}\circuitville.exe"; Comment: "Illustrated Circuitville tutorial for learners"
Name: "{autodesktop}\{#App}"; Filename: "{app}\circuitville.exe"; Tasks: desktop

[Registry]
Root: HKCU; Subkey: "Software\Classes\.circuitville"; ValueType: string; ValueName: ""; ValueData: "{#ProgId}"; Flags: uninsdeletevalue; Tasks: assoc
Root: HKCU; Subkey: "Software\Classes\{#ProgId}"; ValueType: string; ValueName: ""; ValueData: "Circuitville circuit"; Flags: uninsdeletekey; Tasks: assoc
Root: HKCU; Subkey: "Software\Classes\{#ProgId}\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\circuitville.exe"",0"; Tasks: assoc
Root: HKCU; Subkey: "Software\Classes\{#ProgId}\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\circuitville.exe"" ""%1"""; Tasks: assoc

; circuits saved before the rename keep opening on double-click
Root: HKCU; Subkey: "Software\Classes\.pisim"; ValueType: string; ValueName: ""; ValueData: "{#ProgId}"; Flags: uninsdeletevalue; Tasks: assoc
Root: HKCU; Subkey: "Software\Classes\PiSim.Circuit"; Flags: dontcreatekey deletekey

[Run]
Filename: "{app}\circuitville.exe"; Description: "Start {#App} now"; Flags: nowait postinstall skipifsilent
Filename: "{app}\guide\index.html"; Description: "Open the Field Guide"; Flags: nowait postinstall skipifsilent shellexec unchecked

[UninstallDelete]
Type: filesandordirs; Name: "{app}\guide"

[Code]
// If Circuitville is already installed for this user, offer to uninstall it before the new version goes in.
// The user's own data (profiles, saved circuits, settings in %USERPROFILE%\.circuitville) is kept by the uninstaller.
const
  UninstKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{6C1E5E8B-1C5F-4E43-9A57-0B7D5A4E2F31}_is1';  // AppId above, with its single braces

var
  PrevPage: TInputOptionWizardPage;
  PrevUninstaller: String;
  PrevVersion: String;

function FindPreviousInstall(): Boolean;
var
  S: String;
begin
  Result := False;
  PrevUninstaller := '';
  PrevVersion := '';
  if RegQueryStringValue(HKCU, UninstKey, 'UninstallString', S) or
     RegQueryStringValue(HKLM, UninstKey, 'UninstallString', S) then
  begin
    PrevUninstaller := RemoveQuotes(Trim(S));
    if not RegQueryStringValue(HKCU, UninstKey, 'DisplayVersion', PrevVersion) then
      RegQueryStringValue(HKLM, UninstKey, 'DisplayVersion', PrevVersion);
    Result := FileExists(PrevUninstaller);
  end;
end;

procedure InitializeWizard();
var
  Desc: String;
begin
  if not FindPreviousInstall() then Exit;
  Desc := '{#App}';
  if PrevVersion <> '' then Desc := Desc + ' ' + PrevVersion;
  PrevPage := CreateInputOptionPage(wpWelcome, 'Previous installation found',
    Desc + ' is already installed.', 'Choose what to do with it before installing {#App} {#Version}:', True, False);
  PrevPage.Add('Uninstall the previous version first (recommended; your circuits and settings are kept)');
  PrevPage.Add('Install over the previous version');
  PrevPage.SelectedValueIndex := 0;
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  Code: Integer;
begin
  if (CurStep = ssInstall) and (PrevPage <> nil) and (PrevPage.SelectedValueIndex = 0) then
  begin
    WizardForm.StatusLabel.Caption := 'Uninstalling the previous version...';
    if not Exec(PrevUninstaller, '/VERYSILENT /NORESTART /SUPPRESSMSGBOXES', '', SW_HIDE, ewWaitUntilTerminated, Code)
       or (Code <> 0) then
      MsgBox('The previous version could not be uninstalled completely (is Circuitville still running?). ' +
             'Setup will continue and install over it.', mbInformation, MB_OK);
  end;
end;
