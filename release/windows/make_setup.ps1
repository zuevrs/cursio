<#
.SYNOPSIS
Makes the setup program of Cursio for Windows (x64), UNSIGNED, from the stage folder that package.ps1 made, on a computer that has Inno Setup's compiler (ISCC.exe). Optional: the zip needs none of it.

.DESCRIPTION
release\windows\cursio.iss is the script of the setup program, and package.ps1 leaves what it installs in <OutDir>\<version>\stage (the tree that the zip holds). This script is the one
step between them, and it is a step that can be left out: package.ps1 never calls it, never needs the compiler and never reads what this script writes, so the zip is made, and works,
on a computer that has no ISCC.exe. Nothing here installs a tool, fetches a file, runs the setup program, or writes the registry, the PATH or the Start menu. It only reads the stage and
the zip, runs the compiler that it is told about or finds, and writes beside the zip.

In this order, and each step stops the run at its first failure with the words that say what to mend:

  1. The stage is read (nothing is written yet). Its version is the one that `current` names, and it must be the version of Cargo.toml of this tree. It holds exactly what cursio.iss carries and
     nothing else: the folder of the build, cursio.cmd, cursio-launch.exe, `current` and Read me first.txt, and the two lists are held to each other (the [Files] section of cursio.iss is read for it).
     `current` is one line, the version, with the line end of Windows. cursio.cmd and Read me first.txt are the ones of this tree. <version>\cursio.exe and cursio-launch.exe are programs for x64
     (the second of the window subsystem); LICENSE and NOTICES.md are there; no file is a link. The program of the build is asked `--version`, which must be this version, and `--build`, which
     must be the commit of this tree (or -ExpectBuild, for a tree that has no git); a build that says it was made from changes that were not committed is refused without -AllowDirty. When the zip
     is beside the stage, its sum is read and every entry of it must be the file of the stage that has its name, and the stage no more than the zip: one tree, packed twice.
  2. The compiler is found: -Compiler, then the variable CURSIO_ISCC, then ISCC.exe on the PATH, then the folders that Inno Setup 6 installs in. Where there is none the run ends with code 3
     and says what the zip does without it. Nothing is installed or fetched to make up for it. The path, file version and signature of the compiler are shown and go in the record.
  3. (-CheckOnly ends here: nothing is compiled or written, and the code says whether the next step could go: 0 it could, 3 no compiler, 1 the stage is wrong.)
  4. The setup program that an earlier run left (and its sum, record and log) is taken away, so that no file of another run is ever taken for the result of this one. The compiler is run on cursio.iss
     with /DVersion, /DSource and /DOutput, the last a folder that is made new for this run, and its words are kept as the log.
  5. What came out is read: the compiler ended with 0, and the folder holds the setup program of the name that cursio.iss gives (a file of the compiler's own and not of the folder it was
     given) and nothing else, a program for Windows, with the text that Inno Setup writes at the start of the setup data of every setup program it makes ("Inno Setup Setup Data (6.x.y)").
  6. Only then is the file put beside the zip, with its sum (a line that sha256sum -c reads) and a record: what was compiled, by which compiler, and what was NOT done.

GENUINE and SIMULATED. A compile that ends well and writes a file with that text is called GENUINE, on the screen and in the record. One that ends well and writes a file without it was made by a
stand-in for the compiler (the tests of this script use one), and is refused, unless -AllowSimulated says that this is what is wanted: the file is then kept as <name>.SIMULATED, never as <name>.exe, with no
sum, and the record says SIMULATED. The label is a reading of the file and not a proof of the compiler (a stand-in could write the text too): the record also holds the file version and the signature
of the compiler, which a person reads. And whatever the label, the setup program was NOT RUN by this script: that it installs, starts, updates a build already there and removes without loss is
tried on a computer that may be changed (release\windows\SETUP_TEST.md), and until then the setup is a file that was compiled, no more.

The exit code: 0 for a setup program that was made (or kept as SIMULATED, with -AllowSimulated) and for -CheckOnly that finds all ready; 3 where there is no compiler; 1 for every other stop.
It is for Windows PowerShell 5.1 (no module is needed): powershell -NoProfile -ExecutionPolicy Bypass -File release\windows\make_setup.ps1

