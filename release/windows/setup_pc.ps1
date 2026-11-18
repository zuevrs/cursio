# WRITTEN FROM MEMORY AND NOT RUN: read it once before you run it, and take the first run for its test; a second run changes nothing.
#
# setup_pc.ps1: what the small Windows 11 PC needs so that a person or a script can build and run Cursio on it over ssh.
# The page docs/WINDOWS_PC.md says what to do before and after. In short, in a PowerShell that was started with "Run as administrator",
# by the account that will log in over ssh:
#
#   powershell -ExecutionPolicy Bypass -File .\setup_pc.ps1 -KeyFile C:\path\to\the\public\key.pub
#
# What it does, in this order. Every step first looks whether its work is already there and says so, so a second run changes nothing:
#   1. Git for Windows (also gives the `bash` that the CI job on this PC uses)       winget install Git.Git
#   2. Visual Studio Build Tools: the C++ workload and the Windows 11 SDK (the linker, and fxc.exe, which gpui-pre-windows runs at build)
#   3. Rust: rustup and the toolchain that Cargo.toml asks for (1.99.1), with clippy
#   4. Python 3 (the stand-in agents of the tests are Python scripts)
#   5. Long paths on, for Windows and for git (a build folder is deep)
#   6. OpenSSH Server: installed, started, started at every boot, and the firewall opened for port 22 on Private and Domain networks
#      (a rule of that name that is there already is left as it is; the output says which networks it is open on)
#   7. ssh logs in to Windows PowerShell
#   8. the public key of the file may log in (administrators_authorized_keys, its access list made as sshd wants it)
#
# There is no secret in this file. It reads a PUBLIC key from a file you name and refuses a private one. It never prints an environment or a
# key. It needs the network (winget, Windows Update for the OpenSSH capability, rustup). It is plain ASCII on purpose: PowerShell 5.1 reads a
# file with no byte-order mark as the local code page, so a letter outside ASCII would be read wrong.
#Requires -RunAsAdministrator
[CmdletBinding()]
param(
    # A file with the PUBLIC key or keys that may log in over ssh, one per line (ssh-ed25519 AAAA... comment). Never a private key.
    [Parameter(Mandatory = $true)]
    [string]$KeyFile,
    # The Rust toolchain: the rust-version of Cargo.toml and the RUST_VERSION of the workflows.
    [string]$RustToolchain = '1.99.1'
)

$ErrorActionPreference = 'Stop'
$script:Failed = @()
$script:RestartNeeded = $false

function Say([string]$Text) { Write-Host "   $Text" }

# One step: it names itself, runs, and a failure is written down and does not stop the steps after it. The summary at the end lists them.
function Step([string]$Name, [scriptblock]$Body) {
    Write-Host ''
    Write-Host "== $Name"
    try {
        & $Body
    } catch {
        Write-Host "   FAILED: $($_.Exception.Message)" -ForegroundColor Red
        $script:Failed += $Name
    }
}

# winget install of one package by its exact id. Exit 3010 means "installed, a restart is wanted"; the number -1978335189 (0x8A15002B, from
# memory) is winget's "already installed, nothing to upgrade". The function is NOT called Winget: PowerShell ignores case and takes a
# function before a program, so `winget` inside it would call the function again, for ever.
function Install-WithWinget([string]$Id, [string]$Override = '') {
    $wingetArgs = @('install', '--id', $Id, '--exact', '--silent', '--accept-package-agreements', '--accept-source-agreements')
    if ($Override) { $wingetArgs += @('--override', $Override) }
    & winget @wingetArgs
    if ($LASTEXITCODE -eq 3010) { $script:RestartNeeded = $true; return }
    if ($LASTEXITCODE -eq -1978335189) { Say 'winget says it is already installed'; return }
    if ($LASTEXITCODE -ne 0) { throw "winget install $Id ended with exit code $LASTEXITCODE" }
}

