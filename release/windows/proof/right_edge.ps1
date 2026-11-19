# The program of proof 19 (see run.ps1): what a prompt that puts its time at the last column and a table in colours write to a pane, with no install and no network. It is
# no shell and no tool of the person's: it only prints, with the escape sequences that such a prompt and such a table use, and the width it prints for is the width of the pane it
# runs in.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File right_edge.ps1 TAG
#
# What it prints, in this order:
#   1. a line of 404 letters and digits (A-Z, 0-9), which the grid has to wrap by itself
#   2. four lines `PS C:\work\project> git status` with the time 12:34:56 at the last column: the first three by addressing (the cursor is saved, moved to the last column less
#      the length of the time, the time is printed, the cursor is restored; each time by another pair of sequences: ESC [ s with ESC [ u, and ESC 7 with ESC 8, the second one
#      moving by a column number (ESC [ n G) and the third by a long step to the right and back (ESC [ 999 C, ESC [ 7 D))), and the fourth by plain padding with spaces
#   3. a table of eight lines of box-drawing letters, each cell twelve columns wide, in 24-bit colours: a swatch cell for each of red, green and blue, and a row of bold, underlined
#      and both
#   4. two lines of wide letters (Japanese, fullwidth Latin and an emoji: two cells each) and the word `end`, with the time at the last column, the first by addressing and the second
#      by padding
#   5. `END-ROW4 TAG width=N`, N being the width that it printed for
param([string]$Tag = 'W0')
$ErrorActionPreference = 'Stop'
$utf8 = New-Object System.Text.UTF8Encoding $false
[Console]::OutputEncoding = $utf8
$esc = [string][char]27

# The console of a pane may be one that has to be told to take escape sequences from a program.
try {
    Add-Type -Namespace RightEdge -Name Console -MemberDefinition @'
[System.Runtime.InteropServices.DllImport("kernel32.dll")] public static extern System.IntPtr GetStdHandle(int handle);
[System.Runtime.InteropServices.DllImport("kernel32.dll")] public static extern bool GetConsoleMode(System.IntPtr handle, out uint mode);
[System.Runtime.InteropServices.DllImport("kernel32.dll")] public static extern bool SetConsoleMode(System.IntPtr handle, uint mode);
'@
    $handle = [RightEdge.Console]::GetStdHandle(-11)
    $mode = [uint32]0
    if ([RightEdge.Console]::GetConsoleMode($handle, [ref]$mode)) { [void][RightEdge.Console]::SetConsoleMode($handle, $mode -bor 4) }
} catch { }

$width = $Host.UI.RawUI.WindowSize.Width
$time = '12:34:56'
$out = [Console]::Out

# 1. letters
$letters = ''
while ($letters.Length -lt 404) { $letters += 'ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789' }
$out.Write($letters.Substring(0, 404) + "`r`n")

# 2. the prompt and its time
$prompt = 'PS C:\work\project> git status'
$column = $width - $time.Length + 1
$out.Write($prompt + $esc + '[s' + $esc + "[${column}G" + $time + $esc + '[u' + "`r`n")
$out.Write($prompt + $esc + '7' + $esc + "[${column}G" + $time + $esc + '8' + "`r`n")
$out.Write($prompt + $esc + '7' + $esc + '[999C' + $esc + "[$($time.Length - 1)D" + $time + $esc + '8' + "`r`n")
$out.Write($prompt + (' ' * ($width - $prompt.Length - $time.Length)) + $time + "`r`n")

# 3. the table
function Cell([string]$text, [int]$cells) { return ' ' + $text + (' ' * ($cells - 1 - $text.Length)) }
function Swatch([int]$r, [int]$g, [int]$b) { return $esc + "[48;2;${r};${g};${b}m" + (' ' * 12) + $esc + '[0m' }
$bar = [string][char]0x2502
$rule = [string][char]0x2500 * 12
function Rule([char]$left, [char]$mid, [char]$right) { return [string]$left + $rule + [string]$mid + $rule + [string]$mid + $rule + [string]$right }
$head = $esc + '[1;38;2;240;240;240m'
$reset = $esc + '[0m'
$out.Write((Rule ([char]0x250C) ([char]0x252C) ([char]0x2510)) + "`r`n")
$out.Write($bar + $head + (Cell 'name' 12) + $reset + $bar + $head + (Cell 'colour' 12) + $reset + $bar + $head + (Cell 'value' 12) + $reset + $bar + "`r`n")
$out.Write((Rule ([char]0x251C) ([char]0x253C) ([char]0x2524)) + "`r`n")
$out.Write($bar + $esc + '[38;2;255;0;0m' + (Cell 'red' 12) + $reset + $bar + (Swatch 255 0 0) + $bar + (Cell '255,0,0' 12) + $bar + "`r`n")
$out.Write($bar + $esc + '[38;2;0;255;0m' + (Cell 'green' 12) + $reset + $bar + (Swatch 0 255 0) + $bar + (Cell '0,255,0' 12) + $bar + "`r`n")
$out.Write($bar + $esc + '[38;2;0;0;255m' + (Cell 'blue' 12) + $reset + $bar + (Swatch 0 0 255) + $bar + (Cell '0,0,255' 12) + $bar + "`r`n")
$out.Write($bar + $esc + '[1m' + (Cell 'bold' 12) + $reset + $bar + $esc + '[4m' + (Cell 'under' 12) + $reset + $bar + $esc + '[1;4m' + (Cell 'both' 12) + $reset + $bar + "`r`n")
$out.Write((Rule ([char]0x2514) ([char]0x2534) ([char]0x2518)) + "`r`n")

# 4. wide letters: eight Japanese, three fullwidth Latin and an emoji, two cells each, then ` end`
$wide = ([string][char]0x65E5 + [char]0x672C + [char]0x8A9E + [char]0x306E + [char]0x30C6 + [char]0x30AD + [char]0x30B9 + [char]0x30C8 + [char]0xFF21 + [char]0xFF22 + [char]0xFF23 + [char]::ConvertFromUtf32(0x1F600) + ' end')
$cells = 12 * 2 + 4
$out.Write($wide + $esc + '[s' + $esc + "[${column}G" + $time + $esc + '[u' + "`r`n")
$out.Write($wide + (' ' * ($width - $cells - $time.Length)) + $time + "`r`n")

# 5. the end
$out.Write("END-ROW4 $Tag width=$width`r`n")
$out.Flush()