.PARAMETER OutDir
The folder of package.ps1 that holds the folder of the version, which holds the stage. Default C:\cp\out.

.PARAMETER Stage
The stage folder, if it is not <OutDir>\<version>\stage (a copy that was taken to another computer, for one). The zip, if there is one, is looked for in the folder that holds it.

.PARAMETER Output
The folder that gets the setup program. Default: the folder that holds the stage, which is where package.ps1 writes the zip.

.PARAMETER Compiler
ISCC.exe of Inno Setup 6.3 or newer. Default: see the second step above.

.PARAMETER ExpectBuild
The build that cursio.exe of the stage must say with `--build` (what package.ps1 printed), for a tree that has no git, or that is not the one the stage was made from. Given, git is not asked.

.PARAMETER AllowDirty
Accept a build that was stamped <commit>+<7 digits> (package.ps1 -AllowDirty) and a tree that has changes that were not committed: a setup for a look, never a release.

.PARAMETER AllowSimulated
Keep what a stand-in for the compiler wrote, as <name>.SIMULATED. For the tests of this script.

.PARAMETER CheckOnly
Do the first two steps and nothing else.
#>
[CmdletBinding()]
param(
    [string]$OutDir = 'C:\cp\out',
    [string]$Stage = '',
    [string]$Output = '',
    [string]$Compiler = '',
    [string]$ExpectBuild = '',
    [switch]$AllowDirty,
    [switch]$AllowSimulated,
    [switch]$CheckOnly
)

Set-StrictMode -Version 2.0
$ErrorActionPreference = 'Stop'
$LASTEXITCODE = 0

# A stop is its words on the output, whole (the error stream of a console breaks a line where its window ends), and the code 1.
trap {
    Write-Host $_.Exception.Message
    if ($_.Exception.Message -notmatch '^make_setup\.ps1:') { Write-Host $_.InvocationInfo.PositionMessage }
    exit 1
}

function Fail([string]$Words) { throw "make_setup.ps1: $Words" }
function Say([string]$Words) { Write-Host "setup: $Words" }
function Leave([int]$Code, [string]$Words) { Write-Host "setup: $Words"; exit $Code }

# A program that writes to its error output is not an error of the script (Windows PowerShell 5.1 makes one of each line when the output of
# the script is redirected): its exit code is what says.
function Run([scriptblock]$Block) {
    $keep = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try { & $Block } finally { $ErrorActionPreference = $keep }
}

