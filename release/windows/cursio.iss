; Cursio for Windows: the installer of one person (Inno Setup 6.3 or newer, https://jrsoftware.org/isinfo.php).
;
; It puts what release\windows\package.ps1 made (its stage folder, the tree that the zip holds) in %LOCALAPPDATA%\Programs\Cursio, which is
; the place that src\win_install.rs keeps the builds in: cursio.cmd, cursio-launch.exe and the pointer `current` beside one folder for each
; build, <version>\cursio.exe. It asks for no administrator, adds an entry to the Start menu and (if the person leaves it ticked) the folder
; to the PATH of the person, and has an uninstaller that takes both away. Before the uninstaller takes a file away it ends the session server
; and the programs of the panes ([UninstallRun]): they run from files of this folder, and Windows does not delete a program while it runs. The uninstaller also takes away the login
; item of the person (the value `Cursio` of the Run key, which the switch in the Settings of Cursio writes and this setup never does) when it starts a program of this folder. The entry of the Start
; menu is this setup's only while it leads to the cursio-launch.exe of this folder with nothing added after the program (IsOurEntry). The setup does not write over an entry of that name that is not its
; own (EntryMayBeWritten), and it keeps its own entry out of the log of the uninstaller (uninsneveruninstall): a log takes an entry by its name and does not ask whose it is. The uninstaller takes the
; entry away itself (RemoveOwnEntry), after it has read the entry once more. The log of an install may still hold a record that takes an entry of that name (a setup of an earlier script adds one to it,
; and a script can neither read a log nor take a record out of it), so the uninstaller stops, before it changes anything, while an entry that is not shown to be this setup's stands there (InitializeUninstall).
;
; The entry of the Start menu and the start after the setup run cursio-launch.exe, which is of the window subsystem (Windows makes no console
; for it): it starts the program of the build that `current` names, and ends. cursio.cmd stays for a terminal, where the words are typed.
;
; The entry of the Start menu carries the id that the window gives itself (AppUserModelID, the text of src\os_identity.rs), so that the button
; of the window in the taskbar and the entry that it was pinned from are one Cursio and not two. The menu of a folder in Explorer gets
; "Open in Cursio", on a folder and on the background of one that is open, for this person only: it runs cursio-launch.exe with the folder as its
; one word, as `cursio PATH` is typed. The address `cursio://` is registered for the same person. The setup writes none of the three where a command of another program already stands, and the uninstaller takes
; the values that the setup wrote, and a key that is then empty, while the command is still this setup's: what somebody else added to such a key stays (RemoveOwnRegistrations).
;
; Make it, after package.ps1 (nothing in the repository runs this; ISCC.exe is not on every computer):
;
;   ISCC.exe /DVersion=0.1.0-alpha.2 /DSource=C:\cp\out\0.1.0-alpha.2\stage /DOutput=C:\cp\out\0.1.0-alpha.2 release\windows\cursio.iss
;
; and it writes <Output>\cursio-<version>-windows-x64-setup.exe, which is not signed (SmartScreen asks about it as it does about the zip).
; The names here are the ones of src\win_install.rs (a test of the repository holds them to it): UNDER_LOCAL, EXE, CURRENT, PREVIOUS, LAUNCHER.
; The name cursio-launch.exe is the one of Cargo.toml and package.ps1, which another test holds it to.

#if VER < EncodeVer(6, 3, 0)
  #error This installer needs Inno Setup 6.3 or newer
#endif
#ifndef Version
  #error Give the version with /DVersion=0.1.0-alpha.2
#endif
#ifndef Source
  #error Give the stage folder that package.ps1 made with /DSource=FOLDER
#endif
#ifndef Output
  #define Output SourcePath
#endif

[Setup]
; One id for every version, so that a later setup is an update of this one and Windows lists one Cursio.
AppId={{52C0A613-508A-4074-BB6B-63C805466A00}
AppName=Cursio
AppVersion={#Version}
AppVerName=Cursio {#Version}
AppPublisher=Cursio
DefaultDirName={localappdata}\Programs\Cursio
UsePreviousAppDir=no
SetupMutex=CursioSetup52C0A613
DisableDirPage=yes
DefaultGroupName=Cursio
DisableProgramGroupPage=yes
; One person's program: nothing is written outside the profile of the person who runs it.
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; Windows 10 version 1809: the first with the pseudo-console that a pane needs.
MinVersion=10.0.17763
Compression=lzma2
SolidCompression=yes
OutputDir={#Output}
OutputBaseFilename=cursio-{#Version}-windows-x64-setup
WizardStyle=modern
UninstallDisplayName=Cursio
; The icon is the small program's, which has the same one built in and stands in the same place for every build: the folder of one build goes when an update takes that build away, and an icon that was in
; it is then the blank page of a file with no icon, in this list and in the Start menu.
UninstallDisplayIcon={app}\cursio-launch.exe
ChangesEnvironment=yes
; Each build has a folder of its own, so no file of a program that runs is written over: nothing has to be closed.
CloseApplications=no
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "path"; Description: "Put Cursio on my PATH, so that typing cursio works in any terminal"; GroupDescription: "Terminal:"

[Files]
; The build: its program and its licences, in the folder that is named like it.
Source: "{#Source}\{#Version}\*"; DestDir: "{app}\{#Version}"; Flags: ignoreversion recursesubdirs createallsubdirs; Check: BuildMayBeWritten
Source: "{#Source}\Read me first.txt"; DestDir: "{app}"; Flags: ignoreversion onlyifdoesntexist
Source: "{#Source}\cursio.cmd"; DestDir: "{app}"; Flags: ignoreversion onlyifdoesntexist
; What a double-click starts. It is the same for every build, as the launcher is: it reads the pointer.
Source: "{#Source}\cursio-launch.exe"; DestDir: "{app}"; Flags: ignoreversion onlyifdoesntexist
; The pointer is the last file: until it is written the build that was current still is, so a setup that stops half way leaves what ran. What was current is kept as `previous` right before the
; pointer is replaced (BeforeInstall), and not at the start of the setup: a setup that stops before its last file (a scanner that holds a file, a full disk, a power cut) leaves `previous` as it was. A stop
; between that call and the pointer leaves `previous` naming the build that is current, and the build that it named before is on its second line (KeepPrevious), where the window finds it.
Source: "{#Source}\current"; DestDir: "{app}"; DestName: "{code:PointerStage}"; Flags: ignoreversion uninsneveruninstall; BeforeInstall: KeepPrevious; AfterInstall: CommitCurrent

[Icons]
; uninsneveruninstall keeps the entry out of the log of the uninstaller, which would take whatever stands under its name, and the uninstaller takes the entry itself while it is this setup's (RemoveOwnEntry).
; The Check is false where an entry of that name is there and is not shown to be this setup's: the setup leaves it as it is.
Name: "{autoprograms}\Cursio"; Filename: "{app}\cursio-launch.exe"; WorkingDir: "{%USERPROFILE}"; IconFilename: "{app}\cursio-launch.exe"; AppUserModelID: "dev.cursio.terminal"; Flags: uninsneveruninstall; Check: EntryMayBeWritten

[Registry]
; The words of the folder menu are the ones of the Mac's service of the same name. The icon is the launcher's, whose path is the same for every build, so that an update
; does not leave the menu with an icon that is gone. The folder is the one word of the command, as `cursio PATH` takes it. The dot at its end is there because Explorer
; names the root of a drive with a backslash at its end, which a command line reads as the escape of the quote after it; the program works `.` out of the path, as it does
; for `cursio .`.
; Whose each key is, is told by its command: the command is the first row of every key, and the Check of every row of the key (asked right before the row is written) says yes where no command stands
; there yet and where the command is the small program of this folder, as these rows write it (an update, or the same setup run again), and no where the command is anything else (a folder menu entry or
; an address that a person or another program registered under the same name, another install of Cursio's). Nothing of such a key is then written over, and the log (/LOG) says so. No row has uninsdeletekey,
; which takes a whole key by its name at the uninstall, a value or a key that somebody added under it too: the uninstaller takes the values that these rows write, and a key only when nothing is left in it,
; and only while the command is still this setup's (RemoveOwnRegistrations).
Root: HKCU; Subkey: "Software\Classes\Directory\shell\Cursio\command"; ValueType: string; ValueName: ""; ValueData: """{app}\cursio-launch.exe"" ""%1\."""; Check: FolderMenuMayBeWritten
Root: HKCU; Subkey: "Software\Classes\Directory\shell\Cursio"; ValueType: string; ValueName: ""; ValueData: "Open in Cursio"; Check: FolderMenuMayBeWritten
Root: HKCU; Subkey: "Software\Classes\Directory\shell\Cursio"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\cursio-launch.exe"""; Check: FolderMenuMayBeWritten
Root: HKCU; Subkey: "Software\Classes\Directory\Background\shell\Cursio\command"; ValueType: string; ValueName: ""; ValueData: """{app}\cursio-launch.exe"" ""%V\."""; Check: BackgroundMenuMayBeWritten
Root: HKCU; Subkey: "Software\Classes\Directory\Background\shell\Cursio"; ValueType: string; ValueName: ""; ValueData: "Open in Cursio"; Check: BackgroundMenuMayBeWritten
Root: HKCU; Subkey: "Software\Classes\Directory\Background\shell\Cursio"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\cursio-launch.exe"""; Check: BackgroundMenuMayBeWritten
; The address `cursio://`, which the Mac's bundle registers as a URL type: a link in a browser, a tracker or a note opens the window, and the whole link is the one word of the
; command, as `cursio ADDRESS` takes it from a terminal (the program tells an address from a folder by its first letters). The launcher is the same for every build and starts the
; window when none is open. "URL Protocol" empty is what makes Windows treat the key as an address. The command is the first row here too, and the same Check holds the rest of the key to it.
Root: HKCU; Subkey: "Software\Classes\cursio\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\cursio-launch.exe"" ""%1"""; Check: AddressMayBeWritten
Root: HKCU; Subkey: "Software\Classes\cursio"; ValueType: string; ValueName: ""; ValueData: "URL:Cursio"; Check: AddressMayBeWritten
Root: HKCU; Subkey: "Software\Classes\cursio"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""; Check: AddressMayBeWritten
Root: HKCU; Subkey: "Software\Classes\cursio\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\cursio-launch.exe"""; Check: AddressMayBeWritten

[Run]
Filename: "{app}\cursio-launch.exe"; Description: "Start Cursio"; WorkingDir: "{%USERPROFILE}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
; Run by the uninstaller before it takes any file away. It is cursio.cmd of the folder that is being removed (the one beside this uninstaller, and not one that the PATH finds) with
; the one word that asks the session server to end, which ends the programs of the panes with it, and the uninstaller waits for it: the word returns when the server has gone. It is
; hidden, and `cursio.cmd` given a word runs the program in place, so no console is made for it. With no server running the word says so in one line on its error output and ends with
; 1, which nobody sees and the uninstaller does not ask for, and the removal goes on; when no build is current the launcher says so in the same way and ends with 9009. The working
; folder is the person's own, as the entry of [Run] has it, so that no program of this one stands in the folder that is about to be deleted. RunOnceId makes the entries that setups
; run over one another have left in the log of the uninstaller one run, and not one for each.
Filename: "{app}\cursio.cmd"; Parameters: "--kill-server"; WorkingDir: "{%USERPROFILE}"; Flags: runhidden skipifdoesntexist; RunOnceId: "EndSessionServer"

[Code]
#include "setup_commit.inc"

// Where a letter of a string is read, the check that there is one is an `if` of its own and not the left side of an `and`: the manual of Inno Setup does not say that the right side is left
// unread when the left one is false, and the reading of a letter that is not there stops the setup (or the uninstaller) with an error.

// A folder without the backslash that ends it, so that two ways of writing one folder are the same ('' stays '').
function Plain(Folder: String): String;
begin
  Result := Folder;
  if Length(Result) > 3 then
    if Result[Length(Result)] = '\' then
      Delete(Result, Length(Result), 1);
end;

// What was current before this setup is what going back goes to: `previous`, written as win_install writes it (the build and a line end). It is called right before the pointer is replaced (the
// BeforeInstall of that row, the last file), so a setup that stops before then has not touched `previous`, and one that stops after has the pointer on the new build. The one place between is a
// kill after this call and before the pointer: `previous` then names the build that is still current. What `previous` named until now goes on a second line of the same write, which no reader of
// the first line sees, and win_install reads it only where the first line is the build that is current: the way back that was kept stays the way back across the cut, and a setup run again, or
// run again and stopped again, writes the same two lines.
procedure KeepPrevious;
var
  Lines, Before: TArrayOfString;
  Old, Older: String;
begin
  if not LoadStringsFromFile(ExpandConstant('{app}\current'), Lines) then
    exit;
  if GetArrayLength(Lines) = 0 then
    exit;
  Old := Trim(Lines[0]);
  if (Old = '') or (Old = '{#Version}') then
    exit;
  Older := '';
  if LoadStringsFromFile(ExpandConstant('{app}\previous'), Before) then
    if GetArrayLength(Before) > 0 then
    begin
      Older := Trim(Before[0]);
      if Older = Old then
      begin
        Older := '';
        if GetArrayLength(Before) > 1 then
          Older := Trim(Before[1]);
      end;
    end;
  if Older = Old then
    Older := '';
  if Older = '' then
    WritePointer(ExpandConstant('{app}\previous'), Old + #13#10)
  else
    WritePointer(ExpandConstant('{app}\previous'), Old + #13#10 + Older + #13#10);
end;

// The folder goes at the end of the PATH of the person, once, and what was there is kept as it was written (a name with %VARIABLES% stays one, and so does every empty piece between two semicolons and
// at the ends). Where the value ends with a semicolon the folder goes before it and is followed by one: the value then ends as it did, and RemoveFromUserPath gives back exactly what was there.
procedure AddToUserPath(Folder: String);
var
  Old, Rest, Part: String;
  Cut: Integer;
  Done: Boolean;
begin
  Old := '';
  RegQueryStringValue(HKEY_CURRENT_USER, 'Environment', 'Path', Old);
  Rest := Old;
  Done := False;
  while not Done do
  begin
    Cut := Pos(';', Rest);
    if Cut = 0 then
    begin
      Part := Rest;
      Done := True;
    end
    else
    begin
      Part := Copy(Rest, 1, Cut - 1);
      Rest := Copy(Rest, Cut + 1, Length(Rest));
    end;
    if CompareText(Plain(Part), Plain(Folder)) = 0 then
      exit;
  end;
  if Old = '' then
    Old := Folder
  else if Old[Length(Old)] = ';' then
    Old := Old + Folder + ';'
  else
    Old := Old + ';' + Folder;
  RegWriteExpandStringValue(HKEY_CURRENT_USER, 'Environment', 'Path', Old);
end;

// The same folder out of the PATH, and nothing else of it: every other piece stays where it was, the empty ones too (a semicolon at the end, two in a row), so that what AddToUserPath wrote goes back to
// what the person had. A PATH that does not hold the folder is not written at all: the setup put nothing there when the task was off, and the value of the person stays as it was, whatever kind it is.
// Only a value that held the folder is written back, without it.
procedure RemoveFromUserPath(Folder: String);
var
  Old, Rest, Part, Kept: String;
  Cut: Integer;
  Done, Found, Started: Boolean;
begin
  if not RegQueryStringValue(HKEY_CURRENT_USER, 'Environment', 'Path', Old) then
    exit;
  Found := False;
  Started := False;
  Done := False;
  Kept := '';
  Rest := Old;
  while not Done do
  begin
    Cut := Pos(';', Rest);
    if Cut = 0 then
    begin
      Part := Rest;
      Done := True;
    end
    else
    begin
      Part := Copy(Rest, 1, Cut - 1);
      Rest := Copy(Rest, Cut + 1, Length(Rest));
    end;
    if CompareText(Plain(Part), Plain(Folder)) = 0 then
      Found := True
    else
    begin
      if Started then
        Kept := Kept + ';';
      Kept := Kept + Part;
      Started := True;
    end;
  end;
  if Found then
    RegWriteExpandStringValue(HKEY_CURRENT_USER, 'Environment', 'Path', Kept);
end;

// The login item that the switch in the Settings of Cursio writes (the value `Cursio` of the Run key of the person, and the note that Windows keeps beside it when the person turns it off)
// is not among what this setup wrote, so nothing else would take it away, and with the folder gone Windows would ask for a program that is not there at every sign-in. It goes when it
// starts a program of this folder, quoted as Cursio writes it or not; the value of another install of the person's, or one that the person wrote by hand, is not this uninstall's to take.
procedure RemoveLoginItem;
var
  Command, Folder: String;
begin
  if not RegQueryStringValue(HKEY_CURRENT_USER, 'Software\Microsoft\Windows\CurrentVersion\Run', 'Cursio', Command) then
    exit;
  Command := Trim(Command);
  if Command <> '' then
    if Command[1] = '"' then
      Delete(Command, 1, 1);
  Folder := Plain(ExpandConstant('{app}')) + '\';
  if CompareText(Copy(Command, 1, Length(Folder)), Folder) <> 0 then
    exit;
  RegDeleteValue(HKEY_CURRENT_USER, 'Software\Microsoft\Windows\CurrentVersion\Run', 'Cursio');
  RegDeleteValue(HKEY_CURRENT_USER, 'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run', 'Cursio');
end;

// Whether the entry of the Start menu at Entry is the one that this setup made: it leads to the small program of this folder (the one that is being installed in or removed), which is what the entry of
// [Icons] runs, with the letters of the path counted as one (it is the same path), and it has no arguments (a shortcut that somebody made to the same program with words after it is that person's). The
// name of the entry says nothing of whose it is, for another install of Cursio of the person's, or the person, may have written an entry of that name since. One that leads elsewhere (the folder, another
// program of it, a folder that only begins with the same letters), leads nowhere, has arguments or cannot be read is not shown to be this setup's: the failure of Windows to open the file as a shortcut
// stays inside the try, and is no answer but that.
function IsOurEntry(Entry: String): Boolean;
var
  Shell, Link: Variant;
  Target, Arguments: String;
begin
  Result := False;
  if not FileExists(Entry) then
    exit;
  try
    Shell := CreateOleObject('WScript.Shell');
    Link := Shell.CreateShortcut(Entry);
    Target := Link.TargetPath;
    Arguments := Link.Arguments;
    if Arguments = '' then
      Result := CompareText(Trim(Target), ExpandConstant('{app}\cursio-launch.exe')) = 0;
  except
    Result := False;
  end;
end;

function EntryName: String;
begin
  Result := ExpandConstant('{autoprograms}\Cursio.lnk');
end;

// An entry of that name that is there and is not shown to be this setup's: another install's, one that leads nowhere, one that cannot be read. Nothing of this setup writes over it or takes it away.
function EntryIsInTheWay: Boolean;
begin
  Result := False;
  if FileExists(EntryName) then
    Result := not IsOurEntry(EntryName);
end;

// The Check of the entry of [Icons], asked right before the entry is written: it is written where there is none and where the one that is there is this setup's own (an update), and never over one that is
// in the way. The setup says in its log (/LOG) that it left one.
function EntryMayBeWritten: Boolean;
begin
  Result := not EntryIsInTheWay;
  if not Result then
    Log('The Start menu entry ' + EntryName + ' is not shown to belong to this install, and the setup leaves it as it is.');
end;

// The entry goes with the uninstall, but only while it is this setup's: it is read again right now, immediately before it is deleted, and one that is not shown to be this setup's is not touched.
procedure RemoveOwnEntry;
begin
  if IsOurEntry(EntryName) then
    DeleteFile(EntryName);
end;

// Whether the command that is the (Default) value of Key starts the small program of this folder, in quotes as the rows of [Registry] write it, with the letters of the path counted as one and nothing
// that follows the program looked at (the folder or the address). No value, and a command that starts anything else (another program, another install of Cursio's), is not shown to be this setup's.
function CommandIsOurs(Key: String): Boolean;
var
  Command, Ours: String;
begin
  Result := False;
  if RegQueryStringValue(HKEY_CURRENT_USER, Key, '', Command) then
  begin
    Ours := '"' + ExpandConstant('{app}\cursio-launch.exe') + '"';
    Result := CompareText(Copy(Trim(Command), 1, Length(Ours)), Ours) = 0;
  end;
end;

// The Check of the rows of one registration, asked right before each is written: yes where no command stands at Command yet (nothing of that name is registered) and where the command is this setup's
// own (an update, or the same setup run again, which has written it as the first row), no where it is anything else: that registration is somebody's, and the setup leaves all of it as it is and says
// so in its log (/LOG).
function RegistrationMayBeWritten(Command, What: String): Boolean;
var
  Old: String;
begin
  Result := True;
  if RegQueryStringValue(HKEY_CURRENT_USER, Command, '', Old) then
    Result := CommandIsOurs(Command);
  if not Result then
    Log('The ' + What + ' registered at HKCU\' + Command + ' is not shown to belong to this install, and the setup leaves it as it is.');
end;

function FolderMenuMayBeWritten: Boolean;
begin
  Result := RegistrationMayBeWritten('Software\Classes\Directory\shell\Cursio\command', 'folder menu entry');
end;

function BackgroundMenuMayBeWritten: Boolean;
begin
  Result := RegistrationMayBeWritten('Software\Classes\Directory\Background\shell\Cursio\command', 'folder background menu entry');
end;

function AddressMayBeWritten: Boolean;
begin
  Result := RegistrationMayBeWritten('Software\Classes\cursio\shell\open\command', 'address cursio://');
end;

// The entry of the menu of a folder (Place is Directory or Directory\Background) goes with the uninstall while its command is this setup's, read again right now: the values that the rows write, and
// each key that has nothing left in it. A value or a key that somebody added under it stays, and so does the key with it.
procedure RemoveFolderMenu(Place: String);
var
  Key: String;
begin
  Key := 'Software\Classes\' + Place + '\shell\Cursio';
  if CommandIsOurs(Key + '\command') then
  begin
    RegDeleteValue(HKEY_CURRENT_USER, Key + '\command', '');
    RegDeleteKeyIfEmpty(HKEY_CURRENT_USER, Key + '\command');
    RegDeleteValue(HKEY_CURRENT_USER, Key, '');
    RegDeleteValue(HKEY_CURRENT_USER, Key, 'Icon');
    RegDeleteKeyIfEmpty(HKEY_CURRENT_USER, Key);
  end;
end;

// The address `cursio://` the same way: only while its command is this setup's, and only what the rows write.
procedure RemoveAddress;
var
  Key: String;
begin
  Key := 'Software\Classes\cursio';
  if CommandIsOurs(Key + '\shell\open\command') then
  begin
    RegDeleteValue(HKEY_CURRENT_USER, Key + '\shell\open\command', '');
    RegDeleteKeyIfEmpty(HKEY_CURRENT_USER, Key + '\shell\open\command');
    RegDeleteKeyIfEmpty(HKEY_CURRENT_USER, Key + '\shell\open');
    RegDeleteKeyIfEmpty(HKEY_CURRENT_USER, Key + '\shell');
    RegDeleteValue(HKEY_CURRENT_USER, Key + '\DefaultIcon', '');
    RegDeleteKeyIfEmpty(HKEY_CURRENT_USER, Key + '\DefaultIcon');
    RegDeleteValue(HKEY_CURRENT_USER, Key, '');
    RegDeleteValue(HKEY_CURRENT_USER, Key, 'URL Protocol');
    RegDeleteKeyIfEmpty(HKEY_CURRENT_USER, Key);
  end;
end;

procedure RemoveOwnRegistrations;
begin
  RemoveFolderMenu('Directory');
  RemoveFolderMenu('Directory\Background');
  RemoveAddress;
end;

// Whether a name is one that a build's folder has when Cursio's window makes it (as src\remote_update.rs reads one): letters, digits and . _ + -, no more than 40, not beginning with a dot or a hyphen.
// A name with a space in it, or any other letter, is never one.
function IsBuildName(Name: String): Boolean;
var
  Place: Integer;
begin
  Result := (Name <> '') and (Length(Name) <= 40);
  Place := 1;
  while Result and (Place <= Length(Name)) do
  begin
    if Pos(Copy(Name, Place, 1), 'abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789._+-') = 0 then
      Result := False;
    Place := Place + 1;
  end;
  if (Copy(Name, 1, 1) = '.') or (Copy(Name, 1, 1) = '-') then
    Result := False;
end;

// Whether Folder\Name is a folder that the window made when it updated and Setup did not: a build (a build's name, and its program in it) or the folder of a try that stopped (.stage- and a build's name, with the program in it).
// A file, and a folder of any other name or without the program, is not.
function IsLeftBuild(Folder, Name: String): Boolean;
begin
  Result := False;
  if DirExists(Folder + '\' + Name) then
  begin
    if IsBuildName(Name) then
      Result := FileExists(Folder + '\' + Name + '\cursio.exe');
    if CompareText(Copy(Name, 1, 7), '.stage-') = 0 then
      Result := IsBuildName(Copy(Name, 8, Length(Name))) and FileExists(Folder + '\' + Name + '\cursio.exe');
  end;
end;

// Whether the file at Path is a pointer as win_install writes one: its first line is the name of a build.
function IsPointer(Path: String): Boolean;
var
  Lines: TArrayOfString;
begin
  Result := False;
  if LoadStringsFromFile(Path, Lines) then
    if GetArrayLength(Lines) > 0 then
      Result := IsBuildName(Trim(Lines[0]));
end;

// What Cursio put in the folder of the setup by itself and no list of files has: the builds that the window put there when it updated, the folders of its tries that stopped, and the pointer `previous`,
// which KeepPrevious writes by code. Each is named exactly and looked at before it goes (IsLeftBuild, IsPointer), one at a time: DelTree is given the folder of one build and never a pattern, and never
// this folder itself. What else is there, a file or a folder of the person's own whatever its name, stays, and so does the folder with it, which Windows does not remove while anything is in it.
// The names are gathered first and taken afterwards, for a search is not to see a folder go that it is walking.
procedure RemoveLeftBuilds(Folder: String);
var
  Entry: TFindRec;
  Gathered, Rest, Name: String;
  Cut: Integer;
  More: Boolean;
begin
  if Length(Folder) <= 3 then
    exit;
  Gathered := '';
  if FindFirst(Folder + '\*', Entry) then
  begin
    More := True;
    while More do
    begin
      Name := Entry.Name;
      if IsLeftBuild(Folder, Name) then
        Gathered := Gathered + Name + ';';
      More := FindNext(Entry);
    end;
    FindClose(Entry);
  end;
  Rest := Gathered;
  while Rest <> '' do
  begin
    Cut := Pos(';', Rest);
    Name := Copy(Rest, 1, Cut - 1);
    Rest := Copy(Rest, Cut + 1, Length(Rest));
    if IsLeftBuild(Folder, Name) then
      DelTree(Folder + '\' + Name, True, True, True);
  end;
  if IsPointer(Folder + '\previous') then
    DeleteFile(Folder + '\previous');
end;

// Asked before the uninstaller does anything, and always: an entry of the Start menu that is there and is not shown to be this setup's (another install's, one with arguments that somebody added, one that
// leads nowhere, one that Windows cannot read) is a reason to stop, with nothing changed, until the person has moved it out of the way. The log of this folder may hold a record that takes the entry by its
// name whoever wrote the file that stands there (a setup of an earlier script adds one, also over a log that had none), and nothing here can read a log, take a record out of it or tell what it holds.
function InitializeUninstall(): Boolean;
begin
  Result := True;
  if EntryIsInTheWay then
  begin
    Log('The uninstaller stops: the Start menu entry ' + EntryName + ' is not shown to belong to this install, and a log of this install may take it away by its name.');
    SuppressibleMsgBox('Cursio was not removed, and nothing was changed.' + #13#10 + #13#10 +
      'The Start menu has a shortcut called Cursio that is not the one that this installation made (it leads elsewhere, has arguments added, or Windows cannot read it), and the uninstaller might delete it. ' +
      'Move or rename ' + EntryName + ', then run the uninstaller again. The shortcut can be put back afterwards.', mbError, MB_OK, IDOK);
    Result := False;
  end;
end;

// Git for Windows is a hard need (Worktrees and Changes run git): it is on the PATH, or it left its folder in the registry.
function GitIsHere: Boolean;
var
  Where: String;
begin
  Result := FileSearch('git.exe', GetEnv('PATH')) <> '';
  if not Result then
    Result := RegQueryStringValue(HKEY_LOCAL_MACHINE, 'SOFTWARE\GitForWindows', 'InstallPath', Where)
      or RegQueryStringValue(HKEY_CURRENT_USER, 'SOFTWARE\GitForWindows', 'InstallPath', Where);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
  begin
    if WizardIsTaskSelected('path') then
      AddToUserPath(ExpandConstant('{app}'));
    if not GitIsHere then
      SuppressibleMsgBox('Cursio needs Git for Windows for its Worktrees and its Changes, and it is not installed on this PC.' + #13#10 + #13#10 +
        'Get it at https://git-scm.com/download/win and install it with its default choices.', mbInformation, MB_OK, IDOK);
  end;
end;

// CommitCurrent renames an unlogged stage. Check the exact package bytes
// while the build is still present. Only the default tree owns updater builds.
procedure RemoveOwnCurrent(Folder: String);
var
  Path: String;
  Contents: AnsiString;
  Lines: TArrayOfString;
begin
  Path := Folder + '\current';
  if not LoadStringFromFile(Path, Contents) then
    exit;
  if not LoadStringsFromFile(Path, Lines) then
    exit;
  if GetArrayLength(Lines) <> 1 then
    exit;
  if Contents <> Lines[0] + #13#10 then
    exit;
  if Lines[0] <> '{#Version}' then
    if CompareText(Folder, Plain(ExpandConstant('{localappdata}\Programs\Cursio'))) <> 0 then
      exit;
  if not IsBuildName(Lines[0]) then
    exit;
  if FileExists(Folder + '\' + Lines[0] + '\cursio.exe') then
    DeleteFile(Path);
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
  begin
    RemoveOwnEntry;
    RemoveOwnRegistrations;
    RemoveOwnCurrent(Plain(ExpandConstant('{app}')));
  end;
  if CurUninstallStep = usPostUninstall then
  begin
    RemoveFromUserPath(ExpandConstant('{app}'));
    RemoveLoginItem;
    // The builds that Cursio put there itself when it updated and the pointer `previous` are not among what Setup installed: they go, one at a
    // time and after a look at each (RemoveLeftBuilds), but only from the folder that this setup chooses for itself (DefaultDirName), and not
    // from one that it was told with /DIR: a folder of that name somewhere else may be a person's own, with their work in it, and then the
    // uninstaller takes only the files that Setup put there. Nothing else in the folder is taken, and the folder is not either: it is the
    // uninstaller that removes what it made, when nothing is left in it.
    if CompareText(Plain(ExpandConstant('{app}')), Plain(ExpandConstant('{localappdata}\Programs\Cursio'))) = 0 then
      RemoveLeftBuilds(Plain(ExpandConstant('{app}')));
  end;
end;