# The way gpui-pre-windows finds fxc.exe at build time (its build.rs): GPUI_FXC_PATH, then PATH, then the newest folder of the Windows SDK
# named by the registry key below. Gives the path, or nothing.
function Find-Fxc {
    if ($env:GPUI_FXC_PATH -and (Test-Path $env:GPUI_FXC_PATH)) { return $env:GPUI_FXC_PATH }
    $onPath = Get-Command fxc.exe -ErrorAction SilentlyContinue
    if ($onPath) { return $onPath.Source }
    $key = 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Microsoft SDKs\Windows\v10.0'
    if (-not (Test-Path $key)) { return $null }
    $root = (Get-ItemProperty -Path $key -ErrorAction SilentlyContinue).InstallationFolder
    if (-not $root) { return $null }
    $newest = Get-ChildItem -Path (Join-Path $root 'bin') -Directory -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -match '^[0-9]+(\.[0-9]+)+$' } |
        Sort-Object { [version]$_.Name } |
        Select-Object -Last 1
    if (-not $newest) { return $null }
    $fxc = Join-Path $newest.FullName 'x64\fxc.exe'
    if (Test-Path $fxc) { return $fxc }
    return $null
}

$git = Join-Path $env:ProgramFiles 'Git\cmd\git.exe'
$cargoBin = Join-Path $env:USERPROFILE '.cargo\bin'
$rustup = Join-Path $cargoBin 'rustup.exe'

Step 'Before anything: Windows 11, winget, the key file' {
    $build = [Environment]::OSVersion.Version.Build
    if ($build -lt 22000) { Say "Windows build $build is older than Windows 11 (22000): it goes on, but this was written for 11" }
    if (-not (Get-Command winget -ErrorAction SilentlyContinue)) {
        throw 'winget is missing: update "App Installer" in the Microsoft Store, then run this again'
    }
    if (-not (Test-Path -Path $KeyFile -PathType Leaf)) { throw "the key file $KeyFile is not there" }
    if (Select-String -Path $KeyFile -Pattern 'PRIVATE KEY' -Quiet) {
        throw "$KeyFile holds a PRIVATE key: give the file of the public key (the one that ends in .pub), and keep the private one on the Mac"
    }
    Say 'ok'
}

Step 'Git for Windows' {
    if (Test-Path $git) { Say "already there: $(& $git --version)"; return }
    Install-WithWinget 'Git.Git'
}

Step 'Visual Studio Build Tools: the C++ workload and the Windows 11 SDK' {
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    $tools = $null
    if (Test-Path $vswhere) {
        $tools = & $vswhere -products '*' -latest -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    }
    $fxc = Find-Fxc
    if ($tools -and $fxc) { Say "already there: $tools; fxc.exe at $fxc"; return }
    # --override hands these words to Visual Studio's own installer: the workload for C++ and the Windows 11 SDK (22621), with what
    # the workload recommends. It is a download of several gigabytes and takes a while.
    Install-WithWinget 'Microsoft.VisualStudio.2022.BuildTools' '--passive --wait --norestart --add Microsoft.VisualStudio.Workload.VCTools --add Microsoft.VisualStudio.Component.Windows11SDK.22621 --includeRecommended'
    $fxc = Find-Fxc
    if (-not $fxc) {
        throw 'fxc.exe was not found after the install: install the "Windows 11 SDK" in the Visual Studio Installer, or set GPUI_FXC_PATH to a fxc.exe'
    }
    Say "fxc.exe at $fxc"
}

