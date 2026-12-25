<#
.SYNOPSIS
Writes down, and compares, what a setup program may change and what it must leave alone, on a computer that may be changed (release\windows\SETUP_TEST.md). It only reads.

.DESCRIPTION
Two uses, and the second needs no more than two files:

  check_install.ps1 -Snapshot FILE [-Keep FOLDER[,FOLDER...]] [-Install FOLDER] [-Registry] [-Force]
  check_install.ps1 -Compare BEFORE,AFTER

A snapshot is a text file of lines, each `KIND|WHERE|...`, sorted:

  keep     every file of each -Keep folder (a project, the settings, a copy that was unpacked from the zip, a folder that is named Cursio) with its size and its sha-256, and every
           folder in it: what the setup program and its uninstaller must never change. A link is written down as a link and is not followed.
  install  the same for the folder that the setup program installs into (-Install), which is what it may add, replace and take away.
  reg      with -Registry: the keys and values that cursio.iss writes (read, never written; the value Path of the Environment key whole, as it is written and of the kind it is, the names
           of the other values of that key and of the Run key and no more), the entry of Apps, and the names of what the machine's Uninstall keys hold, which a setup of one person
           must not change.
  menu     Cursio entries in the personal and shared Start menus. For files the size and sha-256 cover the shortcut itself, without opening its target.

