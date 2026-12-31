<#
.SYNOPSIS
Makes the zip of Cursio for Windows (x64) from the commit that is checked out, UNSIGNED.

.DESCRIPTION
The Windows twin of bundle.sh. It builds the app the way a release is built (cargo build --locked --release --features native-browser, which
CURSIO_NATIVE_BROWSER=0 leaves the feature out of, as it does for bundle.sh; the build stamped with
the commit in CURSIO_BUILD, the C runtime linked in, the cargo folder written as /cargo), checks that the program needs no
redistributable and that cursio-launch.exe (the small program a double-click starts, built by the same command) is of the window
subsystem, merges the long-path setting of release\windows\cursio.manifest into the manifest that GPUI gives the app (with mt.exe of the Windows SDK,
into the copy that goes in the tree, and reads it back), and writes under <OutDir>\<version>\:

  cursio-<version>-windows-x64.zip          the install tree: cursio.cmd, cursio-launch.exe, current, <version>\cursio.exe, its licences and
                                            <version>\remote\ with the two programs for Linux computers
  cursio-<version>-windows-x64.zip.sha256   "<sha-256>  <name of the zip>", the line that sha256sum -c reads
  stage\                                    the tree that was zipped (release\windows\cursio.iss makes the installer from it)
  cursio.exe.manifest                       the manifest that is in the cursio.exe of the tree, as mt.exe reads it back

The two programs for Linux computers (cursio-linux-x86_64 and cursio-linux-aarch64: what "Install Cursio", in Settings, Computers, puts on a
Linux server) are not built here. The Mac release builds them from the same commit (bundle.sh, release.yml), and -LinuxPrograms names the folder that holds
them. Before cargo starts each one is read: an ELF file of 64 bits for the CPU of its name, that asks for no loader of the system and says that it is this
version. They are put in <version>\remote\ of the tree, where the app looks for them (src/remote.rs, helper_dirs). A zip is not made without them unless
-NoLinuxPrograms says on purpose that it is to be.

The version is the one in Cargo.toml. Nothing is signed and nothing is uploaded: a person uploads the zip to the DRAFT release.
It is for Windows PowerShell 5.1 (no module is needed): powershell -NoProfile -ExecutionPolicy Bypass -File release\windows\package.ps1

.PARAMETER OutDir
The folder that gets the folder of the version. Default C:\cp\out.

.PARAMETER ReleaseRepo
OWNER/NAME of the repository that the app asks for newer builds (CURSIO_RELEASE_REPO). Without one (here and in the environment) the
program never asks, as with bundle.sh.

.PARAMETER Python
python.exe for the draft renderer and release\gen_notices.py, which writes THIRD-PARTY-LICENSES.txt. Default: the first of python, python3 and py on the PATH.

.PARAMETER NoThirdParty
Leave THIRD-PARTY-LICENSES.txt out (a zip for a look, never a release).

.PARAMETER LinuxPrograms
The folder that holds cursio-linux-x86_64 and cursio-linux-aarch64, the programs that the Mac release builds for Linux computers (bundle.sh puts them in
Cursio.app\Contents\Resources\remote). Take the two of the same commit as this tree: the version they say must be this one, and a build that is another is shown.

.PARAMETER NoLinuxPrograms
Leave the programs for Linux computers out of the zip, on purpose (as CURSIO_LINUX=0 does for bundle.sh). Install Cursio then finds none to put on a Linux
computer, and the app says so.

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
    [string]$LinuxPrograms = '',
    [switch]$NoLinuxPrograms,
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