Step "Rust: rustup and the $RustToolchain toolchain, with clippy" {
    if (-not (Test-Path $rustup)) { Install-WithWinget 'Rustlang.Rustup' }
    if (-not (Test-Path $rustup)) { throw "rustup.exe is not at $rustup after the install: open a new PowerShell and look where winget put it" }
    $have = & $rustup toolchain list
    if (-not ($have | Where-Object { $_ -like "$RustToolchain*" })) {
        & $rustup toolchain install $RustToolchain --profile minimal --component clippy
        if ($LASTEXITCODE -ne 0) { throw "rustup toolchain install $RustToolchain ended with exit code $LASTEXITCODE" }
    } else {
        Say "toolchain already there: $RustToolchain"
    }
    $active = & $rustup show active-toolchain
    if (-not ($active | Where-Object { $_ -like "$RustToolchain*" })) {
        & $rustup default $RustToolchain
        if ($LASTEXITCODE -ne 0) { throw "rustup default $RustToolchain ended with exit code $LASTEXITCODE" }
    } else {
        Say "default already: $RustToolchain"
    }
}

Step 'Python 3' {
    $py = Get-Command py.exe -ErrorAction SilentlyContinue
    if ($py) {
        $said = & $py.Source -3 --version
        if ($LASTEXITCODE -eq 0) { Say "already there: $said"; return }
    }
    Install-WithWinget 'Python.Python.3.12'
}

Step 'Long paths on, for Windows and for git' {
    $key = 'HKLM:\SYSTEM\CurrentControlSet\Control\FileSystem'
    $now = Get-ItemProperty -Path $key -Name LongPathsEnabled -ErrorAction SilentlyContinue
    if ($now -and $now.LongPathsEnabled -eq 1) {
        Say 'Windows: already on'
    } else {
        New-ItemProperty -Path $key -Name LongPathsEnabled -Value 1 -PropertyType DWord -Force | Out-Null
        Say 'Windows: turned on'
    }
    if (Test-Path $git) {
        $said = & $git config --system --get core.longpaths
        if ($said -eq 'true') {
            Say 'git: already on'
        } else {
            & $git config --system core.longpaths true
            Say 'git: turned on'
        }
    } else {
        Say 'git is not installed (see above): its long paths are not set'
    }
}

Step 'OpenSSH Server: installed, started, started at every boot, port 22 open on Private and Domain networks' {
    $cap = Get-WindowsCapability -Online -Name 'OpenSSH.Server*' | Select-Object -First 1
    if (-not $cap) { throw 'Windows has no OpenSSH.Server capability to install' }
    if ($cap.State -eq 'Installed') {
        Say 'already installed'
    } else {
        Add-WindowsCapability -Online -Name $cap.Name | Out-Null
        Say 'installed'
    }
    Set-Service -Name sshd -StartupType Automatic
    if ((Get-Service -Name sshd).Status -ne 'Running') { Start-Service -Name sshd; Say 'started' } else { Say 'already running' }
    $rule = Get-NetFirewallRule -Name 'OpenSSH-Server-In-TCP' -ErrorAction SilentlyContinue
    if ($rule) {
        # Windows makes a rule of this name itself when it adds the OpenSSH capability, for the networks that it chooses. A rule that is there is not changed (it may be a choice
        # of the person): the output says which networks it is open on, and what to type when this PC is on a network that is not one of them.
        Say "firewall: the rule is already there and is left as it is; it is open on: $($rule.Profile)"
        Say 'firewall: ssh reaches this PC on a network of those kinds only (Any is every kind). To see the kind of each network of this PC, type: Get-NetConnectionProfile'
        Say "firewall: to make one network a Private one, type: Set-NetConnectionProfile -InterfaceAlias 'NAME' -NetworkCategory Private   (NAME is the InterfaceAlias that Get-NetConnectionProfile shows)"
    } else {
        # A PC that is taken to a cafe or a hotel is on a Public network there, and does not answer ssh: the rule is for the networks of a home, a workplace and a domain.
        New-NetFirewallRule -Name 'OpenSSH-Server-In-TCP' -DisplayName 'OpenSSH Server (sshd)' -Enabled True -Direction Inbound -Protocol TCP -Action Allow -LocalPort 22 -Profile Private,Domain | Out-Null
        Say 'firewall: the rule was made, open on Private and Domain networks and not on Public ones'
        Say 'firewall: a network that Windows calls Public is made a Private one with: Set-NetConnectionProfile -InterfaceAlias ''NAME'' -NetworkCategory Private   (see the networks with: Get-NetConnectionProfile)'
    }
}

