# Recognizes the wave files of a list with one desktop recognizer that Windows has installed, through `System.Speech`
# (the managed face of SAPI, the engine behind Windows' own dictation), and prints one JSON line for each.
#
#   powershell -NoProfile -NonInteractive -ExecutionPolicy Bypass -File windows_sapi.ps1 -Recognizer MS-1033-80-DESK -List files.txt
#
# It is started by `windows_sapi.py` and by nothing else. What it never does: open a microphone (the input is a file, always),
# use Windows' online speech service, install a recognizer or language, change a setting, or write a file. A recognizer that
# is not installed is `unavailable`, with the reason; a file that fails is one `error` line and the run goes on.
#
# Lines it prints (UTF-8, one JSON object each):
#   {"type":"ready","recognizer":ID,"name":TEXT,"culture":TAG,"assembly":PATH,"load_ms":N}
#   {"type":"unavailable","reason":TEXT}                                  (instead of "ready", then it ends)
#   {"type":"sample","index":N,"status":"ok"|"error","text":TEXT,"first_partial_ms":null,"final_ms":N,"partials":0,"error":TEXT}
# The recognizer streams hypotheses while it listens; this helper reports only the final words, so the first partial is null.
#
# `-FunctionsOnly` defines the functions and stops, so that the way a file is read can be tried against an engine made up for the test.
param(
    [string]$Recognizer,
    [string]$List,
    [switch]$FunctionsOnly
)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding($false)

function Emit($item) {
    [Console]::Out.WriteLine(($item | ConvertTo-Json -Compress -Depth 4))
    [Console]::Out.Flush()
}

function FirstLine($problem) {
    # The reason of a call into the recognizer is the innermost message; the outer ones only say which call it was.
    $cause = $problem.Exception
    while ($null -ne $cause.InnerException) { $cause = $cause.InnerException }
    $text = ("$($cause.Message)" -split "`r?`n")[0]
    if ($text.Length -gt 300) { $text = $text.Substring(0, 300) }
    return $text
}

# The words of one wave file, as the engine hears them. One call of `Recognize` gives one phrase, and a pause ends a phrase, so it
# is asked again until the engine has read the whole file. An answer of null is the end of the file or a stretch that the engine
# rejected: only a position that has read to the end, or one that has stopped moving, says that the file is over.
function ClipText($engine, $file) {
    # The corpus is 16 kHz, mono, 16 bit with a 44-byte header: 32000 bytes of audio for each second.
    # (0.0, not 0: with a whole number PowerShell picks the overload of whole numbers and a tenth of a second becomes none.)
    $seconds = [math]::Max(0.0, ((Get-Item -LiteralPath $file).Length - 44) / 32000.0)
    $engine.SetInputToWaveFile($file)
    $words = New-Object System.Collections.Generic.List[string]
    $progress = [TimeSpan]::MinValue
    for ($phrase = 0; $phrase -lt 200; $phrase++) {
        try {
            $result = $engine.Recognize()
        } catch {
            # A failure of the first call is the file's; one after words were heard is only the end of the stream.
            if ($phrase -eq 0) { throw }
            break
        }
        if ($null -ne $result -and $result.Text) { $words.Add($result.Text) }
        try { $position = $engine.AudioPosition } catch { $position = $null }
        if ($null -eq $position) {
            if ($null -eq $result) { break }
            continue
        }
        if ($position.TotalSeconds -ge $seconds - 0.05) { break }
        if ($null -eq $result -and $position -le $progress) { break }
        $progress = $position
    }
    return ($words -join ' ').Trim()
}

if ($FunctionsOnly) { return }
if (-not $Recognizer -or -not $List) {
    Emit @{ type = 'unavailable'; reason = 'no recognizer or list of files was given' }
    exit 2
}

$began = [Diagnostics.Stopwatch]::StartNew()
$engine = $null
try {
    Add-Type -AssemblyName System.Speech
    $info = [System.Speech.Recognition.SpeechRecognitionEngine]::InstalledRecognizers() | Where-Object { $_.Id -eq $Recognizer } | Select-Object -First 1
    if ($null -eq $info) {
        Emit @{ type = 'unavailable'; reason = "Windows does not list the recognizer $Recognizer" }
        exit 0
    }
    $engine = New-Object System.Speech.Recognition.SpeechRecognitionEngine($info)
    # Free speech: the dictation grammar and nothing else, never a list of phrases.
    $engine.LoadGrammar((New-Object System.Speech.Recognition.DictationGrammar))
    # No limit on the silence or the noise at the start of a clip: a clip with a long lead must not end before the words.
    $engine.InitialSilenceTimeout = [TimeSpan]::Zero
    $engine.BabbleTimeout = [TimeSpan]::Zero
    Emit @{
        type = 'ready'; recognizer = $info.Id; name = $info.Description; culture = $info.Culture.Name
        assembly = [System.Speech.Recognition.SpeechRecognitionEngine].Assembly.Location; load_ms = [math]::Round($began.Elapsed.TotalMilliseconds, 1)
    }
} catch {
    Emit @{ type = 'unavailable'; reason = "the recognizer did not get ready: $(FirstLine $_)" }
    exit 0
}

$paths = @(Get-Content -LiteralPath $List -Encoding UTF8 | Where-Object { $_.Trim() })
for ($index = 0; $index -lt $paths.Count; $index++) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $line = @{ type = 'sample'; index = $index; first_partial_ms = $null; partials = 0 }
    try {
        $file = $paths[$index].Trim()
        $line.text = ClipText $engine $file
        $line.status = 'ok'
    } catch {
        $line.status = 'error'
        $line.text = ''
        $line.error = FirstLine $_
    }
    $line.final_ms = [math]::Round($clock.Elapsed.TotalMilliseconds, 1)
    Emit $line
}
try { $engine.Dispose() } catch { }
