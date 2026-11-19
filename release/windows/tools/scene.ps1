<#
  scene.ps1 - runs ONE scripted scene of Cursio on a Windows PC, in a scratch world of its own, and brings back its pictures and texts.
  Windows PowerShell 5.1, no module, no new dependency. SCENES.md says what a scene is and what a picture is.

    powershell -NoProfile -ExecutionPolicy Bypass -File release\windows\tools\scene.ps1 -Exe C:\path\cursio.exe -Script release\windows\scenes\01_start.txt -Tag start

  -Exe      a build of the `offscreen` shape (`cargo build --release --features offscreen`): the one that has the steps that write a picture.
  -Script   the scene: a script of the harness (`CURSIO_SCRIPT`, the steps are the header of `src/harness.rs`). Before it runs, `{{OUT}}` is the
            folder that its pictures and texts go to, `{{AGENT}}` the stand-in agent (a copy of scenes\stand_in_agent.ps1), `{{ACP}}` the one that
            also makes a tool call (a copy of scenes\stand_in_acp.ps1), `{{THREAD}}` the line that starts a Thread of that one, `{{SHIM}}` the line that starts a
            Thread of it by a `.cmd` file that is found by its bare name on the PATH (as the programs of npm are), `{{PROJECT}}` the sample project that its panes start in, `{{WORLD}}` the world. Lines that begin with
            `#@` are for this tool and the harness reads them as comments: `#@ config KEY = VALUE` is a line of the scene's settings file,
            `#@ size WIDTH HEIGHT` is the window's size in points, `#@ env NAME=VALUE` a variable of the app, `#@ fixture NAME` what is put in the
            world first (fixtures.ps1 lists them: tree, kinds, update, agents).
  -Tag      the name of the run: its results are in OutRoot\scene_TAG\.
  -Scale    1.0 (the default) asks Windows to give the app a screen of 96 dpi, so that a point is a pixel in every picture; 0 leaves it to the display
            (the PC's own scale, 1.25 at 125 percent); a number from 1.25 to 4 (1.5, 2.0) leaves the app aware of the display and makes `dpi 150` the first
            step of the scene: the window is told that it is on a screen of that scale, as it is when it is moved to one, and nothing of the display is set
            (src\harness\dpi.rs). What the app really had is in `scale.txt` and in the name of each picture (`name@1.25x.png`).
  -At       where the window is put, in points: x,y. Windows puts a window whose middle is on no screen on the whole screen, so the default is the
            place that shows the least of it: the window's middle at the screen's top left corner, a quarter of it on the screen (a picture is
            drawn by the app itself and needs no screen, and the window is shown without taking the keyboard). `100,100` puts it where it can be watched.
  -OutRoot  where the results go (C:\cp\logs).
  -TimeoutSec  how long the run may take (90): then the tree of processes that THIS tool started is ended, and nothing else.

  What it never does: it never starts the app in the person's own folders (USERPROFILE, HOME, APPDATA, LOCALAPPDATA, TEMP, CURSIO_HOME and
  CURSIO_CONFIG are folders of a world that is made for the run under C:\cp\wintest_home and taken away after it), never presses a key or the mouse
  of a window that it did not start (the scene's steps go to the app's own input path), never ends a process by its name, and never runs two apps at
  once (a second run of this tool is refused while the first is going on), and never waits for the system without a limit: the questions that it puts to WMI
  and its taskkill go to a program of its own that is waited for 20 seconds (`$AskSec`) and ended then, and a run that gets no answer before the app starts
  is given up with the one-app mutex let go.
#>
param(
    [Parameter(Mandatory = $true)][string]$Exe,
    [Parameter(Mandatory = $true)][string]$Script,
    [Parameter(Mandatory = $true)][string]$Tag,
    [double]$Scale = 1.0,
    [string]$At = '',
    [string]$OutRoot = 'C:\cp\logs',
    [int]$TimeoutSec = 90,
    [switch]$NoProject,
    [switch]$KeepWorld
)

