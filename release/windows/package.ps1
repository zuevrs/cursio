<#
.SYNOPSIS
Makes the zip of Cursio for Windows (x64) from the commit that is checked out, UNSIGNED.

.DESCRIPTION
The Windows twin of bundle.sh. It builds the app the way a release is built (cargo build --locked --release, the build stamped with
the commit in CURSIO_BUILD, the C runtime linked in, the cargo folder written as /cargo), checks that the program needs no
redistributable and that cursio-launch.exe (the small program a double-click starts, built by the same command) is of the window
subsystem, merges the long-path setting of release\windows\cursio.manifest into the manifest that GPUI gives the app (with mt.exe of the Windows SDK,
into the copy that goes in the tree, and reads it back), and writes under <OutDir>\<version>\:

  cursio-<version>-windows-x64.zip          the install tree: cursio.cmd, cursio-launch.exe, current, <version>\cursio.exe and its licences
  cursio-<version>-windows-x64.zip.sha256   "<sha-256>  <name of the zip>", the line that sha256sum -c reads
  stage\                                    the tree that was zipped (release\windows\cursio.iss makes the installer from it)
  cursio.exe.manifest                       the manifest that is in the cursio.exe of the tree, as mt.exe reads it back

The version is the one in Cargo.toml. Nothing is signed and nothing is uploaded: a person uploads the zip to the DRAFT release.
It is for Windows PowerShell 5.1 (no module is needed): powershell -NoProfile -ExecutionPolicy Bypass -File release\windows\package.ps1

.PARAMETER OutDir
The folder that gets the folder of the version. Default C:\cp\out.

.PARAMETER ReleaseRepo
OWNER/NAME of the repository that the app asks for newer builds (CURSIO_RELEASE_REPO). Without one (here and in the environment) the
program never asks, as with bundle.sh.

.PARAMETER Python
python.exe, for release\gen_notices.py, which writes THIRD-PARTY-LICENSES.txt. Default: the first of python, python3 and py on the PATH.

.PARAMETER NoThirdParty
Leave THIRD-PARTY-LICENSES.txt out (a zip for a look, never a release).

.PARAMETER AllowDirty
Package a tree that has changes that were not committed. The build is then stamped <commit>+<7 digits of the diff>.

.PARAMETER SkipBuild
Do not run cargo: take the cursio.exe that is already there (it must say the same build, which is checked).
#>
[CmdletBinding()]
param(
    [string]$OutDir = 'C:\cp\out',
    [string]$ReleaseRepo = $env:CURSIO_RELEASE_REPO,
    [string]$Python = '',
    [switch]$NoThirdParty,
    [switch]$AllowDirty,
    [switch]$SkipBuild
)

Set-StrictMode -Version 2.0
$ErrorActionPreference = 'Stop'

function Fail([string]$Words) { throw "package.ps1: $Words" }
function Say([string]$Words) { Write-Host "package: $Words" }

# A program that writes to its error output is not an error of the script (Windows PowerShell 5.1 makes one of each line when the output of
# the script is redirected): its exit code is what says.
function Run([scriptblock]$Block) {
    $keep = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try { & $Block } finally { $ErrorActionPreference = $keep }
}

$Root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\..'))
if (-not (Test-Path -LiteralPath (Join-Path $Root 'Cargo.toml'))) { Fail "no Cargo.toml in $Root (the script is release\windows\package.ps1 of the repository)" }

# The version, from the first `version = "..."` line of Cargo.toml (the package's, as bundle.sh reads it).
$line = Select-String -LiteralPath (Join-Path $Root 'Cargo.toml') -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
if (-not $line) { Fail 'no version = "..." line in Cargo.toml' }
$Version = $line.Matches[0].Groups[1].Value
if ($Version -notmatch '^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$') { Fail "the version '$Version' is not x.y.z or x.y.z-pre" }
$ZipName = "cursio-$Version-windows-x64.zip"

# The commit the build is stamped with: what build.rs writes (9 digits of the commit), and for a tree with changes + and 7 more digits.
if (-not (Get-Command git -ErrorAction SilentlyContinue)) { Fail 'git is not on the PATH' }
$Head = "$(Run { & git -C $Root rev-parse --short=9 HEAD })".Trim()
if ($LASTEXITCODE -ne 0 -or -not $Head) { Fail 'git cannot name the commit: is this a git work tree?' }
$Build = $Head
$changes = @(Run { & git -C $Root status --porcelain --untracked-files=no })
if ($changes.Count -gt 0) {
    if (-not $AllowDirty) { Fail "the tree has $($changes.Count) changed files that were not committed: commit them, or give -AllowDirty" }
    $diff = (@(Run { & git -C $Root diff HEAD }) -join "`n")
    $digits = ([Security.Cryptography.SHA256]::Create().ComputeHash([Text.Encoding]::UTF8.GetBytes($diff)) | ForEach-Object { $_.ToString('x2') }) -join ''
    $Build = "$Head+$($digits.Substring(0, 7))"
}
$when = [DateTimeOffset]::Parse("$(Run { & git -C $Root show -s --format=%cI HEAD })".Trim(), [Globalization.CultureInfo]::InvariantCulture)
Say "version $Version, build $Build"