# The two programs for Linux computers, which "Install Cursio" (Settings, Computers) puts on a Linux server. The Mac release builds them (bundle.sh, for musl, so
# that they need nothing of the system) and the app looks for them in the folder remote next to its program (helper_dirs in src/remote.rs). They are not built here: they are
# the ones of the folder that -LinuxPrograms names, and a zip is made without them only when -NoLinuxPrograms says on purpose that it is to be (release.yml makes no draft
# without them unless CURSIO_LINUX is 0). They are read before the build, so that a long build is not spent on a zip that would be refused at its end.
$LinuxCpus = [ordered]@{ 'x86_64' = 62; 'aarch64' = 183 }   # the numbers that an ELF file gives the CPU it is for (EM_X86_64, EM_AARCH64)
# What a program for a Linux computer is: an ELF file of 64 bits (little-endian, a program and not a library), for the CPU that its name says, that asks the system for no
# loader (one that has an interpreter was linked against the libc of the system, which is not what runs on every Linux) and that says it is this version (the far end has to
# answer `cursio <version>` before the program is kept there, src/remote.rs). That it is of this very build is shown and not refused: the Mac release and this one are two
# builds of one commit, and a stamp that is another may be so for a reason that does not matter.
function Read-LinuxProgram([string]$Path, [string]$Arch) {
    $name = Split-Path -Leaf $Path
    $bytes = [IO.File]::ReadAllBytes($Path)
    if ($bytes.Length -lt 64 -or $bytes[0] -ne 0x7F -or $bytes[1] -ne 0x45 -or $bytes[2] -ne 0x4C -or $bytes[3] -ne 0x46) { Fail "$name is not an ELF file, which a program for Linux is ($Path)" }
    if ($bytes[4] -ne 2 -or $bytes[5] -ne 1) { Fail "$name is an ELF file, but not one of 64 bits and little-endian ($Path)" }
    $type = [BitConverter]::ToUInt16($bytes, 16)
    if ($type -ne 2 -and $type -ne 3) { Fail "$name is an ELF file that is no program (its type is $type, and a program is 2 or 3): $Path" }
    $cpu = [BitConverter]::ToUInt16($bytes, 18)
    if ($cpu -ne $LinuxCpus[$Arch]) { Fail "$name is for the CPU number $cpu and its name says $Arch, which is $($LinuxCpus[$Arch]): $Path" }
    $at = [BitConverter]::ToUInt64($bytes, 32)
    $size = [int][BitConverter]::ToUInt16($bytes, 54)
    $count = [int][BitConverter]::ToUInt16($bytes, 56)
    if ($at -lt 64 -or $at -gt [uint64]$bytes.Length -or $size -lt 56 -or ([int64]$at + [int64]$size * $count) -gt $bytes.Length) { Fail "$name has program headers that are not in the file: $Path" }
    for ($i = 0; $i -lt $count; $i++) {
        if ([BitConverter]::ToUInt32($bytes, [int]([int64]$at + [int64]$i * $size)) -eq 3) { Fail "$name asks the system for a loader (it has an interpreter): it is not linked for musl, and would not run on every Linux ($Path)" }
    }
    $text = [Text.Encoding]::GetEncoding(28591).GetString($bytes)
    if (-not $text.Contains($Version)) { Fail "$name does not say that it is version ${Version}: it is a program of another version, which Install Cursio would refuse ($Path)" }
    return @{ Size = $bytes.Length; OfBuild = $text.Contains($Build) }
}
$LinuxFiles = [ordered]@{}
if ($LinuxPrograms -and $NoLinuxPrograms) { Fail '-LinuxPrograms and -NoLinuxPrograms ask for opposite things: give one of them' }
if ($NoLinuxPrograms) {
    Say 'no programs for Linux computers (-NoLinuxPrograms): Install Cursio will find none in this zip'
} elseif (-not $LinuxPrograms) {
    Fail ('no programs for Linux computers. The zip carries cursio-linux-x86_64 and cursio-linux-aarch64 in <version>\remote, which the Mac release builds (bundle.sh) from the same commit: ' +
          'give -LinuxPrograms FOLDER, the folder that holds the two, or -NoLinuxPrograms for a zip that is made without them on purpose')
} else {
    if (-not (Test-Path -LiteralPath $LinuxPrograms -PathType Container)) { Fail "-LinuxPrograms $LinuxPrograms is not a folder" }
    $LinuxPrograms = (Resolve-Path -LiteralPath $LinuxPrograms).ProviderPath
    foreach ($arch in $LinuxCpus.Keys) {
        $linuxPath = Join-Path $LinuxPrograms "cursio-linux-$arch"
        if (-not (Test-Path -LiteralPath $linuxPath -PathType Leaf)) { Fail "$linuxPath is not there: the folder of -LinuxPrograms holds cursio-linux-x86_64 and cursio-linux-aarch64" }
        $linuxRead = Read-LinuxProgram $linuxPath $arch
        $linuxSha = (Get-FileHash -LiteralPath $linuxPath -Algorithm SHA256).Hash.ToLowerInvariant()
        $linuxBuild = if ($linuxRead.OfBuild) { "of build $Build" } else { "of version $Version, but NOT of build $Build" }
        $LinuxFiles["cursio-linux-$arch"] = $linuxPath
        Say ('cursio-linux-{0}: {1} bytes, sha256 {2}, {3}' -f $arch, $linuxRead.Size, $linuxSha, $linuxBuild)
    }
}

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
    # A release is built whole, as bundle.sh builds it. [profile.release] has incremental compilation on so that every own build is quick to make again, and cargo then cuts each crate
    # into 256 pieces that are optimised one by one (16 without it): the program that has no window is 37,665,280 bytes built whole against 40,915,456 (7.9% less), and the build of the
    # program with its window takes 1,003 s against 1,594 s. A value that the caller has is left as it is, and a zip that anyone makes for themselves is built as it always was.
    if (-not $env:CARGO_INCREMENTAL) { $env:CARGO_INCREMENTAL = '0' }
    $env:CARGO_PROFILE_RELEASE_OPT_LEVEL = 's'
    $env:CARGO_PROFILE_RELEASE_LTO = 'thin'
} else {
    Remove-Item Env:\CURSIO_RELEASE_REPO -ErrorAction SilentlyContinue
    Say 'no release repository: the program never asks for newer builds'
}

