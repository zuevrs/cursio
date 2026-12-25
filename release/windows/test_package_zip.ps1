# Windows PowerShell, without Cargo, an installer or a Cursio window.
# Load just the packaging functions. Running package.ps1 itself builds a real program.
Set-StrictMode -Version 2.0
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
$tokens = $errors = $null
$source = [Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot 'package.ps1'), [ref]$tokens, [ref]$errors)
if ($errors.Count) { throw $errors[0] }
foreach ($name in 'Fail', 'Say', 'Write-Archive', 'Save-Archive') {
    $def = $source.Find({ param($node) $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq $name }, $false)
    if (-not $def) { throw "missing $name" }
    . ([scriptblock]::Create($def.Extent.Text))
}

$ascii = [Text.Encoding]::ASCII
$when = [DateTimeOffset]::UtcNow
$ZipName = 'cursio-test-windows-x64.zip'
$Dest = Join-Path ([IO.Path]::GetTempPath()) "cursio zip $([Guid]::NewGuid().ToString('N'))"
$Stage = Join-Path $Dest 'stage'
$Zip = Join-Path $Dest $ZipName
$payload = Join-Path $Stage 'file.txt'
function Check-Pair([string]$Expected) {
    $digest = (Get-FileHash -LiteralPath $Zip -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($digest -cne $Expected -or [IO.File]::ReadAllText("$Zip.sha256") -cne ("$digest  $ZipName" + [char]10)) {
        throw 'the zip or its checksum was lost'
    }
    if (@(Get-ChildItem -LiteralPath $Dest -File -Force).Count -ne 2) { throw 'temporary files remain' }
}

[void][IO.Directory]::CreateDirectory($Stage)
try {
    [IO.File]::WriteAllText((Join-Path $Stage 'current'), 'test')
    [IO.File]::WriteAllText($payload, 'before')
    $first = Save-Archive $Zip
    Check-Pair $first
    [IO.File]::WriteAllText($payload, 'after')
    foreach ($file in $payload, $Zip, "$Zip.sha256") {
        $handle = [IO.File]::Open($file, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::None)
        try {
            $failed = $false
            try { Save-Archive $Zip } catch [IO.IOException] { $failed = $true }
            if (-not $failed) { throw "the lock on $file was ignored" }
        } finally { $handle.Dispose() }
        Check-Pair $first
        Write-Output "Kept both files with $(Split-Path -Leaf $file) locked."
    }
    $second = Save-Archive $Zip
    Check-Pair $second
    if ($first -ceq $second) { throw 'retry kept the old zip' }
    Write-Output 'Replaced both files on retry.'
} finally {
    [IO.Directory]::Delete($Dest, $true)
}