A compare lists each line that is in one snapshot and not in the other (`-` the first only, `+` the second only). The code is 0 when there is none, 2 when a line of `keep` differs (something of
a person's own was changed, taken away or added: say so in the report), and 1 when only the others differ, which is what an install or an uninstall is expected to do.

Nothing here writes a file but the snapshot: no key, no value, no folder is made, changed or taken away, and no program of the computer is started. It will not write over a file (-Force
says that it may) and will not write a snapshot in a folder that it is told to keep. It is for Windows PowerShell 5.1 and needs no module.
#>
param(
    [string]$Snapshot = '',
    [string[]]$Keep = @(),
    [string]$Install = '',
    [switch]$Registry,
    [switch]$Force,
    [string[]]$Compare = @()
)

Set-StrictMode -Version 2.0
$ErrorActionPreference = 'Stop'

trap {
    Write-Host $_.Exception.Message
    exit 1
}

function Fail([string]$Words) { throw "check_install.ps1: $Words" }
function Say([string]$Words) { Write-Host "check: $Words" }

# Names that were given as one word with commas in it (`-Keep a,b` through -File) are told apart; a name that is there as it was given is one name.
function Pieces([string[]]$Names) {
    $found = New-Object 'System.Collections.Generic.List[string]'
    foreach ($name in $Names) {
        if (-not $name) { continue }
        if ((Test-Path -LiteralPath $name) -or $name.IndexOf(',') -lt 0) { $found.Add($name) } else { foreach ($piece in $name.Split(',')) { if ($piece) { $found.Add($piece) } } }
    }
    return $found.ToArray()
}

$Utf8 = New-Object Text.UTF8Encoding -ArgumentList $false

if ($Snapshot -and $Compare.Count -gt 0) { Fail 'give -Snapshot or -Compare, not both' }
if (-not $Snapshot -and $Compare.Count -eq 0) { Fail 'give -Snapshot FILE to write a snapshot or -Compare BEFORE,AFTER to compare two (see the top of this file)' }

# ---- compare ----
if ($Compare.Count -gt 0) {
    $Compare = @(Pieces $Compare)
    if ($Compare.Count -ne 2) { Fail '-Compare takes two files: BEFORE,AFTER' }
    foreach ($file in $Compare) { if (-not (Test-Path -LiteralPath $file -PathType Leaf)) { Fail "$file is not a file" } }
    $before = New-Object 'System.Collections.Generic.HashSet[string]' -ArgumentList ([StringComparer]::Ordinal)
    $after = New-Object 'System.Collections.Generic.HashSet[string]' -ArgumentList ([StringComparer]::Ordinal)
    foreach ($line in [IO.File]::ReadAllLines($Compare[0], $Utf8)) { if ($line -and -not $line.StartsWith('#')) { [void]$before.Add($line) } }
    foreach ($line in [IO.File]::ReadAllLines($Compare[1], $Utf8)) { if ($line -and -not $line.StartsWith('#')) { [void]$after.Add($line) } }
    $differences = New-Object 'System.Collections.Generic.List[string]'
    $counts = @{}
    foreach ($line in $before) { if (-not $after.Contains($line)) { $differences.Add("- $line"); $kind = $line.Split('|')[0]; $counts[$kind] = 1 + [int]$counts[$kind] } }
    foreach ($line in $after) { if (-not $before.Contains($line)) { $differences.Add("+ $line"); $kind = $line.Split('|')[0]; $counts[$kind] = 1 + [int]$counts[$kind] } }
    $sorted = @($differences | Sort-Object { $_.Substring(2) }, { $_.Substring(0, 1) })
    foreach ($kind in 'keep', 'install', 'reg', 'menu') {
        $count = [int]$counts[$kind]
        Say "${kind}: $(if ($count) { "$count lines differ" } else { 'no difference' })"
    }
    foreach ($line in $sorted | Select-Object -First 300) { Write-Host "  $line" }
    if ($sorted.Count -gt 300) { Say "... and $($sorted.Count - 300) more" }
    if ([int]$counts['keep'] -gt 0) { Say 'KEEP DIFFERS: something that must be left alone was added, changed or taken away'; exit 2 }
    if ($sorted.Count -gt 0) { Say 'only install, registry and menu lines differ: read them against what the setup program or its uninstaller is expected to do'; exit 1 }
    Say 'the two snapshots are the same'
    exit 0
}

# ---- snapshot ----
function Plain([string]$Path) {
    $full = [IO.Path]::GetFullPath($Path)
    if ($full.Length -gt 3) { $full = $full.TrimEnd('\') }
    # A junction above a root bypasses the check in Add-Tree. It could also put the note in a folder that must be left alone.
    $parts = New-Object 'System.Collections.Generic.Stack[string]'
    for ($part = $full; $part; $part = [IO.Path]::GetDirectoryName($part)) { $parts.Push($part) }
    while ($parts.Count -gt 0) {
        $part = $parts.Pop()
        try { $attributes = [IO.File]::GetAttributes($part) }
        catch [IO.FileNotFoundException] { break }
        catch [IO.DirectoryNotFoundException] { break }
        if (($attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) { Fail "a link is in the path: $part" }
    }
    return $full
}
$Lines = New-Object 'System.Collections.Generic.List[string]'
function Clean([string]$Text) { return ($Text -replace "`r", '\r') -replace "`n", '\n' -replace '\|', '\|' }

function Add-Tree([string]$Kind, [string]$Folder) {
    $top = Plain $Folder
    if (-not (Test-Path -LiteralPath $top -PathType Container)) { $script:Lines.Add("$Kind|$top|MISSING"); return }
    $script:Lines.Add("$Kind|$top|PRESENT")
    $pending = New-Object 'System.Collections.Generic.Stack[string]'
    $pending.Push($top)
    while ($pending.Count -gt 0) {
        $here = $pending.Pop()
        foreach ($item in Get-ChildItem -LiteralPath $here -Force) {
            $relative = $item.FullName.Substring($top.Length).TrimStart('\')
            if (($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) { $script:Lines.Add("$Kind|$top|link|$(Clean $relative)"); continue }
            if ($item.PSIsContainer) { $script:Lines.Add("$Kind|$top|dir|$(Clean $relative)"); $pending.Push($item.FullName); continue }
            $hash = (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
            $script:Lines.Add("$Kind|$top|file|$(Clean $relative)|$($item.Length)|$hash")
        }
    }
}

# A value as one piece of text: its kind, and what it holds as it is written (a name with %VARIABLES% in it is not expanded).
function Show-Value($Key, [string]$Name) {
    $kind = $Key.GetValueKind($Name)
    $value = $Key.GetValue($Name, $null, [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
    if ($value -is [byte[]]) { $shown = ([BitConverter]::ToString($value)) }
    elseif ($value -is [string[]]) { $shown = ($value -join ';;') }
    else { $shown = "$value" }
    return "$kind|$(Clean $shown)"
}

function Add-Key([string]$Hive, [string]$Path, [string]$Only = '') {
    $root = if ($Hive -eq 'HKCU') { [Microsoft.Win32.Registry]::CurrentUser } else { [Microsoft.Win32.Registry]::LocalMachine }
    $key = $root.OpenSubKey($Path)
    if (-not $key) { $script:Lines.Add("reg|$Hive\$Path|MISSING"); return }
    try {
        $script:Lines.Add("reg|$Hive\$Path|KEY")
        foreach ($name in $key.GetValueNames()) {
            if ($Only -and $name -ne $Only) { $script:Lines.Add("reg|$Hive\$Path|name|$(Clean $name)"); continue }
            $script:Lines.Add("reg|$Hive\$Path|value|$(Clean $name)|$(Show-Value $key $name)")
        }
    } finally { $key.Dispose() }
}

function Add-SubkeyNames([string]$Hive, [string]$Path) {
    $root = if ($Hive -eq 'HKCU') { [Microsoft.Win32.Registry]::CurrentUser } else { [Microsoft.Win32.Registry]::LocalMachine }
    $key = $root.OpenSubKey($Path)
    if (-not $key) { $script:Lines.Add("reg|$Hive\$Path|MISSING"); return }
    try { foreach ($name in $key.GetSubKeyNames()) { $script:Lines.Add("reg|$Hive\$Path|subkey|$(Clean $name)") } } finally { $key.Dispose() }
}

$SnapshotPath = Plain $Snapshot
if ((Test-Path -LiteralPath $SnapshotPath) -and -not $Force) { Fail "$SnapshotPath is there already, and a snapshot is not written over another (-Force says that it may be)" }
$KeepFolders = @(Pieces $Keep | ForEach-Object { Plain $_ })
foreach ($folder in $KeepFolders) {
    if ($SnapshotPath -ieq $folder -or $SnapshotPath.StartsWith($folder.TrimEnd('\') + '\', [StringComparison]::OrdinalIgnoreCase)) { Fail "the snapshot $SnapshotPath would be written in $folder, which is to be left as it is: write it somewhere else" }
}
if ($Install) {
    $installTop = Plain $Install
    if ($SnapshotPath -ieq $installTop -or $SnapshotPath.StartsWith($installTop.TrimEnd('\') + '\', [StringComparison]::OrdinalIgnoreCase)) { Fail "the snapshot $SnapshotPath would be written in $installTop, which the setup program takes away: write it somewhere else" }
}

foreach ($folder in $KeepFolders) { Add-Tree 'keep' $folder }
if ($Install) { Add-Tree 'install' $Install }

if ($Registry) {
    # What cursio.iss writes, and the places that a person's own settings live in: read, never written.
    Add-Key 'HKCU' 'Environment' 'Path'
    Add-Key 'HKCU' 'Software\Microsoft\Windows\CurrentVersion\Run' 'Cursio'
    Add-Key 'HKCU' 'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run' 'Cursio'
    foreach ($path in 'Software\Classes\Directory\shell\Cursio', 'Software\Classes\Directory\shell\Cursio\command',
        'Software\Classes\Directory\Background\shell\Cursio', 'Software\Classes\Directory\Background\shell\Cursio\command',
        'Software\Classes\cursio', 'Software\Classes\cursio\DefaultIcon', 'Software\Classes\cursio\shell\open\command',
        'Software\Microsoft\Windows\CurrentVersion\Uninstall\{52C0A613-508A-4074-BB6B-63C805466A00}_is1') {
        Add-Key 'HKCU' $path
    }
    # A setup of one person writes nothing of the machine: its keys are only counted by name.
    Add-SubkeyNames 'HKLM' 'SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall'
    Add-SubkeyNames 'HKLM' 'SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall'
    foreach ($path in 'SOFTWARE\Classes\cursio', 'SOFTWARE\Classes\Directory\shell\Cursio', 'SOFTWARE\Classes\Directory\Background\shell\Cursio') { Add-Key 'HKLM' $path }
}

# The Start menu of this person, and of everybody.
foreach ($place in @(@('mine', $env:APPDATA), @('everybody', $env:ProgramData))) {
    if (-not $place[1]) { continue }
    $menu = Join-Path $place[1] 'Microsoft\Windows\Start Menu\Programs'
    if (-not (Test-Path -LiteralPath $menu -PathType Container)) { $Lines.Add("menu|$($place[0])|no Start menu folder"); continue }
    $found = @(Get-ChildItem -LiteralPath $menu -Force | Where-Object { $_.Name -like 'Cursio*' })
    if ($found.Count -eq 0) { $Lines.Add("menu|$($place[0])|no entry of Cursio") }
    foreach ($entry in $found) {
        $prefix = "menu|$($place[0])|entry|$(Clean $entry.Name)|"
        if (($entry.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) { $Lines.Add($prefix + 'link'); continue }
        if ($entry.PSIsContainer) { $Lines.Add($prefix + 'folder'); continue }
        # A different target or different arguments can take the same number of bytes.
        $hash = (Get-FileHash -LiteralPath $entry.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
        $Lines.Add("$prefix$($entry.Length)|$hash")
    }
}

$Sorted = $Lines.ToArray()
[Array]::Sort($Sorted, [StringComparer]::Ordinal)
$header = @("# snapshot of $env:COMPUTERNAME, written by check_install.ps1; lines that start with # are not compared")
[IO.File]::WriteAllLines($SnapshotPath, [string[]]($header + $Sorted), $Utf8)
Say "wrote ${SnapshotPath}: $(@($Sorted | Where-Object { $_ -like 'keep|*' }).Count) lines of keep, $(@($Sorted | Where-Object { $_ -like 'install|*' }).Count) of install, $(@($Sorted | Where-Object { $_ -like 'reg|*' }).Count) of reg, $(@($Sorted | Where-Object { $_ -like 'menu|*' }).Count) of menu"
exit 0