# The environment of the build. One set of flags, whatever the person's own RUSTFLAGS are: the C runtime is linked into the program (so that
# no Visual C++ redistributable has to be there) and the folder of cargo's sources is written as /cargo (as release.yml does for the Mac).
$cargoHome = $env:CARGO_HOME
if (-not $cargoHome) { $cargoHome = Join-Path $env:USERPROFILE '.cargo' }
$env:CARGO_ENCODED_RUSTFLAGS = @('-C', 'target-feature=+crt-static', "--remap-path-prefix=$cargoHome=/cargo") -join [string][char]0x1f
$env:CURSIO_BUILD = $Build
if ($ReleaseRepo) {
    if ($ReleaseRepo -notmatch '^[A-Za-z0-9._-]+/[A-Za-z0-9._-]+$') { Fail "the release repository '$ReleaseRepo' is not OWNER/NAME" }
    $env:CURSIO_RELEASE_REPO = $ReleaseRepo
    Say "the program asks $ReleaseRepo for newer builds"
} else {
    Remove-Item Env:\CURSIO_RELEASE_REPO -ErrorAction SilentlyContinue
    Say 'no release repository: the program never asks for newer builds'
}

$target = $env:CARGO_TARGET_DIR
if (-not $target) { $target = 'target' }
$Exe = [IO.Path]::GetFullPath([IO.Path]::Combine($Root, $target, 'release', 'cursio.exe'))
# The second program of the package (release\windows\cursio_launch.rs): the same build command makes it.
$Stub = [IO.Path]::GetFullPath([IO.Path]::Combine($Root, $target, 'release', 'cursio-launch.exe'))
if ($SkipBuild) {
    Say "no build: $Exe and $Stub as they are"
} else {
    Say 'cargo build --locked --release'
    Push-Location $Root
    try { Run { & cargo build --locked --release } } finally { Pop-Location }
    if ($LASTEXITCODE -ne 0) { Fail "cargo build failed (exit $LASTEXITCODE)" }
}
if (-not (Test-Path -LiteralPath $Exe)) { Fail "$Exe is not there" }
if (-not (Test-Path -LiteralPath $Stub)) { Fail "$Stub is not there" }

# The program says which build it is; it must be this one.
$said = "$(Run { & $Exe --build })".Trim()
if ($said -ne $Build) { Fail "$Exe says its build is '$said' and not '$Build' (build again, without -SkipBuild)" }

# What the program needs from the system, read from its import table with dumpbin. Nothing of the C runtime may be on the list.
function Find-Dumpbin {
    $found = Get-Command dumpbin.exe -ErrorAction SilentlyContinue
    if ($found) { return $found.Source }
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (-not (Test-Path -LiteralPath $vswhere)) { return $null }
    $studio = "$(Run { & $vswhere -latest -products '*' -property installationPath })".Trim()
    if (-not $studio) { return $null }
    $all = @(Get-ChildItem -Path (Join-Path $studio 'VC\Tools\MSVC\*\bin\Hostx64\x64\dumpbin.exe') -ErrorAction SilentlyContinue | Sort-Object FullName)
    if ($all.Count -gt 0) { return $all[$all.Count - 1].FullName }
    return $null
}
$dumpbin = Find-Dumpbin
# The libraries that one program needs and the subsystem it is of, read from the file. It is refused when it needs the C runtime.
function Read-Program([string]$Program) {
    $dependents = @(Run { & $dumpbin /nologo /dependents $Program })
    $start = -1
    for ($i = 0; $i -lt $dependents.Count; $i++) { if ("$($dependents[$i])" -match 'following dependencies') { $start = $i; break } }
    if ($start -lt 0) { Fail 'dumpbin /dependents gave no list of dependencies: its answer was not understood' }
    $dlls = @($dependents | Select-Object -Skip ($start + 1) | ForEach-Object { "$_".Trim() } | Where-Object { $_ -match '\.dll$' })
    if ($dlls.Count -eq 0) { Fail 'dumpbin /dependents listed no library: its answer was not understood' }
    $runtime = @($dlls | Where-Object { $_ -match '^(vcruntime|msvcp|msvcr|vcomp|concrt|vccorlib|ucrtbase|api-ms-win-crt-)' })
    if ($runtime.Count -gt 0) { Fail "$Program needs the C runtime from the system: $($runtime -join ', ')" }
    $headers = (@(Run { & $dumpbin /nologo /headers $Program }) | ForEach-Object { "$_" }) -join "`n"
    $subsystem = [regex]::Match($headers, 'subsystem \(([^)]*)\)')
    return @{ Dlls = $dlls; Subsystem = $(if ($subsystem.Success) { $subsystem.Value } else { '' }) }
}
if ($dumpbin) {
    $app = Read-Program $Exe
    Say ("needs only: " + ($app.Dlls -join ', ') + "; " + $(if ($app.Subsystem) { $app.Subsystem } else { 'subsystem not read' }))
    # The small program is of the window subsystem: of the console one, Windows would make a console window for it, which is what it is there for.
    $small = Read-Program $Stub
    if ($small.Subsystem -ne 'subsystem (Windows GUI)') { Fail "$Stub is not of the window subsystem (it says '$($small.Subsystem)'): a double-click would show a console window" }
    Say ("cursio-launch.exe needs only: " + ($small.Dlls -join ', ') + "; " + $small.Subsystem)
} else {
    Say 'not measured: dumpbin is not here, so what the programs need from the system and the subsystem of cursio-launch.exe were not read'
}

