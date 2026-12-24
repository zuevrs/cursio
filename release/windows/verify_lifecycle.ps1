<#
.SYNOPSIS
Runs the life of the setup program on a DISPOSABLE Windows (install, run again, update, start, remove) and says whether what is not Cursio's came through it. Never run it on a PC that is somebody's own.

.DESCRIPTION
  verify_lifecycle.ps1 -Setup FILE [-Newer FILE] [-Work FOLDER] [-SkipWindow] [-NoCleanup] -ThisPcIsDisposable

It is for a virtual machine with a snapshot to go back to (release\windows\SETUP_TEST.md, section 3a), as the standard account that is to try the setup program. It installs, updates and removes
Cursio for that person and writes their registry, so it refuses to start unless it is told -ThisPcIsDisposable, unless the person is no administrator, and unless nothing of Cursio's is on the PC
yet: the folder Programs\Cursio, the entry of the Start menu, the keys that cursio.iss writes, and the names that this script plants below.

-Setup  the setup program, named as make_setup.ps1 names it: cursio-VERSION-windows-x64-setup.exe.
-Newer  a setup program of a LATER version, for the update over the first. Without it the update is not tried, and the run ends with 3 and not 0.
-Work   a folder that is not there yet, for the log (lifecycle.log). Default: cursio-lifecycle in the folder for temporary files.
-SkipWindow  does not start the window from the entry of the Start menu (a virtual machine with no display adapter may not start it); the step is a SKIP, and the run ends with 3 and not 0.
-NoCleanup   leaves what the script planted, for a look. Without it the planted files, keys and values are taken away again and the Path is put back as it was.

What it plants, by these names and no others, before the first setup: the files my-notes.txt and My Backup\keep.txt in Programs\Cursio; a build that the window might have put there
(0.0.1-extra) and the folder of a try that stopped (.stage-0.0.2), which the uninstaller is to take; a verb of the folder menu with the command of another program under the name that the
setup writes (the background one); an unrelated key, Software\CursioLifecycle; the Run values CursioLifecycleOther and Cursio (the login item of another install); and a Path that is a plain
string with empty pieces: %USERPROFILE%\bin;;C:\Tools; (the Path that was there is kept, and put back at the end).

What it does, and checks after each step that nothing planted changed:
  L1  the setup program, silent, with the task of the PATH off: the files, the keys, the entry of the Start menu, the Path as it was planted; cursio --version through cursio.cmd; the window
      from the entry of the Start menu.
  L2  the same setup program again, with the task of the PATH on: the folder at the end of the Path with the empty pieces as they were, cursio --version in a new terminal (the PATH).
  L3  the later setup program over it (-Newer): the pointer current names the later build, previous the earlier one, and both of them start.
  L4  the uninstaller, silent, waited for through the key that it takes from the list of apps: the files, the keys, the entry and the builds of the window are gone, the Path is the planted text,
      and everything planted that is not Cursio's is there as it was.
Every step that starts a program waits for a bounded time. The log (what was run and each line below) is written to lifecycle.log in -Work.

Lines: PASS: name, FAIL: name -- what was found, SKIP: name -- why. The end is RESULT: PASS, RESULT: FAIL or RESULT: INCOMPLETE, and the code is 0, 1 or 3. A refusal is 2 and changes nothing.
It is for Windows PowerShell 5.1 and needs no module. It reads and writes the registry of the person only, never the machine's.
#>
param(
    [string]$Setup = '',
    [string]$Newer = '',
    [string]$Work = '',
    [switch]$SkipWindow,
    [switch]$NoCleanup,
    [switch]$ThisPcIsDisposable
)

Set-StrictMode -Version 2.0
$ErrorActionPreference = 'Stop'

$Passed = 0
$Failed = 0
$Skipped = 0
$LogPath = ''
$Utf8 = New-Object Text.UTF8Encoding -ArgumentList $false
$AsString = [Microsoft.Win32.RegistryValueKind]::String

