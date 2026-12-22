-- Bug Report: a rewrite of the draft (`[[draft_transforms]]` in plugin.toml, and the guide, "Rewrite the draft or run a line on a message").
--
-- Cursio calls `transform_report(input)` only when a person picks `Bug report from notes` in the menu of the field. It is given the words of the draft, or of what is selected in it, and nothing else:
--
--   input = { api = 1, transform = "report", on = "draft", text = "...", cut = false,
--             anchors = { { mark = "<one character>", kind = "file", label = "trace.txt" } } }
--
-- Each chip of the draft (a file, a picture, pasted text) stands in `text` as ONE mark, listed in `anchors`. The words that are returned must hold every mark exactly once, and Cursio puts the chip back where
-- its mark is; here the marks are put together in a line of their own. The function returns the words, or `{ text = ..., note = ... }` with a line that says what it did, or `{ note = ... }` where it has
-- nothing to make. The code has no way to read a file, send a message or start a program: it makes words, and Cursio shows them first and writes them only when the person says yes.

local MAX_SUMMARY = 100

-- The words that name a part of a report, in English and in Russian (`lower` changes the letters of ASCII only, so the Russian words are in both cases).
local STEPS = { "steps", "step", "repro", "reproduce", "\u{448}\u{430}\u{433}\u{438}", "\u{428}\u{430}\u{433}\u{438}", "\u{448}\u{430}\u{433}", "\u{428}\u{430}\u{433}" }
local EXPECTED = { "expected", "should", "\u{43e}\u{436}\u{438}\u{434}\u{430}\u{43b}", "\u{41e}\u{436}\u{438}\u{434}\u{430}\u{43b}", "\u{43e}\u{436}\u{438}\u{434}\u{430}\u{435}\u{442}\u{441}\u{44f}", "\u{41e}\u{436}\u{438}\u{434}\u{430}\u{435}\u{442}\u{441}\u{44f}" }
local ACTUAL = { "actual", "got", "instead", "happens", "result", "\u{43f}\u{43e}\u{43b}\u{443}\u{447}\u{438}\u{43b}", "\u{41f}\u{43e}\u{43b}\u{443}\u{447}\u{438}\u{43b}", "\u{43f}\u{440}\u{43e}\u{438}\u{441}\u{445}\u{43e}\u{434}\u{438}\u{442}", "\u{41f}\u{440}\u{43e}\u{438}\u{441}\u{445}\u{43e}\u{434}\u{438}\u{442}" }
local PLACE = { "env", "version", "macos", "windows", "linux", "os", "\u{432}\u{435}\u{440}\u{441}\u{438}\u{44f}", "\u{412}\u{435}\u{440}\u{441}\u{438}\u{44f}", "\u{43e}\u{43a}\u{440}\u{443}\u{436}\u{435}\u{43d}\u{438}\u{435}", "\u{41e}\u{43a}\u{440}\u{443}\u{436}\u{435}\u{43d}\u{438}\u{435}" }

local function trim(text)
    return (text:gsub("^%s+", ""):gsub("%s+$", ""))
end

-- Whether a byte goes on into a longer word: a letter or a digit of ASCII, or any byte of a letter of another script.
local function in_word(byte)
    return byte ~= nil and (byte >= 128 or (byte >= 65 and byte <= 90) or (byte >= 97 and byte <= 122) or (byte >= 48 and byte <= 57))
end