# The tree: the launcher, the small program a double-click starts and the pointer, beside one folder for the build, which holds the program and
# the licences.
$Dest = [IO.Path]::GetFullPath((Join-Path $OutDir $Version))
$Stage = Join-Path $Dest 'stage'
if (Test-Path -LiteralPath $Stage) { Remove-Item -LiteralPath $Stage -Recurse -Force }
$Folder = Join-Path $Stage $Version
New-Item -ItemType Directory -Force -Path $Folder | Out-Null
$ascii = New-Object Text.ASCIIEncoding
function Write-Crlf([string]$From, [string]$To) {
    $text = [IO.File]::ReadAllText($From) -replace "`r?`n", "`r`n"
    [IO.File]::WriteAllText($To, $text, $ascii)
}
Write-Crlf (Join-Path $PSScriptRoot 'cursio.cmd') (Join-Path $Stage 'cursio.cmd')
Write-Crlf (Join-Path $PSScriptRoot 'Read me first.txt') (Join-Path $Stage 'Read me first.txt')
[IO.File]::WriteAllText((Join-Path $Stage 'current'), "$Version`r`n", $ascii)
Copy-Item -LiteralPath $Stub -Destination (Join-Path $Stage 'cursio-launch.exe')
Copy-Item -LiteralPath $Exe -Destination (Join-Path $Folder 'cursio.exe')
foreach ($name in 'LICENSE-APACHE', 'LICENSE-MIT', 'NOTICES.md') {
    Copy-Item -LiteralPath (Join-Path $Root $name) -Destination (Join-Path $Folder $name)
}

# The manifest of the app. GPUI links its own into it (the resource numbered 1: per-monitor DPI awareness, the common controls, Windows 10), Windows reads one, and
# the linker refuses a second (CVT1100). So the settings of release\windows\cursio.manifest (all of GPUI's, and long paths besides) are merged into the copy that
# goes into the tree with mt.exe of the Windows SDK, and the manifest is read back from that copy. The file that cargo made is not touched, so a second run
# merges into a fresh copy.
function Find-Mt {
    $found = Get-Command mt.exe -ErrorAction SilentlyContinue
    if ($found) { return $found.Source }
    $kits = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
    $all = @(Get-ChildItem -Path (Join-Path $kits '*\x64\mt.exe') -ErrorAction SilentlyContinue | Sort-Object FullName)
    if ($all.Count -gt 0) { return $all[$all.Count - 1].FullName }
    return $null
}
$mt = Find-Mt
if (-not $mt) { Fail 'mt.exe (the manifest tool of the Windows SDK) is not here: it puts the long-path setting into the manifest of the app' }
$Packed = Join-Path $Folder 'cursio.exe'
$Ours = Join-Path $PSScriptRoot 'cursio.manifest'
Run { & $mt -nologo -manifest $Ours "-inputresource:$Packed;#1" "-outputresource:$Packed;#1" }
if ($LASTEXITCODE -ne 0) { Fail "mt.exe could not merge $Ours into $Packed (exit $LASTEXITCODE): the app has a manifest to merge into when it is built with its window" }
$ManifestRead = Join-Path $Dest 'cursio.exe.manifest'
Run { & $mt -nologo "-inputresource:$Packed;#1" "-out:$ManifestRead" }
if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $ManifestRead)) { Fail "mt.exe could not read the manifest back from $Packed (exit $LASTEXITCODE)" }
$manifest = [IO.File]::ReadAllText($ManifestRead)
foreach ($setting in 'PerMonitorV2', 'Microsoft.Windows.Common-Controls', 'asInvoker') {
    if (-not $manifest.Contains($setting)) { Fail "the manifest of the app has lost $setting of GPUI's in the merge" }
}
if ($manifest -notmatch '<longPathAware[^>]*>\s*true\s*</longPathAware>') { Fail 'the manifest of the app does not say longPathAware after the merge' }
# The merge writes the resources of the file again: what it made still runs, and is the build that was asked for.
$mergedSaid = "$(Run { & $Packed --build })".Trim()
if ($mergedSaid -ne $Build) { Fail "$Packed says its build is '$mergedSaid' after the merge and not '$Build'" }
Say "manifest: PerMonitorV2 and the rest of GPUI's, with longPathAware, in the app of the tree ($ManifestRead)"