$ErrorActionPreference = 'Stop'
$WorldsUnder = 'C:\cp\wintest_home'

function Fail([string]$words) { [Console]::Error.WriteLine("scene: $words"); exit 2 }

# What a scene may ask to have in its world before the app starts (`#@ fixture NAME`).
. (Join-Path $PSScriptRoot 'fixtures.ps1')

function Write-Text([string]$path, [string]$text) {
    [System.IO.File]::WriteAllText($path, $text, (New-Object System.Text.UTF8Encoding $false))
}

# What can sit on the system for good is asked of a program of its own and waited for a number of seconds, and no longer: WMI did sit on the question for minutes while the mutex of the one app
# below was held, and every other run was refused meanwhile. A program that has not answered by then is ended; it is one that this tool started, and nothing else is ever ended by it.
$AskSec = 20

# Runs $program with $arguments and waits $seconds for it. Its output is what comes back, and $null when it had not finished by then (it is ended).
function Run-Bounded([string]$program, [string]$arguments, [int]$seconds) {
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = $program
    $psi.Arguments = $arguments
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow = $true
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $child = [System.Diagnostics.Process]::Start($psi)
    # Read while it runs, so that a pipe that fills up never holds it.
    $said = $child.StandardOutput.ReadToEndAsync()
    [void]$child.StandardError.ReadToEndAsync()
    if (-not $child.WaitForExit($seconds * 1000)) {
        try { $child.Kill() } catch { }
        return $null
    }
    if ($said.Wait(5000)) { return $said.Result }
    return ''
}

# The processes whose command line holds $text, as lines of `NAME ID`, asked of WMI by a PowerShell of its own (Run-Bounded). $null when WMI did not answer within $seconds.
function Find-ByCommandLine([string]$text, [int]$seconds) {
    $quoted = $text.Replace("'", "''")
    $ask = "Get-CimInstance Win32_Process -ErrorAction SilentlyContinue | Where-Object { `$_.CommandLine -and `$_.CommandLine.IndexOf('$quoted', [System.StringComparison]::OrdinalIgnoreCase) -ge 0 } | ForEach-Object { '{0} {1}' -f `$_.Name, `$_.ProcessId }"
    $encoded = [Convert]::ToBase64String([System.Text.Encoding]::Unicode.GetBytes($ask))
    $said = Run-Bounded "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe" "-NoProfile -NonInteractive -EncodedCommand $encoded" $seconds
    if ($null -eq $said) { return $null }
    # The comma keeps an answer of no lines an empty list, and not nothing.
    return , @($said -split "`r?`n" | Where-Object { $_ })
}

# What the person who owns this PC has, read and not written: the folder of git, so that the panes of the app find it.
function Folder-Of([string]$program) {
    $found = Get-Command $program -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($found) { return (Split-Path -Parent $found.Source) }
    return $null
}

if ($Tag -notmatch '^[A-Za-z0-9._-]+$') { Fail "the tag may have letters, digits, dot, dash and underscore only: $Tag" }
if (-not (Test-Path -LiteralPath $Exe -PathType Leaf)) { Fail "the program is not there: $Exe" }
if (-not (Test-Path -LiteralPath $Script -PathType Leaf)) { Fail "the scene is not there: $Script" }
if ($Scale -ne 0 -and ($Scale -lt 1.0 -or $Scale -gt 4.0)) { Fail "-Scale is 0 (the display's own), 1.0 (none) or a number from 1.25 to 4 that the window is told: $Scale" }
if ($At -and $At -notmatch '^-?\d+,-?\d+$') { Fail "-At is x,y in points: $At" }
$Exe = (Resolve-Path -LiteralPath $Exe).Path
$Script = (Resolve-Path -LiteralPath $Script).Path
# The stand-in agent is the file beside the scenes of the repository, wherever the scene that is run lives.
$standIn = Join-Path (Join-Path (Split-Path -Parent $PSScriptRoot) 'scenes') 'stand_in_agent.ps1'
$standInAcp = Join-Path (Join-Path (Split-Path -Parent $PSScriptRoot) 'scenes') 'stand_in_acp.ps1'

