; The one-button installer. It carries the files and runs our own "winmakase setup" and "winmakase remove", which do the rest and undo it.
; inno.ps1 compiles it, with: Version, From (the folder pack.ps1 made), To, and Signed (where the signed uninstaller goes).
#define Id "{6C0F6B0E-3E0B-4F0D-9B5E-6A1D0A4E7C52}"

[Setup]
AppId={{#Id}
AppName=Winmakase
AppVersion={#Version}
AppVerName=Winmakase {#Version}
AppPublisher=Winmakase
AppPublisherURL=https://github.com/winmakase/winmakase
VersionInfoVersion={#Version}
; For one user, and never asks for an administrator. The folder is not a choice, because it has to lie beside the settings.
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\Winmakase
DisableDirPage=yes
DisableProgramGroupPage=yes
; It says again what the page before it says, and cuts the long lines off.
DisableReadyPage=yes
UsePreviousAppDir=no
MinVersion=10.0.22000
ArchitecturesAllowed=x64os
ArchitecturesInstallIn64BitMode=x64os
; A session that is running goes on: the new version lies beside the old one.
CloseApplications=no
RestartApplications=no
UninstallDisplayName=Winmakase
UninstallDisplayIcon={app}\{#Version}\winmakase.exe
UninstallFilesDir={app}\uninstall
WizardStyle=modern
Compression=lzma2
SolidCompression=yes
LZMANumBlockThreads=4
LZMAUseSeparateProcess=yes
OutputDir={#To}
OutputBaseFilename=winmakase-{#Version}-setup
#ifdef Signed
SignedUninstaller=yes
SignedUninstallerDir={#Signed}
#endif

[Files]
; Asked before anything is unpacked, so it comes first.
Source: "{#From}\winmakase.exe"; Flags: dontcopy
Source: "{#From}\*"; DestDir: "{app}\{#Version}"; Flags: recursesubdirs createallsubdirs ignoreversion

[Tasks]
Name: path; Description: "Have winmakase in every terminal"
Name: signin; Description: "Start Winmakase when I sign in to Windows"; Flags: unchecked; Check: First
Name: banners; Description: "Show notifications only as Omarchy's cards, without a sound. While Winmakase runs, this turns on Windows' Do Not Disturb"; Check: Fresh
; Both are Omarchy's own way. For a quiet install without them: /MERGETASKS="!clipboard,!weather"
Name: clipboard; GroupDescription: "Both are on in Omarchy. Untick what you don't want. You can change them later."; Description: "Clipboard history: brings back your last 500 copies. They stay in files on this PC, and copies that a password manager marks as secret are skipped."; Check: Fresh
Name: weather; GroupDescription: "Both are on in Omarchy. Untick what you don't want. You can change them later."; Description: "Weather in the bar: every 15 minutes it asks geo.omarchy.org, wttr.in and open-meteo.com for your rough location and the forecast. They see your internet address."; Check: Fresh

[Run]
Filename: "{app}\{#Version}\winmakase-session.exe"; Parameters: "open"; Description: "Start Winmakase now. Ctrl+Alt+Shift+Backspace brings Windows' own desktop back"; Flags: postinstall nowait skipifsilent; Check: Worked

[Messages]
SelectTasksLabel2=Choose what you want, then click Install.
FinishedLabelNoIcons=Winmakase is installed. Start and stop it from the Start menu.%n%nWhile it runs, the Windows key by itself opens your apps, and Ctrl+Esc opens Start. The Windows taskbar is hidden. To keep it: winmakase taskbar leave
FinishedLabel=Winmakase is installed. Start and stop it from the Start menu.%n%nWhile it runs, the Windows key by itself opens your apps, and Ctrl+Esc opens Start. The Windows taskbar is hidden. To keep it: winmakase taskbar leave

[Code]
var
  Failed, NoSettings: Boolean;
  Before: String;
  Names: TArrayOfString;

{ What the program said, for a log or a message. }
function Told(const Said: TExecOutput): String;
var
  I: Integer;
begin
  Result := '';
  for I := 0 to GetArrayLength(Said.StdOut) - 1 do Result := Result + Said.StdOut[I] + #13#10;
  for I := 0 to GetArrayLength(Said.StdErr) - 1 do Result := Result + Said.StdErr[I] + #13#10;
end;

function AskIn(const Folder, Parameters: String; var Said: String): Boolean;
var
  Code: Integer;
  Output: TExecOutput;
begin
  Result := ExecAndCaptureOutput(ExpandConstant(Folder + '\winmakase.exe'), Parameters, '', SW_HIDE, ewWaitUntilTerminated, Code, Output);
  if Result then Said := Told(Output) else Said := SysErrorMessage(Code);
  { In a terminal that names who speaks. In a box of the installer's it says the name twice. }
  if Pos('winmakase: ', Said) = 1 then Delete(Said, 1, Length('winmakase: '));
  Log('winmakase ' + Parameters + ': ' + IntToStr(Code) + #13#10 + Said);
  Result := Result and (Code = 0);
end;

function Ask(const Parameters: String; var Said: String): Boolean;
begin
  Result := AskIn('{app}\{#Version}', Parameters, Said);
end;

function InitializeSetup(): Boolean;
var
  Said: String;
begin
  RegQueryStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{#Id}_is1', 'DisplayVersion', Before);
  NoSettings := not DirExists(ExpandConstant('{localappdata}\Winmakase\home'));
  { Setup copies bash from Git for Windows. Without one nothing is installed. }
  ExtractTemporaryFile('winmakase.exe');
  Result := AskIn('{tmp}', 'git find', Said);
  if not Result then SuppressibleMsgBox(Said + #13#10 + 'Nothing was installed. Run this installer again when Git is there.', mbError, MB_OK, IDOK);
end;

{ The page with the choices is the last one, and Inno Setup would have it say Next. }
procedure CurPageChanged(CurPageID: Integer);
begin
  if CurPageID = wpSelectTasks then WizardForm.NextButton.Caption := SetupMessage(msgButtonInstall);
end;

{ Later on somebody may have changed how it starts, and an update must not undo that. }
function First(): Boolean;
begin
  Result := Before = '';
end;

{ Settings that an uninstall kept say already what somebody wants. }
function Fresh(): Boolean;
begin
  Result := First() and NoSettings;
end;

{ Puts the folders with a version of ours in Names: each has a list of its files, or is one that was being deleted. }
procedure FindVersions();
var
  Found: TFindRec;
  Root: String;
  N: Integer;
begin
  Root := ExpandConstant('{app}');
  N := 0;
  SetArrayLength(Names, 0);
  if FindFirst(Root + '\*', Found) then
  try
    repeat
      if (Found.Attributes and FILE_ATTRIBUTE_DIRECTORY <> 0) and (FileExists(Root + '\' + Found.Name + '\files.sha256') or (ExtractFileExt(Found.Name) = '.old')) then begin
        N := N + 1;
        SetArrayLength(Names, N);
        Names[N - 1] := Root + '\' + Found.Name;
      end;
    until not FindNext(Found);
  finally
    FindClose(Found);
  end;
end;

{ The same version again, over itself: what is in use can't be written over. }
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Said: String;
begin
  Result := '';
  if FileExists(ExpandConstant('{app}\{#Version}\winmakase.exe')) then
    if not Ask('stop', Said) then Result := 'Nothing was installed, because Winmakase did not stop cleanly. Your ordinary desktop is back, and you can start Winmakase again from the Start menu. To install, try once more, and if it says the same, restart this PC first.' + #13#10#13#10 + Said;
end;

procedure CurStepChanged(Step: TSetupStep);
var
  Said, Words: String;
  I: Integer;
begin
  if Step <> ssPostInstall then Exit;
  { For what "winmakase update" says. winget's manifest passes /BY=winget. }
  if CompareText(ExpandConstant('{param:BY|}'), 'winget') = 0 then Words := 'setup --by winget' else Words := 'setup --by installer';
  if not WizardIsTaskSelected('path') then Words := Words + ' --no-path';
  if Fresh() and not WizardIsTaskSelected('clipboard') then Words := Words + ' --no-clipboard';
  if Fresh() and not WizardIsTaskSelected('weather') then Words := Words + ' --no-weather';
  if Fresh() and not WizardIsTaskSelected('banners') then Words := Words + ' --leave-banners';
  Failed := not Ask(Words, Said);
  if Failed then
    SuppressibleMsgBox('The files are there, but Winmakase could not be set up:' + #13#10#13#10 + Said, mbError, MB_OK, IDOK)
  else begin
    if First() and WizardIsTaskSelected('signin') then Ask('autostart on', Said);
    { All but this one and the one before it, which "winmakase back" goes back to. One that a session still uses can't be renamed, and stays until the next time. }
    if Before = '{#Version}' then Exit;
    FindVersions();
    for I := 0 to GetArrayLength(Names) - 1 do
      if (ExtractFileName(Names[I]) <> '{#Version}') and (ExtractFileName(Names[I]) <> Before) then
        if (ExtractFileExt(Names[I]) = '.old') then DelTree(Names[I], True, True, True)
        else if RenameFile(Names[I], Names[I] + '.old') then DelTree(Names[I] + '.old', True, True, True);
  end;
end;

function Worked(): Boolean;
begin
  Result := not Failed;
end;

function GetCustomSetupExitCode(): Integer;
begin
  if Failed then Result := 1 else Result := 0;
end;

{ /EVERYTHING deletes the settings too, for an uninstall without a person there, who would be asked. }
function Everything(): Boolean;
var
  I: Integer;
begin
  Result := False;
  for I := 1 to ParamCount do
    if CompareText(ParamStr(I), '/EVERYTHING') = 0 then Result := True;
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
var
  Said, Words: String;
  I: Integer;
begin
  { Inno Setup takes away only a folder that it made. One that was there before, from a zip or an uninstall that broke off, stayed. This one deletes it when it is empty and not otherwise. }
  if Step = usPostUninstall then RemoveDir(ExpandConstant('{app}'));
  if Step <> usUninstall then Exit;
  { The session ends before the question. A window manager that moves the focus while the box comes up can leave it without the keys. Whether it could be stopped, remove finds out itself. }
  Ask('stop', Said);
  Words := 'remove';
  if Everything() then Words := Words + ' --everything'
  { Windows' own quiet way passes /SILENT alone, which doesn't silence a message box. }
  else if not UninstallSilent() then
    if MsgBox('Delete your settings and themes as well?' + #13#10#13#10 + 'No keeps them in ' + ExpandConstant('{localappdata}\Winmakase') + '.', mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then Words := Words + ' --everything';
  if not Ask(Words, Said) then begin
    if not UninstallSilent() then MsgBox('Winmakase could not be removed, and its files stay where they are:' + #13#10#13#10 + Said, mbError, MB_OK);
    Abort;
  end;
  { Older versions, and what the sessions made in there, are in no list of the installer's. }
  FindVersions();
  for I := 0 to GetArrayLength(Names) - 1 do DelTree(Names[I], True, True, True);
end;