function Say([string]$Words) {
    Write-Host $Words
    if ($script:LogPath) { [IO.File]::AppendAllText($script:LogPath, $Words + "`r`n", $script:Utf8) }
}

function Refuse([string]$Words) {
    Say "REFUSED: $Words"
    exit 2
}

function Check([string]$Name, [bool]$Ok, [string]$Detail = '') {
    if ($Ok) { $script:Passed++; Say "PASS: $Name" } else { $script:Failed++; Say "FAIL: $Name -- $Detail" }
}

function Skip([string]$Name, [string]$Why) {
    $script:Skipped++
    Say "SKIP: $Name -- $Why"
}

# ---- the registry of the person: read as it is written (a name with %VARIABLES% in it is not expanded), and written only by exact names ----
function Key-There([string]$Path) {
    $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($Path)
    if (-not $key) { return $false }
    $key.Dispose()
    return $true
}

# The kind and the text of a value, or nothing where the key or the value is not there. The default value of a key has the name ''.
function Read-Reg([string]$Path, [string]$Name) {
    $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($Path)
    if (-not $key) { return $null }
    try {
        if (@($key.GetValueNames()) -notcontains $Name) { return $null }
        $kind = $key.GetValueKind($Name)
        $text = [string]$key.GetValue($Name, $null, [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
        return [pscustomobject]@{ Kind = "$kind"; Text = $text }
    } finally { $key.Dispose() }
}

function Write-Reg([string]$Path, [string]$Name, [string]$Text, [Microsoft.Win32.RegistryValueKind]$Kind) {
    $key = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey($Path)
    try { $key.SetValue($Name, $Text, $Kind) } finally { $key.Dispose() }
}

function Value-Is($Value, [string]$Text) {
    return (($Value -ne $null) -and ($Value.Text -eq $Text))
}

# A value as a line of words for a failure: its text and kind, or that it is not there.
function Describe($Value) {
    if ($Value -eq $null) { return 'it is not there' }
    return "it is '$($Value.Text)' ($($Value.Kind))"
}

# A key with all that is in it (its values with their kinds, and the keys below it) as one piece of text, for comparing a key with itself later.
function Show-Key([string]$Path) {
    $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($Path)
    if (-not $key) { return 'ABSENT' }
    try {
        $lines = New-Object 'System.Collections.Generic.List[string]'
        foreach ($name in $key.GetValueNames()) {
            $kind = $key.GetValueKind($name)
            $text = [string]$key.GetValue($name, $null, [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
            $lines.Add("value|$name|$kind|$text")
        }
        foreach ($name in $key.GetSubKeyNames()) { $lines.Add("key|$name|" + (Show-Key ($Path + '\' + $name))) }
        $sorted = $lines.ToArray()
        [Array]::Sort($sorted, [StringComparer]::Ordinal)
        return ($sorted -join "`n")
    } finally { $key.Dispose() }
}

function Hash-Of([string]$File) {
    if (-not (Test-Path -LiteralPath $File -PathType Leaf)) { return 'MISSING' }
    return (Get-FileHash -LiteralPath $File -Algorithm SHA256).Hash
}

function Version-Of([string]$File) {
    $name = [IO.Path]::GetFileName($File)
    if ($name -match '^cursio-([0-9]+\.[0-9]+\.[0-9]+(?:-[0-9A-Za-z]+(?:\.[0-9A-Za-z]+)*)?)-windows-x64-setup\.exe$') {
        $version = $Matches[1]
        foreach ($part in $version.Split([char[]]'.-')) {
            if ($part -match '^0[0-9]+$') { return '' }
        }
        return $version
    }
    return ''
}

# Compare the version names that make_setup.ps1 accepts. A release follows its
# prereleases, and e.g. alpha.10 follows alpha.9, even in Windows PowerShell 5.
function Test-Upgrades([string]$From, [string]$To) {
    $a = $From.Split([char[]]'.-')
    $b = $To.Split([char[]]'.-')
    for ($i = 0; $i -lt [Math]::Min($a.Length, $b.Length); $i++) {
        $x = $a[$i]
        $y = $b[$i]
        if ($x -ceq $y) { continue }
        $nx = $x -match '^[0-9]+$'
        $ny = $y -match '^[0-9]+$'
        if ($nx -ne $ny) { return $nx }
        if ($nx -and $x.Length -ne $y.Length) { return $x.Length -lt $y.Length }
        return [string]::CompareOrdinal($x, $y) -lt 0
    }
    if ($a.Length -eq 3) { return $false }
    return ($b.Length -eq 3) -or ($a.Length -lt $b.Length)
}

# ---- places and names: the ones of cursio.iss ----
$App = Join-Path $env:LOCALAPPDATA 'Programs\Cursio'
$Entry = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Cursio.lnk'
$UninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{52C0A613-508A-4074-BB6B-63C805466A00}_is1'
$RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run'
$MenuKey = 'Software\Classes\Directory\shell\Cursio'
$BackgroundKey = 'Software\Classes\Directory\Background\shell\Cursio'
$AddressKey = 'Software\Classes\cursio'
$MarkerKey = 'Software\CursioLifecycle'
$PlantedPath = '%USERPROFILE%\bin;;C:\Tools;'
$ForeignCommand = '"C:\Windows\System32\notepad.exe" "%V"'
$OtherTool = '"C:\Other\tool.exe" --background'
$OtherInstall = '"C:\Other\Cursio\cursio-launch.exe"'
$BackgroundLogged = 'registered at HKCU\' + $BackgroundKey + '\command is not shown to belong to this install'
$NotesFile = Join-Path $App 'my-notes.txt'
$BackupFolder = Join-Path $App 'My Backup'
$BackupFile = Join-Path $BackupFolder 'keep.txt'
$DecoyBuild = Join-Path $App '0.0.1-extra'
$DecoyStage = Join-Path $App '.stage-0.0.2'

# ---- refusals: nothing is written before all of them have passed ----
if (-not $ThisPcIsDisposable) {
    Refuse 'this script installs, updates and removes Cursio and writes the registry and the profile of the person who runs it. Run it only on a disposable Windows (a virtual machine with a snapshot to go back to) and say so with -ThisPcIsDisposable.'
}
if (-not $Setup) { Refuse '-Setup FILE is the setup program to start with (cursio-VERSION-windows-x64-setup.exe)' }
$Setup = [IO.Path]::GetFullPath($Setup)
if (-not (Test-Path -LiteralPath $Setup -PathType Leaf)) { Refuse "$Setup is not a file" }
$Version1 = Version-Of $Setup
if (-not $Version1) { Refuse "$Setup is not named as make_setup.ps1 names a setup program: cursio-VERSION-windows-x64-setup.exe" }
$Version2 = ''
if ($Newer) {
    $Newer = [IO.Path]::GetFullPath($Newer)
    if (-not (Test-Path -LiteralPath $Newer -PathType Leaf)) { Refuse "$Newer is not a file" }
    $Version2 = Version-Of $Newer
    if (-not $Version2) { Refuse "$Newer is not named as make_setup.ps1 names a setup program: cursio-VERSION-windows-x64-setup.exe" }
    if (-not (Test-Upgrades $Version1 $Version2)) { Refuse "-Newer ($Version2) must be a later version than -Setup ($Version1)" }
}
$Identity = [Security.Principal.WindowsIdentity]::GetCurrent()
if (([Security.Principal.WindowsPrincipal]$Identity).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    Refuse 'the person is an administrator: the setup program asks for none and has to be tried as the standard account that it is for'
}
$InTheWay = @()
foreach ($path in @($App, $Entry)) { if (Test-Path -LiteralPath $path) { $InTheWay += $path } }
foreach ($path in @($UninstallKey, $MenuKey, $BackgroundKey, $AddressKey, $MarkerKey)) { if (Key-There $path) { $InTheWay += "HKCU\$path" } }
foreach ($name in @('Cursio', 'CursioLifecycleOther')) { if ((Read-Reg $RunKey $name) -ne $null) { $InTheWay += "HKCU\$RunKey ($name)" } }
if ($InTheWay.Count -gt 0) {
    Refuse ('Cursio, or a name that this script plants, is on this PC already: ' + ($InTheWay -join '; ') + '. Go back to the snapshot of a clean Windows and run it there.')
}
if (-not $Work) { $Work = Join-Path $env:TEMP 'cursio-lifecycle' }
$Work = [IO.Path]::GetFullPath($Work)
if (Test-Path -LiteralPath $Work) { Refuse "$Work is there already: a run does not write over the evidence of another (give another -Work)" }
[void](New-Item -ItemType Directory -Path $Work)
$LogPath = Join-Path $Work 'lifecycle.log'

Say "lifecycle: $(Get-Date -Format s) on $env:COMPUTERNAME as $env:USERNAME, Windows $([Environment]::OSVersion.Version)"
Say "lifecycle: setup $Setup, version $Version1, sha256 $(Hash-Of $Setup)"
if ($Newer) { Say "lifecycle: newer $Newer, version $Version2, sha256 $(Hash-Of $Newer)" }

# ---- running programs, every wait bounded ----
function Run-Program([string]$File, [string[]]$Words, [int]$Seconds) {
    Say "run: $File $($Words -join ' ')"
    $process = Start-Process -FilePath $File -ArgumentList $Words -PassThru
    if (-not $process.WaitForExit($Seconds * 1000)) { return -1 }
    return $process.ExitCode
}

function Run-Setup([string]$File, [string]$Log, [bool]$PathTask) {
    $words = @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', ('/LOG="' + $Log + '"'))
    if (-not $PathTask) { $words += '/TASKS="!path"' }
    return (Run-Program $File $words 600)
}

# A line for a terminal, run by cmd.exe with no window. Where it is to see the PATH that the registry holds (a new terminal does), the Path of the machine and of the person are put together as Explorer puts them.
function Run-Terminal([string]$Line, [bool]$RegistryPath) {
    $info = New-Object Diagnostics.ProcessStartInfo
    $info.FileName = Join-Path $env:SystemRoot 'System32\cmd.exe'
    $info.Arguments = '/d /c "' + $Line + '"'
    $info.UseShellExecute = $false
    $info.RedirectStandardOutput = $true
    $info.RedirectStandardError = $true
    $info.CreateNoWindow = $true
    $info.WorkingDirectory = $env:USERPROFILE
    if ($RegistryPath) {
        $joined = [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + [Environment]::GetEnvironmentVariable('Path', 'User')
        $info.EnvironmentVariables['Path'] = [Environment]::ExpandEnvironmentVariables($joined)
    }
    $process = [Diagnostics.Process]::Start($info)
    $out = $process.StandardOutput.ReadToEnd() + $process.StandardError.ReadToEnd()
    if (-not $process.WaitForExit(60000)) { try { $process.Kill() } catch { } ; return [pscustomobject]@{ Code = -1; Said = 'did not end in 60 seconds' } }
    return [pscustomobject]@{ Code = $process.ExitCode; Said = $out.Trim() }
}

# The programs of this install that run: the window, the session server, the programs of the panes. Only a program whose file is in the folder of the install is one of them.
function Get-CursioProcesses {
    $prefix = $App + '\'
    foreach ($process in @(Get-Process -ErrorAction SilentlyContinue)) {
        $path = $null
        try { $path = $process.Path } catch { }
        if ($path -and $path.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase)) { $process }
    }
}

function Stop-Cursio {
    if (Test-Path -LiteralPath (Join-Path $App 'cursio.cmd')) { [void](Run-Terminal ('"' + $App + '\cursio.cmd" --kill-server') $false) }
    foreach ($process in @(Get-CursioProcesses)) { try { [void]$process.CloseMainWindow() } catch { } }
    for ($waited = 0; $waited -lt 10; $waited++) { if (@(Get-CursioProcesses).Count -eq 0) { break }; Start-Sleep -Seconds 1 }
    foreach ($process in @(Get-CursioProcesses)) { try { $process.Kill() } catch { } }
}

# ---- what is looked at ----
function Check-Foreign([string]$When) {
    Check "${When}: my-notes.txt is as it was" ((Hash-Of $NotesFile) -eq $script:NotesHash) 'the file of the person is changed or gone'
    Check "${When}: My Backup\keep.txt is as it was" ((Hash-Of $BackupFile) -eq $script:BackupHash) 'the file of the person is changed or gone'
    $now = Show-Key $BackgroundKey
    Check "${When}: the verb of another program, with its command, is as planted" ($now -eq $script:BackgroundShown) $now
    $now = Show-Key $MarkerKey
    Check "${When}: the key that is nobody's of Cursio is as planted" ($now -eq $script:MarkerShown) $now
    Check "${When}: the login item of another program is as planted" (Value-Is (Read-Reg $RunKey 'CursioLifecycleOther') $OtherTool) 'changed or gone'
    Check "${When}: the login item of another install is as planted" (Value-Is (Read-Reg $RunKey 'Cursio') $OtherInstall) 'changed or gone'
}

function Check-Installed([string]$When, [string]$Version) {
    foreach ($name in @('cursio-launch.exe', 'cursio.cmd', 'current', 'unins000.exe')) {
        Check "${When}: $name is in the folder of the install" (Test-Path -LiteralPath (Join-Path $App $name) -PathType Leaf) 'not there'
    }
    Check "${When}: the build $Version has its program" (Test-Path -LiteralPath (Join-Path $App "$Version\cursio.exe") -PathType Leaf) 'not there'
    $pointer = ''
    if (Test-Path -LiteralPath (Join-Path $App 'current') -PathType Leaf) { $pointer = (Get-Content -LiteralPath (Join-Path $App 'current') -TotalCount 1) }
    Check "${When}: current names $Version" ($pointer -eq $Version) "it says '$pointer'"
    Check "${When}: the list of apps has the install" (Key-There $UninstallKey) 'no key'
    $launcher = '"' + $App + '\cursio-launch.exe"'
    Check "${When}: the folder menu runs the launcher of this install on the folder" (Value-Is (Read-Reg ($MenuKey + '\command') '') ($launcher + ' "%1\."')) (Show-Key $MenuKey)
    Check "${When}: the folder menu has its words" (Value-Is (Read-Reg $MenuKey '') 'Open in Cursio') (Show-Key $MenuKey)
    Check "${When}: the address cursio:// runs the launcher of this install with the whole link" (Value-Is (Read-Reg ($AddressKey + '\shell\open\command') '') ($launcher + ' "%1"')) (Show-Key $AddressKey)
    Check "${When}: the address is marked as an address" ((Read-Reg $AddressKey 'URL Protocol') -ne $null) (Show-Key $AddressKey)
    Check "${When}: the verb of another program has no label or icon of the setup's added" (-not ((Read-Reg $BackgroundKey '') -ne $null) -and -not ((Read-Reg $BackgroundKey 'Icon') -ne $null)) (Show-Key $BackgroundKey)
    $leads = ''
    if (Test-Path -LiteralPath $Entry -PathType Leaf) { $leads = (New-Object -ComObject WScript.Shell).CreateShortcut($Entry).TargetPath }
    Check "${When}: the entry of the Start menu leads to the launcher of this install" ($leads -eq (Join-Path $App 'cursio-launch.exe')) "it leads to '$leads'"
}

function Test-TerminalVersion($Ran, [string]$Version) {
    return ($Ran.Code -eq 0) -and [string]::Equals($Ran.Said, "cursio $Version", [StringComparison]::Ordinal)
}

function Check-Terminal([string]$When, [string]$Version, [bool]$ThroughPath) {
    $line = '"' + $App + '\cursio.cmd" --version'
    if ($ThroughPath) { $line = 'cursio --version' }
    $ran = Run-Terminal $line $ThroughPath
    Check "${When}: a terminal says cursio $Version" (Test-TerminalVersion $ran $Version) "ended with $($ran.Code) and said '$($ran.Said)'"
}

# A server, a launcher and a previous window are not evidence of a new window of the expected build.
function Test-NewWindow($Process, [string]$Expected, [int[]]$Before) {
    try {
        if ($Before -contains $Process.Id -or $Process.HasExited) { return $false }
        if (-not [string]::Equals($Process.Path, $Expected, [StringComparison]::OrdinalIgnoreCase)) { return $false }
        return [IntPtr]$Process.MainWindowHandle -ne [IntPtr]::Zero
    } catch { return $false }
}

function Check-Window([string]$When, [string]$Version) {
    if ($SkipWindow) { Skip "${When}: the window starts from the entry of the Start menu" 'asked with -SkipWindow'; return }
    $expected = Join-Path $App "$Version\cursio.exe"
    $before = @(Get-CursioProcesses | ForEach-Object { $_.Id })
    Start-Process -FilePath $Entry
    $up = @()
    for ($waited = 0; $waited -lt 40; $waited++) {
        Start-Sleep -Seconds 1
        $up = @(Get-CursioProcesses | Where-Object { Test-NewWindow $_ $expected $before })
        if ($up.Count -gt 0) { break }
    }
    Check "${When}: the Start menu opens a new window of $Version" ($up.Count -gt 0) "no new window of $expected appeared in 40 seconds"
    Stop-Cursio
}

# ---- what is planted: by exact names, and nowhere else ----
$PathBefore = Read-Reg 'Environment' 'Path'

function Plant {
    [void](New-Item -ItemType Directory -Force -Path $BackupFolder, $DecoyBuild, $DecoyStage)
    [IO.File]::WriteAllText($NotesFile, 'my notes', $Utf8)
    [IO.File]::WriteAllText($BackupFile, 'my backup', $Utf8)
    [IO.File]::WriteAllText((Join-Path $DecoyBuild 'cursio.exe'), 'a build that the window put there', $Utf8)
    [IO.File]::WriteAllText((Join-Path $DecoyBuild '.kept'), '0', $Utf8)
    [IO.File]::WriteAllText((Join-Path $DecoyStage 'cursio.exe'), 'a try that stopped', $Utf8)
    Write-Reg ($BackgroundKey + '\command') '' $ForeignCommand $AsString
    Write-Reg $MarkerKey 'Keep' '1' $AsString
    Write-Reg ($MarkerKey + '\Child') 'Keep' '2' $AsString
    Write-Reg $RunKey 'CursioLifecycleOther' $OtherTool $AsString
    Write-Reg $RunKey 'Cursio' $OtherInstall $AsString
    Write-Reg 'Environment' 'Path' $PlantedPath $AsString
}

# Only what Plant made, and only where it is still what Plant made: a file or a key that is not there any more is not looked for, and a value that somebody changed is left and said.
function Clean-Up {
    foreach ($file in @($NotesFile, $BackupFile)) { if (Test-Path -LiteralPath $file -PathType Leaf) { Remove-Item -LiteralPath $file } }
    foreach ($folder in @($DecoyBuild, $DecoyStage, $BackupFolder)) { if (Test-Path -LiteralPath $folder) { Remove-Item -LiteralPath $folder -Recurse } }
    if ((Test-Path -LiteralPath $App) -and (@(Get-ChildItem -LiteralPath $App -Force).Count -eq 0)) { [IO.Directory]::Delete($App) }
    foreach ($path in @($BackgroundKey, $MarkerKey)) { [Microsoft.Win32.Registry]::CurrentUser.DeleteSubKeyTree($path, $false) }
    $run = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($RunKey, $true)
    if ($run) {
        try {
            if (Value-Is (Read-Reg $RunKey 'CursioLifecycleOther') $OtherTool) { $run.DeleteValue('CursioLifecycleOther', $false) }
            if (Value-Is (Read-Reg $RunKey 'Cursio') $OtherInstall) { $run.DeleteValue('Cursio', $false) }
        } finally { $run.Dispose() }
    }
    $environment = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment', $true)
    try {
        if ($PathBefore -eq $null) { $environment.DeleteValue('Path', $false) }
        else { $environment.SetValue('Path', $PathBefore.Text, [Enum]::Parse([Microsoft.Win32.RegistryValueKind], $PathBefore.Kind)) }
    } finally { $environment.Dispose() }
    if (Test-Path -LiteralPath $App) { Say "cleanup: $App is still there, and is not this script's to take away: go back to the snapshot" }
    if (Key-There $UninstallKey) { Say "cleanup: the install is still in the list of apps, and is not this script's to take away: go back to the snapshot" }
}

try {
    Plant
    $NotesHash = Hash-Of $NotesFile
    $BackupHash = Hash-Of $BackupFile
    $BackgroundShown = Show-Key $BackgroundKey
    $MarkerShown = Show-Key $MarkerKey
    Say "planted: $NotesFile, $BackupFile, $DecoyBuild, $DecoyStage, HKCU\$BackgroundKey, HKCU\$MarkerKey, two values of HKCU\$RunKey, and a Path of '$PlantedPath' (a Path that was there is kept: $($PathBefore -ne $null))"

    # L1: the setup program, silent, with the task of the PATH off.
    $Log1 = Join-Path $Work 'setup-1.log'
    $code = Run-Setup $Setup $Log1 $false
    Check 'L1: the setup program ends with 0' ($code -eq 0) "it ended with $code"
    Check-Installed 'L1' $Version1
    Check-Foreign 'L1'
    $path = Read-Reg 'Environment' 'Path'
    Check 'L1: the Path is the planted one, as a plain string' (($path -ne $null) -and ($path.Text -eq $PlantedPath) -and ($path.Kind -eq 'String')) (Describe $path)
    Check 'L1: the log of the setup says that it left the verb of another program as it was' ((Test-Path -LiteralPath $Log1) -and (@(Select-String -LiteralPath $Log1 -SimpleMatch $BackgroundLogged).Count -gt 0)) 'no such line in setup-1.log'
    Check-Terminal 'L1' $Version1 $false
    Check-Window 'L1' $Version1

    # L2: the same setup program again, with the task of the PATH on.
    $code = Run-Setup $Setup (Join-Path $Work 'setup-2.log') $true
    Check 'L2: the setup program run again ends with 0' ($code -eq 0) "it ended with $code"
    Check-Installed 'L2' $Version1
    Check-Foreign 'L2'
    $path = Read-Reg 'Environment' 'Path'
    Check 'L2: the folder is at the end of the Path, once, and the empty pieces before it are as they were' (($path -ne $null) -and ($path.Text -eq ($PlantedPath + $App + ';'))) (Describe $path)
    Check-Terminal 'L2' $Version1 $true
    Check-Window 'L2' $Version1

    # L3: the later setup program over it.
    if ($Newer) {
        $code = Run-Setup $Newer (Join-Path $Work 'setup-3.log') $true
        Check 'L3: the later setup program ends with 0' ($code -eq 0) "it ended with $code"
        Check-Installed 'L3' $Version2
        Check-Foreign 'L3'
        $before = ''
        if (Test-Path -LiteralPath (Join-Path $App 'previous') -PathType Leaf) { $before = (Get-Content -LiteralPath (Join-Path $App 'previous') -TotalCount 1) }
        Check "L3: previous names $Version1" ($before -eq $Version1) "it says '$before'"
        Check "L3: the build $Version1 is still there" (Test-Path -LiteralPath (Join-Path $App "$Version1\cursio.exe") -PathType Leaf) 'not there'
        Check-Terminal 'L3' $Version2 $true
        Check-Window 'L3' $Version2
    } else {
        Skip 'L3: the update over the first setup program' 'no -Newer was given'
    }

    # L4: the uninstaller, silent. The first process of Inno Setup's uninstaller hands the work to a copy of itself and ends, so the end is the key that it takes from the list of apps.
    Stop-Cursio
    $uninstaller = Join-Path $App 'unins000.exe'
    Check 'L4: the uninstaller is there' (Test-Path -LiteralPath $uninstaller -PathType Leaf) 'no unins000.exe'
    if (Test-Path -LiteralPath $uninstaller -PathType Leaf) {
        [void](Run-Program $uninstaller @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', ('/LOG="' + (Join-Path $Work 'unins.log') + '"')) 120)
        for ($waited = 0; $waited -lt 180; $waited++) { if (-not (Key-There $UninstallKey)) { break }; Start-Sleep -Seconds 1 }
        Start-Sleep -Seconds 3
        for ($waited = 0; $waited -lt 30; $waited++) { if (-not (Test-Path -LiteralPath $uninstaller)) { break }; Start-Sleep -Seconds 1 }
    }
    Check 'L4: the install is gone from the list of apps' (-not (Key-There $UninstallKey)) 'the key is still there after 180 seconds'
    foreach ($gone in @('cursio-launch.exe', 'cursio.cmd', 'current', 'previous', 'Read me first.txt', 'unins000.exe', 'unins000.dat', $Version1, $Version2, '0.0.1-extra', '.stage-0.0.2')) {
        if ($gone) { Check "L4: $gone is gone from the folder of the install" (-not (Test-Path -LiteralPath (Join-Path $App $gone))) 'still there' }
    }
    $names = @()
    if (Test-Path -LiteralPath $App) { $names = @(Get-ChildItem -LiteralPath $App -Force | ForEach-Object { $_.Name }) }
    Check 'L4: only what is the person''s is left in the folder of the install' (($names.Count -eq 2) -and ($names -contains 'My Backup') -and ($names -contains 'my-notes.txt')) ("it holds: " + ($names -join ', '))
    Check 'L4: the entry of the Start menu is gone' (-not (Test-Path -LiteralPath $Entry)) 'still there'
    Check 'L4: the folder menu is gone' (-not (Key-There $MenuKey)) (Show-Key $MenuKey)
    Check 'L4: the address cursio:// is gone' (-not (Key-There $AddressKey)) (Show-Key $AddressKey)
    Check-Foreign 'L4'
    $path = Read-Reg 'Environment' 'Path'
    Check 'L4: the Path is the planted text again, empty pieces and all' (($path -ne $null) -and ($path.Text -eq $PlantedPath)) (Describe $path)
    if ($path -ne $null) { Say "info: the Path is of the kind $($path.Kind) now (planted as String): a setup that put the folder on it writes it as an expandable string, and the removal does not change the kind back" }
    Check 'L4: no program of the install still runs' (@(Get-CursioProcesses).Count -eq 0) 'a program of the folder runs'
} catch {
    $Failed++
    Say "FAIL: the script stopped: $($_.Exception.Message) ($($_.InvocationInfo.ScriptLineNumber))"
} finally {
    if ($NoCleanup) { Say 'cleanup: not done (-NoCleanup): what the script planted is still there' } else { try { Clean-Up } catch { Say "cleanup stopped: $($_.Exception.Message)" } }
}

Say "checks: $Passed passed, $Failed failed, $Skipped skipped; the log is $LogPath"
if ($Failed -gt 0) { Say 'RESULT: FAIL'; exit 1 }
if ($Skipped -gt 0) { Say 'RESULT: INCOMPLETE (a step was skipped: see the SKIP lines)'; exit 3 }
Say 'RESULT: PASS'
exit 0