Step 'ssh logs in to Windows PowerShell' {
    $key = 'HKLM:\SOFTWARE\OpenSSH'
    $want = Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
    if (-not (Test-Path $key)) { New-Item -Path $key -Force | Out-Null }
    $now = (Get-ItemProperty -Path $key -Name DefaultShell -ErrorAction SilentlyContinue).DefaultShell
    if ($now -eq $want) {
        Say 'already so'
    } else {
        New-ItemProperty -Path $key -Name DefaultShell -Value $want -PropertyType String -Force | Out-Null
        Say "set to $want"
    }
}

Step 'The public key of the file may log in' {
    # An account of the Administrators group takes its keys from this one file (the default sshd_config says so), not from its own .ssh folder.
    $lines = @(Get-Content -Path $KeyFile | Where-Object { $_ -match '^(ssh-|ecdsa-|sk-)' })
    if ($lines.Count -eq 0) { throw "$KeyFile has no line of a public key (a line that begins ssh-ed25519, ssh-rsa, ecdsa-...)" }
    $dir = Join-Path $env:ProgramData 'ssh'
    if (-not (Test-Path $dir)) { New-Item -Path $dir -ItemType Directory -Force | Out-Null }
    $file = Join-Path $dir 'administrators_authorized_keys'
    $have = @()
    if (Test-Path $file) { $have = @(Get-Content -Path $file) }
    $new = @($lines | Where-Object { $have -notcontains $_ })
    if ($new.Count -eq 0) {
        Say 'already there: every key of the file is in administrators_authorized_keys'
    } else {
        Add-Content -Path $file -Value $new -Encoding ascii
        Say "added $($new.Count) key(s) to administrators_authorized_keys"
    }
    # sshd refuses the file unless only Administrators and SYSTEM may touch it. The groups are given by their SIDs, which no language changes.
    & icacls.exe $file /inheritance:r /grant '*S-1-5-32-544:F' /grant '*S-1-5-18:F' | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "icacls ended with exit code $LASTEXITCODE" }
}

Write-Host ''
Write-Host '== What the PC has now'
if (Test-Path $git) { Say (& $git --version) } else { Say 'git: NOT THERE' }
if (Test-Path $rustup) { Say ("rust: " + ((& $rustup show active-toolchain) -join ' ')) } else { Say 'rust: NOT THERE' }
$fxcNow = Find-Fxc
if ($fxcNow) { Say "fxc.exe: $fxcNow" } else { Say 'fxc.exe: NOT THERE' }
$sshd = Get-Service -Name sshd -ErrorAction SilentlyContinue
if ($sshd) { Say "sshd: $($sshd.Status), starts $($sshd.StartType)" } else { Say 'sshd: NOT THERE' }
# A CI job that says `shell: bash` finds the first bash on the PATH. Windows has its own bash.exe in System32 (the launcher of WSL), and
# when that one comes first the job fails; Git's bash must come before it.
$firstBash = Get-Command bash.exe -ErrorAction SilentlyContinue | Select-Object -First 1
if ($firstBash -and $firstBash.Source -like "$env:SystemRoot\System32\*") {
    Say 'NOTE: bash.exe resolves to the one in System32 (WSL). For a CI job, put C:\Program Files\Git\bin before System32 in the PATH of the machine.'
}
if ($script:RestartNeeded) { Say 'A restart is wanted (the Build Tools asked for it): restart before the first build.' }

if ($script:Failed.Count -gt 0) {
    Write-Host ''
    Write-Host ("FAILED steps: " + ($script:Failed -join '; ') + ". Read what each said above, mend it, and run this again: the steps that are done say so.") -ForegroundColor Red
    exit 1
}
Write-Host ''
Write-Host 'All steps are done. From the Mac: ssh YOURNAME@THIS-PC  (it opens Windows PowerShell).'
exit 0