# The licences of other people's software (the same file as the Mac release carries), for the crates that the Windows build is made of.
if ($NoThirdParty) {
    Say 'THIRD-PARTY-LICENSES.txt is left out: this is no release'
} else {
    if (-not $Python) {
        foreach ($name in 'python', 'python3', 'py') {
            # The python.exe in WindowsApps is the Store's stand-in, which opens the Store and runs nothing.
            $one = Get-Command "$name.exe" -ErrorAction SilentlyContinue | Where-Object { $_.Source -notmatch '\\WindowsApps\\' } | Select-Object -First 1
            if ($one) { $Python = $one.Source; break }
        }
    }
    if (-not $Python) { Fail 'no python on the PATH for release\gen_notices.py: give -Python, or -NoThirdParty for a zip that is no release' }
    $env:PYTHONUTF8 = '1'
    Push-Location $Root
    try { Run { & $Python (Join-Path $Root 'release\gen_notices.py') --target x86_64-pc-windows-msvc --out (Join-Path $Folder 'THIRD-PARTY-LICENSES.txt') } } finally { Pop-Location }
    if ($LASTEXITCODE -ne 0) { Fail "gen_notices.py failed (exit $LASTEXITCODE)" }
}

# The zip. Compress-Archive of Windows PowerShell 5.1 writes the names with backslashes, which other programs do not read as folders,
# so the entries are made here, with a slash, in the order of their names (by code, so that no language changes it), and dated with the
# commit (the same tree is the same zip).
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
$Zip = Join-Path $Dest $ZipName
if (Test-Path -LiteralPath $Zip) { Remove-Item -LiteralPath $Zip -Force }
$files = New-Object 'System.Collections.Generic.SortedDictionary[string,string]' -ArgumentList ([StringComparer]::Ordinal)
foreach ($file in Get-ChildItem -LiteralPath $Stage -Recurse -File) { $files[$file.FullName.Substring($Stage.Length + 1).Replace('\', '/')] = $file.FullName }
$stream = [IO.File]::Open($Zip, [IO.FileMode]::Create, [IO.FileAccess]::Write)
try {
    $archive = New-Object IO.Compression.ZipArchive -ArgumentList $stream, ([IO.Compression.ZipArchiveMode]::Create)
    try {
        foreach ($name in $files.Keys) {
            $made = $archive.CreateEntry($name, [IO.Compression.CompressionLevel]::Optimal)
            $made.LastWriteTime = $when
            $into = $made.Open()
            try {
                $from = [IO.File]::OpenRead($files[$name])
                try { $from.CopyTo($into) } finally { $from.Dispose() }
            } finally { $into.Dispose() }
        }
    } finally { $archive.Dispose() }
} finally { $stream.Dispose() }

# What was written is read back: every entry is the file it came from.
$read = [IO.Compression.ZipFile]::OpenRead($Zip)
try {
    if ($read.Entries.Count -ne $files.Count) { Fail "the zip has $($read.Entries.Count) entries and $($files.Count) files were meant for it" }
    foreach ($made in $read.Entries) {
        $one = $made.Open()
        try { $hash = ([BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash($one)) -replace '-', '').ToLowerInvariant() } finally { $one.Dispose() }
        if ($hash -ne (Get-FileHash -LiteralPath $files[$made.FullName] -Algorithm SHA256).Hash.ToLowerInvariant()) { Fail "the entry $($made.FullName) is not the file it was made from" }
        Say ('  {0,12}  {1}' -f $made.Length, $made.FullName)
    }
} finally { $read.Dispose() }

# The checksum file: HEX, two spaces, the name; a line feed.
$zipHash = (Get-FileHash -LiteralPath $Zip -Algorithm SHA256).Hash.ToLowerInvariant()
[IO.File]::WriteAllText("$Zip.sha256", "$zipHash  $ZipName`n", $ascii)
Say "$Zip ($((Get-Item -LiteralPath $Zip).Length) bytes)"
Say "sha256 $zipHash"
Say 'UNSIGNED: Windows SmartScreen asks about it (More info, Run anyway)'