# One app at a time: a second run of this tool does not start while the first is going on.
$mutex = New-Object System.Threading.Mutex($false, 'Local\CursioSceneTool')
if (-not $mutex.WaitOne(0)) { Fail 'another scene is running; one app at a time' }

# The world is a new folder under the folder of the worlds, named for this run, and it is never one that was there (a process of an earlier run
# that kept it would be a process that this tool did not start, and it is never taken over). Under a folder named for the worktree when this
# tool lives in a worktree (C:\cp\w\NAME\release\windows\tools), else under `scene`.
$you = 'scene'
if ($PSScriptRoot -match '[\\/]w[\\/]([^\\/]+)[\\/]release[\\/]windows[\\/]tools$') { $you = $Matches[1] }
# A short name, because the folder is the one that every pane of the scene starts in and its path is in every prompt of a picture.
$stamp = Get-Date -Format 'yyMMddHHmmss'
$world = Join-Path (Join-Path $WorldsUnder $you) ("w$stamp")
if (-not $world.StartsWith($WorldsUnder + '\', [System.StringComparison]::OrdinalIgnoreCase)) { Fail "the world is not under $WorldsUnder" }
if (Test-Path -LiteralPath $world) { Fail "the world is there already: $world" }
# A cursio that this tool did not start and that has this home would be a second app on one home. The home is new for every run, so none can; the command
# lines are looked at all the same, and a process that holds the name of this world is a reason to stop and never a process to end.
$sharing = Find-ByCommandLine $world $AskSec
if ($null -eq $sharing) { $mutex.ReleaseMutex(); Fail "WMI did not say within $AskSec s which processes have the home of this run ($world): no app is started" }
if ($sharing.Count -gt 0) { Fail "a process that this tool did not start already has the home of this run ($world): $($sharing[0])" }
$profileHome = Join-Path $world 'home'
$roaming = Join-Path $profileHome 'AppData\Roaming'
$local = Join-Path $profileHome 'AppData\Local'
$temp = Join-Path $world 'tmp'
$cursioHome = Join-Path $world 'cursio'
$out = Join-Path $world 'out'
$project = Join-Path $world 'project'
foreach ($folder in @($profileHome, $roaming, $local, $temp, $cursioHome, $out, $project)) { New-Item -ItemType Directory -Force -Path $folder | Out-Null }
$config = Join-Path $world 'config.toml'
$stdout = Join-Path $out 'stdout.txt'
$stderr = Join-Path $out 'stderr.txt'
$began = [System.Diagnostics.Stopwatch]::StartNew()
$result = 0

try {
    # The scene, with its tokens given and its directives for this tool taken out.
    if (Test-Path -LiteralPath $standIn) { Copy-Item -LiteralPath $standIn -Destination (Join-Path $world 'stand_in_agent.ps1') }
    $agent = Join-Path $world 'stand_in_agent.ps1'
    if (Test-Path -LiteralPath $standInAcp) { Copy-Item -LiteralPath $standInAcp -Destination (Join-Path $world 'stand_in_acp.ps1') }
    $acp = Join-Path $world 'stand_in_acp.ps1'
    # The same agent behind a `.cmd` file in a folder of its own that is on the app's PATH, as the programs of npm are (the Cursor Agent's `agent.cmd` among them): it is found by
    # its bare name and starts the script with the words that follow it.
    $bin = Join-Path $world 'bin'
    New-Item -ItemType Directory -Force -Path $bin | Out-Null
    Write-Text (Join-Path $bin 'standin.cmd') ("@powershell -NoProfile -ExecutionPolicy Bypass -File `"%~dp0..\stand_in_acp.ps1`" %*`r`n")
    # Three lines that end as a Windows file's do (a carriage return and a line feed), for a script to put on the clipboard (`clipboard file {{WORLD}}\crlf.txt`).
    Write-Text (Join-Path $world 'crlf.txt') "one two three`r`nfour five`r`nsix"
    # A Thread of the stand-in agent that makes a tool call, as the app itself writes the line that starts one: Cursio's own program as the pane's environment names it
    # (`CURSIO_BIN`, spelt for the shell of the pane when the line is typed), `acp`, and after the `--` the agent as its program and words.
    $thread = '"$CURSIO_BIN" acp --name Stand-in -- powershell -NoProfile -ExecutionPolicy Bypass -File ' + $acp
    # The same, by the `.cmd` file: its bare name, and `acp` after it as an agent's own program is asked to speak the protocol.
    $shim = '"$CURSIO_BIN" acp --name Shim -- standin acp'
    $settings = New-Object System.Collections.Generic.List[string]
    $variables = @{}
    $fixtures = New-Object System.Collections.Generic.List[string]
    $size = $null
    $lines = New-Object System.Collections.Generic.List[string]
    foreach ($line in (Get-Content -LiteralPath $Script -Encoding UTF8)) {
        $line = $line.Replace('{{OUT}}', $out).Replace('{{AGENT}}', $agent).Replace('{{ACP}}', $acp).Replace('{{THREAD}}', $thread).Replace('{{SHIM}}', $shim).Replace('{{PROJECT}}', $project).Replace('{{WORLD}}', $world)
        if ($line -match '^#@\s+config\s+(.+)$') { $settings.Add($Matches[1].Trim()); continue }
        if ($line -match '^#@\s+size\s+(\d+)\s+(\d+)\s*$') { $size = "$($Matches[1]),$($Matches[2])"; continue }
        if ($line -match '^#@\s+env\s+([A-Za-z_][A-Za-z0-9_]*)=(.*)$') { $variables[$Matches[1]] = $Matches[2]; continue }
        if ($line -match '^#@\s+fixture\s+([a-z]+)\s*$') { $fixtures.Add($Matches[1]); continue }
        $lines.Add($line)
    }
    # A scale that no setting of the display gives: the window is told it, as its first step (the percent as a whole number: 1.5 is `dpi 150`).
    if ($Scale -ne 0 -and $Scale -ne 1.0) { $lines.Insert(0, "dpi $([int][math]::Round($Scale * 100))") }
    Write-Text (Join-Path $world 'script.txt') (($lines -join "`n") + "`n")
    Write-Text $config (($settings -join "`n") + "`n")

    # A sample project for the panes to start in: a few files, one change that was made after the last commit and one file that is new.
    $git = if ($NoProject) { $null } else { Folder-Of 'git.exe' }
    if (-not $NoProject) {
        New-Item -ItemType Directory -Force -Path (Join-Path $project 'src'), (Join-Path $project 'docs') | Out-Null
        Write-Text (Join-Path $project 'README.md') "# sample`n`nA small project that a scene opens.`n"
        Write-Text (Join-Path $project 'src\main.rs') "fn main() {`n    println!(`"hello`");`n}`n"
        Write-Text (Join-Path $project 'src\lib.rs') "pub fn add(a: i32, b: i32) -> i32 {`n    a + b`n}`n"
        Write-Text (Join-Path $project 'docs\notes.txt') "notes`n"
        Write-Text (Join-Path $project '.gitignore') "target/`n"
        if ($git) {
            $options = '-c init.defaultBranch=main -c user.name=Scene -c user.email=scene@example.invalid -c commit.gpgsign=false -c core.autocrlf=false'
            foreach ($step in @('init', 'add -A', 'commit -m first')) {
                $run = New-Object System.Diagnostics.ProcessStartInfo
                $run.FileName = Join-Path $git 'git.exe'
                $run.Arguments = "$options $step"
                $run.WorkingDirectory = $project
                $run.UseShellExecute = $false
                $run.CreateNoWindow = $true
                $run.RedirectStandardOutput = $true
                $run.RedirectStandardError = $true
                $run.EnvironmentVariables['GIT_CONFIG_NOSYSTEM'] = '1'
                $run.EnvironmentVariables['GIT_CONFIG_GLOBAL'] = Join-Path $world 'gitconfig'
                $run.EnvironmentVariables['HOME'] = $profileHome
                $run.EnvironmentVariables['USERPROFILE'] = $profileHome
                $made = [System.Diagnostics.Process]::Start($run)
                $stderrText = $made.StandardError.ReadToEndAsync()
                [void]$made.StandardOutput.ReadToEnd()
                $made.WaitForExit()
                [void]$stderrText.Result
            }
            Write-Text (Join-Path $project 'src\main.rs') "fn main() {`n    println!(`"hello, world`");`n    println!(`"a second line`");`n}`n"
            Write-Text (Join-Path $project 'src\new.rs') "pub fn new() {}`n"
        }
    }
    foreach ($fixture in $fixtures) { Apply-Fixture $fixture $git $project $world $profileHome $cursioHome }

    # The environment of the app is made whole here and holds nothing of the person's: the system's own variables, the world's folders, and a PATH of
    # the system's folders, the program's own, and git's (no agent is on it but the stand-in's `.cmd` file, in a folder of the world).
    $system = $env:SystemRoot
    $path = @("$system\System32", $system, "$system\System32\Wbem", "$system\System32\WindowsPowerShell\v1.0", (Split-Path -Parent $Exe), $bin)
    if ($git) { $path += $git }
    # The folder of the stand-in agents (fixtures.ps1, `agents`) is on it when a scene asked for them.
    $bin = Join-Path $world 'bin'
    if (Test-Path -LiteralPath $bin) { $path += $bin }
    $environment = [ordered]@{
        SystemRoot = $system; windir = $system; SystemDrive = $env:SystemDrive; ComSpec = "$system\System32\cmd.exe"
        PATH = ($path -join ';'); PATHEXT = '.COM;.EXE;.BAT;.CMD'; OS = $env:OS
        PROCESSOR_ARCHITECTURE = $env:PROCESSOR_ARCHITECTURE; NUMBER_OF_PROCESSORS = $env:NUMBER_OF_PROCESSORS
        ProgramFiles = $env:ProgramFiles; ProgramData = $env:ProgramData; ALLUSERSPROFILE = $env:ALLUSERSPROFILE; PUBLIC = $env:PUBLIC
        COMPUTERNAME = $env:COMPUTERNAME; USERNAME = $env:USERNAME; USERDOMAIN = $env:USERDOMAIN; SESSIONNAME = $env:SESSIONNAME
        USERPROFILE = $profileHome; HOME = $profileHome; APPDATA = $roaming; LOCALAPPDATA = $local; TEMP = $temp; TMP = $temp
        CURSIO_HOME = $cursioHome; CURSIO_CONFIG = $config
        CURSIO_SCRIPT = (Join-Path $world 'script.txt')
    }
    if ($size) { $environment['CURSIO_SIZE'] = $size }
    if ($At) {
        $environment['CURSIO_POS'] = $At
    } else {
        $wide, $high = 1180, 760
        if ($size) { $wide, $high = [int[]]($size -split ',') }
        $environment['CURSIO_POS'] = "$([int](1 - $wide / 2)),$([int](1 - $high / 2))"
    }
    if ($Scale -eq 1.0) { $environment['__COMPAT_LAYER'] = 'DPIUNAWARE' }
    foreach ($name in $variables.Keys) { $environment[$name] = $variables[$name] }

    # cmd.exe starts the app so that what it prints is written to files by the system itself and no pipe is held open by a child that stays.
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = "$system\System32\cmd.exe"
    $psi.Arguments = '/d /s /c ""' + $Exe + '" > "' + $stdout + '" 2> "' + $stderr + '""'
    $psi.WorkingDirectory = $project
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow = $true
    $psi.EnvironmentVariables.Clear()
    foreach ($name in $environment.Keys) { if ($null -ne $environment[$name]) { $psi.EnvironmentVariables[$name] = [string]$environment[$name] } }
    $mine = [System.Diagnostics.Process]::Start($psi)
    $timedOut = $false
    if (-not $mine.WaitForExit($TimeoutSec * 1000)) {
        $timedOut = $true
        # Only the tree of the process that this tool started.
        [void](Run-Bounded "$system\System32\taskkill.exe" "/PID $($mine.Id) /T /F" $AskSec)
        [void]$mine.WaitForExit(10000)
    }
    $seconds = [math]::Round($began.Elapsed.TotalSeconds, 1)
    $exit = if ($mine.HasExited) { $mine.ExitCode } else { -1 }

    # What is left of this run, if anything, is told by the world's own name: a process whose command line holds the folder of the world was
    # started by this app, and no other can have it.
    Start-Sleep -Milliseconds 700
    $left = Find-ByCommandLine $world $AskSec
    if ($null -eq $left) { Write-Output "scene: WMI did not say within $AskSec s whether this run left a process, so none was looked for"; $left = @() }
    foreach ($process in $left) {
        Write-Output "scene: ending $process, which this run left"
        Stop-Process -Id ([int](($process -split ' ')[-1])) -Force -ErrorAction SilentlyContinue
    }

    # The pictures and the texts: the scale that the app had is in the name of each picture, and the summary says what the window was.
    $results = Join-Path $OutRoot "scene_$Tag"
    if (Test-Path -LiteralPath $results) { Remove-Item -LiteralPath $results -Recurse -Force }
    New-Item -ItemType Directory -Force -Path $results | Out-Null
    $scale = $null
    $scaleFile = Join-Path $out 'scale.txt'
    if (Test-Path -LiteralPath $scaleFile) { $scale = (Get-Content -LiteralPath $scaleFile -TotalCount 1).Trim() }
    if ($null -eq $scale) { Write-Output 'scene: the scene wrote no scale.txt (it has no `scale` step at its end), so the pictures have no scale in their names' }
    foreach ($file in (Get-ChildItem -LiteralPath $out -File)) {
        $name = $file.Name
        # The steps that write a picture put the scale in its name on Windows already; any other picture gets it here.
        if ($file.Extension -eq '.png' -and $scale -and $file.BaseName -notmatch '@[0-9.]+x$') { $name = $file.BaseName + '@' + $scale + 'x.png' }
        Copy-Item -LiteralPath $file.FullName -Destination (Join-Path $results $name)
        $words = "{0,-34} {1,9} bytes" -f $name, $file.Length
        if ($file.Extension -eq '.png' -and $file.Length -ge 24) {
            $head = New-Object byte[] 24
            $stream = [System.IO.File]::OpenRead($file.FullName)
            try { [void]$stream.Read($head, 0, 24) } finally { $stream.Dispose() }
            $width = ([int]$head[16] -shl 24) + ([int]$head[17] -shl 16) + ([int]$head[18] -shl 8) + [int]$head[19]
            $height = ([int]$head[20] -shl 24) + ([int]$head[21] -shl 16) + ([int]$head[22] -shl 8) + [int]$head[23]
            $words += "  ${width}x${height} px"
        }
        Write-Output $words
    }
    $summary = "scene ${Tag}: exit $exit in $seconds s" + $(if ($timedOut) { " (TIMED OUT after $TimeoutSec s, ended)" } else { '' }) + ", scale $(if ($scale) { $scale } else { '?' }), results in $results"
    Write-Text (Join-Path $results 'run.txt') ("$summary`nprogram $Exe`nscript $Script`n")
    Write-Output $summary
    if ($timedOut) { $result = 3 } elseif ($exit -ne 0) { $result = 1 }
}
finally {
    $mutex.ReleaseMutex()
    if (-not $KeepWorld) { Remove-Item -LiteralPath $world -Recurse -Force -ErrorAction SilentlyContinue }
}
exit $result