-- Whether a line begins with one of the words and the word ends there (`Expected: x` and `expected x`, not `expectation`).
local function begins(line, words)
    local low = line:lower()
    for _, word in ipairs(words) do
        if (low:sub(1, #word) == word:lower() or line:sub(1, #word) == word) and not in_word(line:byte(#word + 1)) then
            return true
        end
    end
    return false
end

-- What follows the label of a line (`Expected: it opens` is `it opens`); a line with no label is as it is.
local function after_label(line)
    local label, rest = line:match("^([^:]*):%s*(.*)$")
    if label and #label <= 32 and rest ~= "" then
        return rest
    end
    return line
end

local function is_step(line)
    return line:match("^%s*[%-%*]%s+%S") ~= nil or line:match("^%s*%d+[%.%)]%s+%S") ~= nil
end

local function step_words(line)
    local words = line:gsub("^%s*[%-%*]%s+", ""):gsub("^%s*%d+[%.%)]%s+", "")
    return trim(words)
end

-- The first `most` bytes of some words, ended where a letter ends: a byte of 10xxxxxx goes on with the letter before it, so a letter of Cyrillic is never cut in two.
local function head(words, most)
    if #words <= most then
        return words
    end
    local stop = most
    while stop > 0 do
        local next = words:byte(stop + 1)
        if next and next >= 128 and next < 192 then
            stop = stop - 1
        else
            break
        end
    end
    return trim(words:sub(1, stop)) .. "..."
end

local function section(out, title, lines)
    if #lines == 0 then
        return
    end
    out[#out + 1] = "## " .. title
    for _, line in ipairs(lines) do
        out[#out + 1] = line
    end
    out[#out + 1] = ""
end

function transform_report(input)
    local text = input.text
    -- A mark stands where a chip stood. The chips are put together in a line at the end, each once.
    local marks = {}
    for _, anchor in ipairs(input.anchors or {}) do
        marks[#marks + 1] = anchor.mark
        local at = text:find(anchor.mark, 1, true)
        if at then
            text = text:sub(1, at - 1) .. text:sub(at + #anchor.mark)
        end
    end

    local summary, steps, expected, actual, place, notes, logs = nil, {}, {}, {}, {}, {}, {}
    local fenced = false
    -- A draft can have bare carriage returns as well as pasted CRLF lines.
    text = text:gsub("\r\n?", "\n")
    for raw in (text .. "\n"):gmatch("(.-)\n") do
        local line = trim(raw)
        if raw:match("^%s*```") then
            -- A block of code or of a log goes through whole, fences and all.
            fenced = not fenced
            logs[#logs + 1] = raw
        elseif fenced then
            logs[#logs + 1] = raw
        elseif line == "" then
            -- A blank line says nothing.
        elseif begins(line, EXPECTED) then
            expected[#expected + 1] = after_label(line)
        elseif begins(line, ACTUAL) then
            actual[#actual + 1] = after_label(line)
        elseif begins(line, PLACE) and line:match("^[^:]*:") then
            place[#place + 1] = line
        elseif begins(line, STEPS) and line:match("^[^:]*:") then
            -- `Steps:` heads the list under it; `Steps: open it` is the first step.
            local rest = line:match("^[^:]*:%s*(.*)$")
            if rest ~= "" then
                steps[#steps + 1] = rest
            end
        elseif is_step(raw) then
            steps[#steps + 1] = step_words(raw)
        elseif not summary then
            summary = line
        else
            notes[#notes + 1] = line
        end
    end

    if not summary and #steps == 0 and #expected == 0 and #actual == 0 and #logs == 0 and #place == 0 and #notes == 0 then
        return { note = "there were no notes to turn into a report" }
    end

    local out = {}
    if summary then
        section(out, "Summary", { head(summary, MAX_SUMMARY) })
    end
    local numbered = {}
    for at, step in ipairs(steps) do
        numbered[at] = at .. ". " .. step
    end
    section(out, "Steps to reproduce", numbered)
    section(out, "Expected", expected)
    section(out, "Actual", actual)
    section(out, "Environment", place)
    section(out, "Notes", notes)
    section(out, "Log", logs)
    if #marks > 0 then
        section(out, "Attachments", { table.concat(marks, " ") })
    end
    while out[#out] == "" do
        out[#out] = nil
    end
    local note = #steps .. " steps, " .. (#expected > 0 and "expected" or "no expected") .. ", " .. (#actual > 0 and "actual" or "no actual")
    return { text = table.concat(out, "\n"), note = note }
end