$target = $env:CARGO_TARGET_DIR
if (-not $target) { $target = 'target' }
$Exe = [IO.Path]::GetFullPath([IO.Path]::Combine($Root, $target, 'release', 'cursio.exe'))
# The second program of the package (release\windows\cursio_launch.rs): the same build command makes it.
$Stub = [IO.Path]::GetFullPath([IO.Path]::Combine($Root, $target, 'release', 'cursio-launch.exe'))
# Optional static x64 builds, staged by CURSIO_SPEECH_PROGRAM or in assets\speech.
# Build and package the same pair. A loose helper alone cannot satisfy the CLI readiness check.
$SpeechFiles = @{}
$SpeechCli = $env:CURSIO_SPEECH_PROGRAM
if (-not $SpeechCli) {
    $candidate = Join-Path $Root 'assets\speech\transcribe-cli.exe'
    if (Test-Path -LiteralPath $candidate -PathType Leaf) { $SpeechCli = $candidate }
}
if ($SpeechCli) {
    $SpeechCli = (Get-Item -LiteralPath $SpeechCli).FullName
    $Resident = Join-Path (Split-Path -Parent $SpeechCli) 'transcribe-resident.exe'
    $SpeechFiles['transcribe-cli.exe'] = $SpeechCli
    if (Test-Path -LiteralPath $Resident) { $SpeechFiles['transcribe-resident.exe'] = $Resident }
    $SpeechHashes = @{}
    foreach ($name in $SpeechFiles.Keys) {
        $file = Get-Item -LiteralPath $SpeechFiles[$name]
        if ($file.PSIsContainer -or ($file.Attributes -band [IO.FileAttributes]::ReparsePoint)) { Fail "Expected a regular file for $name" }
        $SpeechHashes[$name] = (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    }
}
if (-not $SkipBuild -or -not $NoThirdParty) {
    if (-not $Python) {
        foreach ($name in 'python', 'python3', 'py') {
            # The python.exe in WindowsApps is the Store's stand-in, which opens the Store and runs nothing.
            $one = Get-Command "$name.exe" -ErrorAction SilentlyContinue | Where-Object { $_.Source -notmatch '\\WindowsApps\\' } | Select-Object -First 1
            if ($one) { $Python = $one.Source; break }
        }
    }
    if (-not $Python) { Fail 'no Python for the draft renderer or licence list: give -Python' }
    $env:PYTHONUTF8 = '1'
}

if ($SkipBuild) {
    Say "no build: $Exe and $Stub as they are"
} else {
    # The Browser's own pages are drawn by the system's web view (WebView2, where the PC has its runtime), and only a program built with the feature `native-browser` can show them: the
    # feature gives the window the layer that a page is put in between its content and its menus, and brings in the binding for WebView2 (Cargo.toml). So the program is built with it, as
    # bundle.sh does on a Mac. CURSIO_NATIVE_BROWSER=0 leaves it out, and the Browser then draws pictures only.
    $oldProgram = $env:CURSIO_SPEECH_PROGRAM
    $oldResident = $env:CURSIO_SPEECH_RESIDENT_SHA256
    Push-Location $Root
    try {
        if ($SpeechCli) {
            $env:CURSIO_SPEECH_PROGRAM = $SpeechCli
            $env:CURSIO_SPEECH_RESIDENT_SHA256 = $SpeechHashes['transcribe-resident.exe']
        }
        $prepared = & $Python (Join-Path $Root 'tools\textarea\build.py') prepare --json
        if ($LASTEXITCODE -ne 0) { Fail 'Could not prepare the draft renderer' }
        $styles = ConvertFrom-Json -InputObject $prepared
        if (-not (Test-Path -LiteralPath $styles -PathType Leaf)) { Fail 'Missing draft renderer build paths' }
        if ($env:CURSIO_NATIVE_BROWSER -eq '0') {
            Say 'cargo build --locked --release --features kit-styles (CURSIO_NATIVE_BROWSER=0: the program has no page of the system for the Browser)'
            Run { & cargo build --locked --release --features kit-styles --config $styles }
        } else {
            Say 'cargo build --locked --release --features native-browser --features kit-styles'
            Run { & cargo build --locked --release --features native-browser --features kit-styles --config $styles }
        }
    } finally {
        $env:CURSIO_SPEECH_PROGRAM = $oldProgram
        $env:CURSIO_SPEECH_RESIDENT_SHA256 = $oldResident
        Pop-Location
    }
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
foreach ($name in 'LICENSE', 'NOTICES.md') {
    Copy-Item -LiteralPath (Join-Path $Root $name) -Destination (Join-Path $Folder $name)
}
if ($SpeechFiles.Count) {
    $speech = Join-Path $Folder 'speech'
    $licences = Join-Path $speech 'licences'
    New-Item -ItemType Directory -Force -Path $licences | Out-Null
    foreach ($name in $SpeechFiles.Keys) {
        $copy = Join-Path $speech $name
        Copy-Item -LiteralPath $SpeechFiles[$name] -Destination $copy
        if ((Get-FileHash -LiteralPath $copy -Algorithm SHA256).Hash -ne $SpeechHashes[$name]) { Fail "$name changed during the build" }
        if ($dumpbin) { $null = Read-Program $copy }
    }
    $pins = Get-Content -LiteralPath (Join-Path $Root 'tools\speech_compare\pins.json') -Raw | ConvertFrom-Json
    foreach ($notice in $pins.engine.notices.files) {
        $copy = Join-Path $licences $notice.name
        Copy-Item -LiteralPath (Join-Path $Root "release\speech_licences\$($notice.name)") -Destination $copy
        if ((Get-FileHash -LiteralPath $copy -Algorithm SHA256).Hash -ne $notice.sha256) { Fail "Incorrect speech licence $($notice.name)" }
    }
}

# The programs for Linux computers, in the folder remote next to the program: the app looks there (helper_dirs in src/remote.rs). They were read above.
if ($LinuxFiles.Count -gt 0) {
    $Remote = Join-Path $Folder 'remote'
    New-Item -ItemType Directory -Force -Path $Remote | Out-Null
    foreach ($name in $LinuxFiles.Keys) { Copy-Item -LiteralPath $LinuxFiles[$name] -Destination (Join-Path $Remote $name) }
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
    Push-Location $Root
    try { Run { & $Python (Join-Path $Root 'release\gen_notices.py') --target x86_64-pc-windows-msvc --out (Join-Path $Folder 'THIRD-PARTY-LICENSES.txt') } } finally { Pop-Location }
    if ($LASTEXITCODE -ne 0) { Fail "gen_notices.py failed (exit $LASTEXITCODE)" }
}

# The zip. Compress-Archive of Windows PowerShell 5.1 writes the names with backslashes, which other programs do not read as folders,
# so the entries are made here, with a slash, in the order of their names (by code, so that no language changes it), and dated with the
# commit (the same tree is the same zip).
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
function Write-Archive([string]$Zip) {
    $files = New-Object 'System.Collections.Generic.SortedDictionary[string,string]' -ArgumentList ([StringComparer]::Ordinal)
    foreach ($file in Get-ChildItem -LiteralPath $Stage -Recurse -File) { $files[$file.FullName.Substring($Stage.Length + 1).Replace('\', '/')] = $file.FullName }
    $stream = [IO.File]::Open($Zip, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write)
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
    return $zipHash
}

# A file in the stage can still be open, or the disk can fill up. Check the new zip and write its checksum
# before touching a previous build. Keep the old zip until both names have moved into place.
function Save-Archive([string]$Zip) {
    $work = "$Zip.$([Guid]::NewGuid().ToString('N')).tmp"
    $backup = "$work.previous"
    try {
        $hash = Write-Archive $work
        $hadZip = [IO.File]::Exists($Zip)
        if ($hadZip) { [IO.File]::Replace($work, $Zip, $backup) }
        else { [IO.File]::Move($work, $Zip) }
        try {
            if ([IO.File]::Exists("$Zip.sha256")) { [IO.File]::Replace("$work.sha256", "$Zip.sha256", "$backup.sha256") }
            else { [IO.File]::Move("$work.sha256", "$Zip.sha256") }
        } catch {
            if ($hadZip) { [IO.File]::Replace($backup, $Zip, $work) }
            else { [IO.File]::Delete($Zip) }
            throw
        }
        [IO.File]::Delete($backup)
        [IO.File]::Delete("$backup.sha256")
        return $hash
    } finally {
        [IO.File]::Delete($work)
        [IO.File]::Delete("$work.sha256")
    }
}

$Zip = Join-Path $Dest $ZipName
$zipHash = Save-Archive $Zip
Say "$Zip ($((Get-Item -LiteralPath $Zip).Length) bytes)"
Say "sha256 $zipHash"
Say 'UNSIGNED: Windows SmartScreen asks about it (More info, Run anyway)'
