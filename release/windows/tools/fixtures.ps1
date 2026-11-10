<#
  fixtures.ps1 - what a scene may ask scene.ps1 to put into its world before the app starts: a line `#@ fixture NAME` in the scene, any number of them, applied
  in the order they stand. scene.ps1 dot-sources this file and calls Apply-Fixture with the folders of the world; nothing is written outside them. Windows
  PowerShell 5.1, no module, ASCII only (the PC reads a file with no byte-order mark in its own code page): a name that is not ASCII is made from code points.

    tree     the project holds a deep folder, a very long name, a name with an emoji, a name in kanji and names with spaces, all of them committed
    kinds    the project holds one change of each kind: modified (src\main.rs), added (src\new.rs, staged), deleted (docs\notes.txt) and renamed
             (src\lib.rs to src\library.rs, staged)
    update   Cursio's own folder holds the answer of the daily look for updates: a newer version, answered a moment ago, so that nothing is asked of the network
             (the scene says `#@ env CURSIO_RELEASE_REPO=OWNER/NAME`, which the About page wants before it says a newer version)
#>

function Write-Utf8([string]$path, [string]$text) {
    $folder = Split-Path -Parent $path
    if ($folder -and -not (Test-Path -LiteralPath $folder)) { New-Item -ItemType Directory -Force -Path $folder | Out-Null }
    [System.IO.File]::WriteAllText($path, $text, (New-Object System.Text.UTF8Encoding $false))
}

# One git command in the project of the world, told nothing of the person's own settings (as scene.ps1 makes the first commit).
function Fixture-Git([string]$git, [string]$project, [string]$world, [string]$profileHome, [string]$line) {
    $run = New-Object System.Diagnostics.ProcessStartInfo
    $run.FileName = Join-Path $git 'git.exe'
    $run.Arguments = '-c init.defaultBranch=main -c user.name=Scene -c user.email=scene@example.invalid -c commit.gpgsign=false -c core.autocrlf=false ' + $line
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
    if ($made.ExitCode -ne 0) { Fail "the fixture's git $line ended with $($made.ExitCode): $($stderrText.Result)" }
}

function Apply-Fixture([string]$name, [string]$git, [string]$project, [string]$world, [string]$profileHome, [string]$cursioHome) {
    switch ($name) {
        'tree' {
            if (-not $git) { Fail 'the fixture tree needs git, and none is on the PATH' }
            $rocket = [char]::ConvertFromUtf32(0x1F680)
            $kanji = [char]::ConvertFromUtf32(0x65E5) + [char]::ConvertFromUtf32(0x672C) + [char]::ConvertFromUtf32(0x8A9E) + [char]::ConvertFromUtf32(0x306E) + [char]::ConvertFromUtf32(0x30E1) + [char]::ConvertFromUtf32(0x30E2)
            $deep = Join-Path $project 'packages\core\src\internal\platform\windows\handlers\keyboard'
            Write-Utf8 (Join-Path $deep 'layout_translation_table.rs') "// seven folders down`n"
            Write-Utf8 (Join-Path $deep 'mod.rs') "pub mod layout_translation_table;`n"
            Write-Utf8 (Join-Path $project 'docs\a_very_long_file_name_that_goes_on_and_on_to_see_where_the_row_of_the_tree_cuts_it_off_v2_final_final.md') "long`n"
            Write-Utf8 (Join-Path $project ($rocket + ' rocket notes.txt')) "emoji`n"
            Write-Utf8 (Join-Path $project ('docs\' + $kanji + '.txt')) "kanji`n"
            Write-Utf8 (Join-Path $project 'docs\meeting notes 2026-11-10 (final) v2.txt') "spaces`n"
            Write-Utf8 (Join-Path $project 'file with spaces.txt') "spaces`n"
            # The base commit's own changes (a modified file and a new one) stay as they are: only the files above are committed, as the paths say.
            Fixture-Git $git $project $world $profileHome 'add -- packages docs *.txt'
            Fixture-Git $git $project $world $profileHome 'commit -m tree'
        }
        'kinds' {
            if (-not $git) { Fail 'the fixture kinds needs git, and none is on the PATH' }
            Fixture-Git $git $project $world $profileHome 'add -- src/new.rs'
            Fixture-Git $git $project $world $profileHome 'mv -- src/lib.rs src/library.rs'
            Remove-Item -LiteralPath (Join-Path $project 'docs\notes.txt') -Force
        }
        'update' {
            $now = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()
            Write-Utf8 (Join-Path $cursioHome 'update.json') ('{"answered":' + $now + ',"newest":"9.9.9"}')
        }
        default { Fail "a scene asked for the fixture '$name', and there is none (tree, kinds, update)" }
    }
}
