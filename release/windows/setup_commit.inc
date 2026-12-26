// The compiler runs a 32-bit Setup. Both writers use CREATE_NEW with
// FILE_FLAG_DELETE_ON_CLOSE. A cut releases the lock with the process.
var
  WriterHandle: Integer;

function OpenWriter(Path: String; Access, Share, Security, Creation, Flags, Template: Integer): Integer;
  external 'CreateFileW@kernel32.dll stdcall setuponly';
function ReleaseWriter(Handle: Integer): Boolean;
  external 'CloseHandle@kernel32.dll stdcall setuponly';
function ReplacePointer(Source, Target: String; Flags: Integer): Boolean;
  external 'MoveFileExW@kernel32.dll stdcall setuponly';

function PointerStage(Param: String): String;
begin
  Result := '.setup-' + ExtractFileName(ExpandConstant('{tmp}')) + '.new';
end;

function ScratchPath: String;
begin
  Result := ExpandConstant('{app}\') + PointerStage('');
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Root: String;
begin
  Result := '';
  if (WriterHandle <> 0) and (WriterHandle <> -1) then
    ReleaseWriter(WriterHandle);
  WriterHandle := 0;
  Root := ExpandConstant('{app}');
  if Pos(AddBackslash(Uppercase(ExpandConstant('{tmp}'))), AddBackslash(Uppercase(Root))) = 1 then
  begin
    Result := SysErrorMessage(267);
    exit;
  end;
  if not ForceDirectories(Root) then
  begin
    Result := SysErrorMessage(DLLGetLastError);
    exit;
  end;
  WriterHandle := OpenWriter(Root + '\.cursio-install.lock', $40000000, 0, 0, 1, $04000000, 0);
  if WriterHandle = -1 then
    Result := SysErrorMessage(DLLGetLastError)
  else if FileExists(ScratchPath) or DirExists(ScratchPath) then
    Result := SysErrorMessage(80);
end;

procedure DeinitializeSetup;
begin
  if (WriterHandle <> 0) and (WriterHandle <> -1) then
    ReleaseWriter(WriterHandle);
end;

// Never rewrite the running build or the rollback copy on a repeat install.
function BuildMayBeWritten: Boolean;
var
  Lines: TArrayOfString;
begin
  Result := True;
  if not FileExists(ExpandConstant('{app}\{#Version}\cursio.exe')) then
    exit;
  if FileExists(ExpandConstant('{app}\current')) then
    if not LoadStringsFromFile(ExpandConstant('{app}\current'), Lines) then
      RaiseException(SysErrorMessage(DLLGetLastError));
  if GetArrayLength(Lines) > 0 then
    if CompareText(Trim(Lines[0]), '{#Version}') = 0 then
      Result := False;
  if FileExists(ExpandConstant('{app}\previous')) then
  begin
    if not LoadStringsFromFile(ExpandConstant('{app}\previous'), Lines) then
      RaiseException(SysErrorMessage(DLLGetLastError));
    if GetArrayLength(Lines) > 0 then
      if CompareText(Trim(Lines[0]), '{#Version}') = 0 then
        Result := False;
    if GetArrayLength(Lines) > 1 then
      if CompareText(Trim(Lines[1]), '{#Version}') = 0 then
        Result := False;
  end;
end;

// Keep both temporary files on the destination volume even when TEMP is
// on a different drive. The suffix belongs to this instance of Setup.
procedure PublishPointer(Name: String);
begin
  // MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH, no cross-volume copy.
  if not ReplacePointer(ScratchPath, ExpandConstant('{app}\') + Name, 9) then
    RaiseException(SysErrorMessage(DLLGetLastError));
end;

procedure WritePointer(Target, Text: String);
begin
  if FileExists(ScratchPath) or DirExists(ScratchPath) then
    RaiseException(ScratchPath);
  if not SaveStringToFile(ScratchPath, Text, False) then
    RaiseException(SysErrorMessage(DLLGetLastError));
  if not ReplacePointer(ScratchPath, Target, 9) then
    RaiseException(SysErrorMessage(DLLGetLastError));
end;

procedure CommitCurrent;
begin
  if not FileExists(ExpandConstant('{app}\{#Version}\cursio.exe')) then
    RaiseException(ExpandConstant('{app}\{#Version}\cursio.exe'));
  PublishPointer('current');
end;