$Latin1 = [Text.Encoding]::GetEncoding(28591)
$Utf8 = New-Object Text.UTF8Encoding -ArgumentList $false
$Ascii = New-Object Text.ASCIIEncoding
function Sha256([string]$Path) { return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant() }
# A folder as one way of writing it, without the backslash that ends it (a drive keeps its own).
function Plain([string]$Path) {
    $full = [IO.Path]::GetFullPath($Path)
    if ($full.Length -gt 3) { $full = $full.TrimEnd('\') }
    return $full
}
$Problems = New-Object 'System.Collections.Generic.List[string]'
function Problem([string]$Words) { $script:Problems.Add($Words) }

# What Inno Setup writes at the start of the data of every setup program it makes: the text that a setup reads to know its own version. The first place of it in the file, with the version
# that follows it, or nothing.
function Find-Marker([string]$Path, [string]$Text) {
    $stream = [IO.File]::OpenRead($Path)
    try {
        $buffer = New-Object byte[] 1048576
        $carry = ''
        while (($count = $stream.Read($buffer, 0, $buffer.Length)) -gt 0) {
            $chunk = $carry + $Latin1.GetString($buffer, 0, $count)
            $at = $chunk.IndexOf($Text, [StringComparison]::Ordinal)
            if ($at -ge 0) {
                $whole = [regex]::Match($chunk.Substring($at), '^Inno Setup Setup Data \([0-9A-Za-z.\-]+\)')
                if ($whole.Success) { return $whole.Value }
                return $Text
            }
            if ($chunk.Length -ge $Text.Length) { $carry = $chunk.Substring($chunk.Length - ($Text.Length - 1)) } else { $carry = $chunk }
        }
    } finally { $stream.Dispose() }
    return $null
}

$Root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\..'))
if (-not (Test-Path -LiteralPath (Join-Path $Root 'Cargo.toml'))) { Fail "no Cargo.toml in $Root (the script is release\windows\make_setup.ps1 of the repository)" }
$Iss = Join-Path $PSScriptRoot 'cursio.iss'
if (-not (Test-Path -LiteralPath $Iss -PathType Leaf)) { Fail "$Iss is not there: it is the script that the compiler is run on" }

# The version of this tree, from the first `version = "..."` line of Cargo.toml, as package.ps1 reads it.
$line = Select-String -LiteralPath (Join-Path $Root 'Cargo.toml') -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
if (-not $line) { Fail 'no version = "..." line in Cargo.toml' }
$TreeVersion = $line.Matches[0].Groups[1].Value
if ($TreeVersion -notmatch '^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$') { Fail "the version '$TreeVersion' is not x.y.z or x.y.z-pre" }

# ---- 1. The stage ----
$stageGiven = [bool]$Stage
if (-not $Stage) { $Stage = Join-Path (Join-Path $OutDir $TreeVersion) 'stage' }
$Stage = Plain $Stage
if (-not (Test-Path -LiteralPath $Stage -PathType Container)) {
    $has = @()
    if (-not $stageGiven -and (Test-Path -LiteralPath $OutDir -PathType Container)) {
        $has = @(Get-ChildItem -LiteralPath $OutDir -Directory | Where-Object { Test-Path -LiteralPath (Join-Path $_.FullName 'stage') -PathType Container } | ForEach-Object { $_.Name })
    }
    $hint = if ($has.Count -gt 0) { " $OutDir holds the stage of $($has -join ', '), and Cargo.toml of this tree says ${TreeVersion}: use the tree that the stage was made from, or -Stage." } else { '' }
    Fail "$Stage is not a folder: package.ps1 writes the stage to <OutDir>\<version>\stage, and -Stage names another.$hint"
}
# The paths go to the compiler as the words of a command line and into a script that reads {...} as a constant: a quote or a brace in one would be read as something else than a name.
foreach ($mark in '"', '{', '}') {
    if ($Stage.Contains($mark)) { Fail "the stage path $Stage has a $mark in it, which the script of the setup program would read as something else than a name: take the stage to a path without one" }
}

# What a stage holds besides the folder of the build: the four files that cursio.iss names in [Files], by the names that package.ps1 writes them (held to the script below).
$StageNames = @('Read me first.txt', 'cursio.cmd', 'cursio-launch.exe', 'current')

$pointer = Join-Path $Stage 'current'
if (-not (Test-Path -LiteralPath $pointer -PathType Leaf)) { Fail "$Stage has no file named current: it is not the stage that package.ps1 writes" }
$pointerText = $Latin1.GetString([IO.File]::ReadAllBytes($pointer))
$pointerRead = [regex]::Match($pointerText, '^([0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?)\r\n\z')
if (-not $pointerRead.Success) { Fail "current of the stage must be one line, the version and a line end of Windows (package.ps1 writes it so, and win_install reads it so), and it is: $($pointerText.Trim())" }
$Version = $pointerRead.Groups[1].Value
if ($Version -ne $TreeVersion) { Fail "the stage is of version $Version and Cargo.toml of this tree says ${TreeVersion}: cursio.iss of this tree is for the stage that package.ps1 made from it, so run this script from the tree that the stage was made from" }
$SetupName = "cursio-$Version-windows-x64-setup.exe"
$ZipName = "cursio-$Version-windows-x64.zip"
$BuildFolder = Join-Path $Stage $Version
$Exe = Join-Path $BuildFolder 'cursio.exe'
$Stub = Join-Path $Stage 'cursio-launch.exe'

# cursio.iss carries what this script checks: the names it takes and the name it gives the setup program.
$issText = [IO.File]::ReadAllText($Iss)
$taken = @([regex]::Matches($issText, '(?im)^\s*Source:\s*"\{#Source\}\\([^"]+)"') | ForEach-Object { $_.Groups[1].Value })
$wanted = @('{#Version}\*') + $StageNames
$notChecked = @($taken | Where-Object { $wanted -notcontains $_ })
$notTaken = @($wanted | Where-Object { $taken -notcontains $_ })
if ($notChecked.Count -gt 0) { Problem "cursio.iss carries $($notChecked -join ', '), which this script does not check for in the stage: mend the two together" }
if ($notTaken.Count -gt 0) { Problem "this script expects the stage to hold $($notTaken -join ', '), which cursio.iss does not carry: mend the two together" }
if ($issText -notmatch '(?m)^OutputBaseFilename=cursio-\{#Version\}-windows-x64-setup\s*$') { Problem "cursio.iss does not name its output cursio-{#Version}-windows-x64-setup, which is $SetupName here" }
foreach ($define in 'Version', 'Source') {
    if ($issText -notmatch "(?m)^#ifndef $define\s*$") { Problem "cursio.iss does not stop when /D$define is not given, which this script gives" }
}

# What is in the stage: every file, and nothing that is a link.
$items = @(Get-ChildItem -LiteralPath $Stage -Recurse -Force)
$StageFiles = New-Object 'System.Collections.Generic.SortedDictionary[string,string]' -ArgumentList ([StringComparer]::Ordinal)
foreach ($item in $items) {
    $relative = $item.FullName.Substring($Stage.Length + 1)
    if (($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) { Problem "$relative is a link, and the setup program would carry what it points to, not the stage"; continue }
    if (-not $item.PSIsContainer) { $StageFiles[$relative] = $item.FullName }
}
foreach ($item in @(Get-ChildItem -LiteralPath $Stage -Force)) {
    if ($item.PSIsContainer) {
        if ($item.Name -ne $Version) { Problem "the folder $($item.Name) is in the stage, and cursio.iss does not carry it (it carries the folder of the build, $Version, and four files)" }
    } elseif ($StageNames -notcontains $item.Name) {
        Problem "$($item.Name) is in the stage (and in the zip), and cursio.iss does not carry it: the setup program would be a tree that is not the zip's"
    }
}
foreach ($name in $StageNames) {
    if (-not (Test-Path -LiteralPath (Join-Path $Stage $name) -PathType Leaf)) { Problem "$name is not in the stage: the setup program would install a tree that has none" }
}
if (-not (Test-Path -LiteralPath $BuildFolder -PathType Container)) { Problem "the folder of the build, $Version, is not in the stage: current names a build that is not there" }
foreach ($name in 'cursio.exe', 'LICENSE', 'NOTICES.md') {
    if (-not (Test-Path -LiteralPath (Join-Path $BuildFolder $name) -PathType Leaf)) { Problem "$Version\$name is not in the stage" }
}
$Notes = New-Object 'System.Collections.Generic.List[string]'
if (-not (Test-Path -LiteralPath (Join-Path $BuildFolder 'THIRD-PARTY-LICENSES.txt') -PathType Leaf)) { $Notes.Add('no THIRD-PARTY-LICENSES.txt in the build: a setup program for a look, not for a release') }
$remote = Join-Path $BuildFolder 'remote'
$linux = @('cursio-linux-x86_64', 'cursio-linux-aarch64' | Where-Object { Test-Path -LiteralPath (Join-Path $remote $_) -PathType Leaf })
if ($linux.Count -eq 0) { $Notes.Add('no programs for Linux computers in the build (remote\): Install Cursio would find none') }
elseif ($linux.Count -ne 2) { Problem "$Version\remote holds $($linux -join ', ') and not both programs for Linux computers: package.ps1 puts in both or neither" }

# The launcher and the read-me are the ones of this tree (package.ps1 writes them with the line ends of Windows).
foreach ($name in 'cursio.cmd', 'Read me first.txt') {
    $made = Join-Path $Stage $name
    $ours = Join-Path $PSScriptRoot $name
    if ((Test-Path -LiteralPath $made -PathType Leaf) -and (Test-Path -LiteralPath $ours -PathType Leaf)) {
        $want = $Latin1.GetString([IO.File]::ReadAllBytes($ours)) -replace "`r?`n", "`r`n"
        if (-not $Latin1.GetString([IO.File]::ReadAllBytes($made)).Equals($want)) { Problem "$name of the stage is not the one of release\windows of this tree (package.ps1 copies it, with the line ends of Windows)" }
    }
}

# The two programs: a program for x64 (Machine 0x8664), and the small one of the window subsystem (2: a console one would make a console window of every double-click).
function Read-Pe([string]$Path) {
    $stream = [IO.File]::OpenRead($Path)
    try {
        $head = New-Object byte[] 4096
        $count = $stream.Read($head, 0, $head.Length)
    } finally { $stream.Dispose() }
    if ($count -lt 64 -or $head[0] -ne 0x4D -or $head[1] -ne 0x5A) { return $null }
    $at = [BitConverter]::ToInt32($head, 60)
    if ($at -lt 64 -or ($at + 24 + 70) -gt $count) { return $null }
    if ($head[$at] -ne 0x50 -or $head[$at + 1] -ne 0x45 -or $head[$at + 2] -ne 0 -or $head[$at + 3] -ne 0) { return $null }
    return @{ Machine = [int][BitConverter]::ToUInt16($head, $at + 4); Subsystem = [int][BitConverter]::ToUInt16($head, $at + 24 + 68) }
}
$ExeRuns = $false
foreach ($program in @($Exe, $Stub)) {
    if (-not (Test-Path -LiteralPath $program -PathType Leaf)) { continue }
    $pe = Read-Pe $program
    $label = $program.Substring($Stage.Length + 1)
    if (-not $pe) { Problem "$label is not a program for Windows"; continue }
    if ($pe.Machine -ne 0x8664) { Problem "$label is for the processor number $($pe.Machine) and not x64 (0x8664): cursio.iss installs for x64 only"; continue }
    if ($program -eq $Stub -and $pe.Subsystem -ne 2) { Problem "$label is not of the window subsystem (it says $($pe.Subsystem)): a double-click would show a console window" }
    if ($program -eq $Exe) { $ExeRuns = $true }
}

# What the program of the build says of itself: its version, and the build (the commit it was made from).
function Ask-Program([string]$Program, [string]$Word) {
    try {
        $said = @(Run { & $Program $Word 2>&1 | ForEach-Object { "$_" } })
        return @{ Code = $LASTEXITCODE; Text = ($said -join "`n").Trim() }
    } catch {
        return @{ Code = -1; Text = "$($_.Exception.Message)" }
    }
}
$Build = ''
if ($ExeRuns) {
    $asked = Ask-Program $Exe '--version'
    if ($asked.Code -ne 0 -or $asked.Text -ne "cursio $Version") { Problem "$Version\cursio.exe says '$($asked.Text)' to --version (exit $($asked.Code)) and not 'cursio $Version'" }
    $asked = Ask-Program $Exe '--build'
    if ($asked.Code -ne 0 -or -not $asked.Text) { Problem "$Version\cursio.exe does not say its build to --build (exit $($asked.Code)): $($asked.Text)" }
    else { $Build = $asked.Text }
}
$Commit = ''
$Identity = ''
if ($Build) {
    $dirty = $Build -match '^[0-9a-f]+\+[0-9a-f]+$'
    if ($dirty -and -not $AllowDirty) { Problem "the build is ${Build}: it was made from changes that were not committed, and a setup program is not made from it without -AllowDirty" }
    if ($Build -eq 'unknown') { Problem 'the build says unknown: the program was made with no git to name its commit' }
    if ($ExpectBuild) {
        if ($Build -ne $ExpectBuild) { Problem "the build of the stage is $Build and -ExpectBuild says $ExpectBuild" }
        $Identity = "build $Build, as -ExpectBuild says"
    } else {
        # The tree is asked about only when it is a git work tree of its own: the folder that holds Cargo.toml is the top of it (git says the way up to the top, and that is nothing at the top),
        # and not a folder in some other work tree that this one happens to lie in.
        $git = Get-Command git -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
        $atTop = $false
        if ($git) {
            $up = "$(Run { & $git.Source -C $Root rev-parse --show-cdup 2>$null })".Trim()
            $atTop = ($LASTEXITCODE -eq 0 -and -not $up)
        }
        if ($atTop) {
            $Commit = "$(Run { & $git.Source -C $Root rev-parse --short=9 HEAD })".Trim()
            $changes = @(Run { & $git.Source -C $Root status --porcelain --untracked-files=no })
            if ($changes.Count -gt 0 -and -not $AllowDirty) { Problem "the tree has $($changes.Count) changed files that were not committed: cursio.iss of a tree like that is not the one of the build; commit them, or give -AllowDirty" }
            $base = $Build.Split('+')[0]
            if ($base -ne $Commit) { Problem "the build of the stage is $Build and this tree is at ${Commit}: the stage was made from another commit; run this script from the tree that package.ps1 ran in, or give -ExpectBuild" }
            $Identity = "build $Build, the commit of this tree"
        } else {
            $Identity = "build $Build, NOT compared with a commit (this tree is no git work tree of its own, or git is not here): give -ExpectBuild to compare it"
        }
    }
}

# The zip beside the stage, if there is one: the same tree, packed. Its sum file is read, and every entry of it is the file of the stage that has its name.
$ZipPath = Join-Path (Split-Path -Parent $Stage) $ZipName
$ZipSha = ''
if (Test-Path -LiteralPath $ZipPath -PathType Leaf) {
    $ZipSha = Sha256 $ZipPath
    $sumPath = "$ZipPath.sha256"
    if (-not (Test-Path -LiteralPath $sumPath -PathType Leaf)) { Problem "$ZipName has no $ZipName.sha256 beside it" }
    else {
        $sumText = [IO.File]::ReadAllText($sumPath).Trim()
        if ($sumText -ne "$ZipSha  $ZipName") { Problem "$ZipName.sha256 says '$sumText' and the zip is $ZipSha" }
    }
    Add-Type -AssemblyName System.IO.Compression
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $read = [IO.Compression.ZipFile]::OpenRead($ZipPath)
    try {
        $inZip = @{}
        foreach ($entry in $read.Entries) {
            if ($entry.FullName.EndsWith('/')) { continue }
            $one = $entry.Open()
            try { $hash = ([BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash($one)) -replace '-', '').ToLowerInvariant() } finally { $one.Dispose() }
            $inZip[$entry.FullName.Replace('/', '\')] = $hash
        }
    } finally { $read.Dispose() }
    foreach ($relative in $StageFiles.Keys) {
        if (-not $inZip.ContainsKey($relative)) { Problem "$relative is in the stage and not in ${ZipName}: the setup program would carry a file that the zip does not" }
        elseif ($inZip[$relative] -ne (Sha256 $StageFiles[$relative])) { Problem "$relative of the stage is not the file that $ZipName holds under that name" }
    }
    foreach ($relative in $inZip.Keys) {
        if (-not $StageFiles.ContainsKey($relative)) { Problem "$relative is in $ZipName and not in the stage: the setup program would lack a file that the zip has" }
    }
}

if ($Problems.Count -gt 0) {
    Fail ("the stage $Stage cannot be made into a setup program ($($Problems.Count) to mend; nothing was written):`n  - " + ($Problems -join "`n  - "))
}
$bytes = 0L
foreach ($path in $StageFiles.Values) { $bytes += (Get-Item -LiteralPath $path).Length }
Say "stage ${Stage}: version $Version, $($StageFiles.Count) files, $bytes bytes; $Identity"
foreach ($note in $Notes) { Say "note: $note" }
if ($ZipSha) { Say "$ZipName is beside the stage (sha256 $ZipSha): every entry of it is the file of the stage, and nothing else is in either" }
else { Say "no $ZipName beside the stage: the setup program is made from the stage alone" }

# ---- 2. The compiler ----
function Find-Iscc {
    if ($Compiler) {
        if (-not (Test-Path -LiteralPath $Compiler -PathType Leaf)) { Fail "-Compiler $Compiler is not a file" }
        return (Resolve-Path -LiteralPath $Compiler).ProviderPath
    }
    if ($env:CURSIO_ISCC) {
        if (-not (Test-Path -LiteralPath $env:CURSIO_ISCC -PathType Leaf)) { Fail 'CURSIO_ISCC names a file that is not there' }
        return (Resolve-Path -LiteralPath $env:CURSIO_ISCC).ProviderPath
    }
    $onPath = Get-Command ISCC.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($onPath) { return $onPath.Source }
    foreach ($base in @(${env:ProgramFiles(x86)}, $env:ProgramFiles, $(if ($env:LOCALAPPDATA) { Join-Path $env:LOCALAPPDATA 'Programs' }))) {
        if (-not $base) { continue }
        foreach ($folder in 'Inno Setup 6', 'Inno Setup') {
            $one = Join-Path (Join-Path $base $folder) 'ISCC.exe'
            if (Test-Path -LiteralPath $one -PathType Leaf) { return $one }
        }
    }
    return $null
}
$Iscc = Find-Iscc
if (-not $Iscc) {
    Leave 3 ('NO COMPILER: ISCC.exe (Inno Setup 6.3 or newer) is not here, so no setup program is made. The stage is fine. ' +
        'The zip does not need it (package.ps1 never calls the compiler), and nothing was installed or fetched. ' +
        'On a computer that may have it: -Compiler FILE, or the variable CURSIO_ISCC, or ISCC.exe on the PATH; the steps are in release\windows\SETUP_TEST.md.')
}
$info = (Get-Item -LiteralPath $Iscc).VersionInfo
$signature = 'not read'
$signer = ''
try {
    $sig = Get-AuthenticodeSignature -LiteralPath $Iscc
    $signature = "$($sig.Status)"
    if ($sig.SignerCertificate) { $signer = " by $($sig.SignerCertificate.Subject)" }
} catch { $signature = 'not read' }
$fileVersion = if ($info.FileVersion) { $info.FileVersion } else { 'none' }
$productName = if ($info.ProductName) { $info.ProductName } else { 'none' }
$IsccFacts = "file version $fileVersion, product $productName, signature $signature$signer"
Say "compiler $Iscc ($IsccFacts)"
if ($CheckOnly) {
    Say 'ready: -CheckOnly compiled nothing and wrote nothing'
    exit 0
}

# ---- 3 to 6. The run ----
if (-not $Output) { $Output = Split-Path -Parent $Stage }
$Output = Plain $Output
foreach ($mark in '"', '{', '}') {
    if ($Output.Contains($mark)) { Fail "the output path $Output has a $mark in it, which the script of the setup program would read as something else than a name" }
}
if ($Output -ieq $Stage -or $Output.StartsWith("$Stage\", [StringComparison]::OrdinalIgnoreCase)) { Fail "the output folder $Output is the stage or in it: the setup program would carry itself" }
New-Item -ItemType Directory -Force -Path $Output | Out-Null
$Final = Join-Path $Output $SetupName
$FinalSum = "$Final.sha256"
$FinalRecord = "$Final.txt"
$FinalSimulated = "$Final.SIMULATED"
$FinalLog = Join-Path $Output "cursio-$Version-windows-x64-setup.log"
# What an earlier run left of its own is not the result of this one: it is taken away first, and only these names are.
foreach ($stale in $Final, $FinalSum, $FinalRecord, $FinalSimulated, $FinalLog) {
    if (Test-Path -LiteralPath $stale) { Remove-Item -LiteralPath $stale -Force; Say "took away $(Split-Path -Leaf $stale), which an earlier run left" }
}
$Work = Join-Path $Output ('.setup-work-' + [Guid]::NewGuid().ToString('N').Substring(0, 8))
New-Item -ItemType Directory -Path $Work | Out-Null
try {
    $arguments = @("/DVersion=$Version", "/DSource=$Stage", "/DOutput=$Work", $Iss)
    $shown = @("`"$Iscc`"") + @($arguments | ForEach-Object { if ($_ -match '\s') { "`"$_`"" } else { "$_" } })
    $Command = $shown -join ' '
    Say "run: $Command"
    $lines = @(Run { & $Iscc @arguments 2>&1 | ForEach-Object { Write-Host "  $_"; "$_" } })
    $exit = $LASTEXITCODE
    [IO.File]::WriteAllLines($FinalLog, [string[]]$lines, $Utf8)
    if ($exit -ne 0) {
        $tail = @($lines | Where-Object { "$_".Trim() } | Select-Object -Last 8) -join "`n  "
        Fail "the compiler ended with $exit and no setup program was made (its words are in $FinalLog):`n  $tail"
    }
    $made = Join-Path $Work $SetupName
    $files = @(Get-ChildItem -LiteralPath $Work -Force)
    if (-not (Test-Path -LiteralPath $made -PathType Leaf)) {
        Fail "the compiler ended with 0 and wrote no $SetupName in the folder it was given; it wrote: $(if ($files.Count) { ($files | ForEach-Object { $_.Name }) -join ', ' } else { 'nothing' }) (its words are in $FinalLog)"
    }
    if ($files.Count -ne 1) { Fail "the compiler wrote $(($files | ForEach-Object { $_.Name }) -join ', ') and not only $SetupName" }
    if ((Get-Item -LiteralPath $made).Length -lt 1) { Fail "$SetupName is empty" }
    if (-not (Read-Pe $made)) { Fail "$SetupName is not a program for Windows" }
    $marker = Find-Marker $made 'Inno Setup Setup Data ('
    $Kind = if ($marker) { 'GENUINE' } else { 'SIMULATED' }
    if (-not $marker -and -not $AllowSimulated) {
        Fail "the compiler ended with 0, and $SetupName does not carry the text of a setup program of Inno Setup ('Inno Setup Setup Data (...)'): ISCC.exe here is a stand-in, or not the compiler of Inno Setup 6. The file was thrown away; -AllowSimulated keeps one as $SetupName.SIMULATED"
    }
    $kept = if ($marker) { $Final } else { $FinalSimulated }
    Move-Item -LiteralPath $made -Destination $kept
    $madeSha = Sha256 $kept
    if ($marker) { [IO.File]::WriteAllText($FinalSum, "$madeSha  $SetupName`n", $Ascii) }

    $record = New-Object 'System.Collections.Generic.List[string]'
    $record.Add("kind: $Kind")
    $record.Add("file: $(Split-Path -Leaf $kept)")
    $record.Add("size: $((Get-Item -LiteralPath $kept).Length)")
    $record.Add("sha256: $madeSha")
    $record.Add("inno-setup-text: $(if ($marker) { $marker } else { 'NOT FOUND: the file was not made by Inno Setup' })")
    $record.Add("compiler: $Iscc")
    $record.Add("compiler-facts: $IsccFacts")
    $record.Add("compiler-exit: $exit")
    $record.Add("command: $Command")
    $record.Add("script: release\windows\cursio.iss, sha256 $(Sha256 $Iss)")
    $record.Add("version: $Version")
    $record.Add("build: $Build")
    $record.Add("identity: $Identity")
    $record.Add("stage: $Stage")
    $record.Add("zip: $(if ($ZipSha) { "$ZipName sha256 $ZipSha" } else { 'none beside the stage' })")
    $record.Add('unsigned: yes')
    $record.Add("made: $(Get-Date -Format 'yyyy-MM-ddTHH:mm:ssK')")
    $record.Add('setup-was-run: NO. This script never starts a setup program. Installing, the first start, an update over an earlier build, removing without loss, a path with spaces or Cyrillic and a standard account are NOT tried by it.')
    $record.Add('stage-files:')
    foreach ($relative in $StageFiles.Keys) { $record.Add("  $(Sha256 $StageFiles[$relative])  $((Get-Item -LiteralPath $StageFiles[$relative]).Length)  $relative") }
    [IO.File]::WriteAllLines($FinalRecord, [string[]]$record, $Utf8)

    if ($marker) {
        Say "GENUINE: $Final ($((Get-Item -LiteralPath $Final).Length) bytes), compiled by $Iscc; it carries '$marker'"
        Say "sha256 $madeSha"
        Say 'UNSIGNED: Windows SmartScreen asks about it (More info, Run anyway)'
    } else {
        Say "SIMULATED: the compiler wrote a file that is NOT an Inno Setup program ($kept). It is kept under that name so that nothing takes it for a setup program, and there is no sum for it. No setup program was made."
    }
    Say "NOT RUN: this script never starts a setup program. What it installs and removes is not tried until a computer that may be changed runs it (release\windows\SETUP_TEST.md). Record: $FinalRecord"
} finally {
    if (Test-Path -LiteralPath $Work) { Remove-Item -LiteralPath $Work -Recurse -Force -ErrorAction SilentlyContinue }
}
