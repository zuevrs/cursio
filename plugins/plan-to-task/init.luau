-- Plan to Task: a line of the menu of a message (`[[message_actions]]` in plugin.toml, and the guide, "Rewrite the draft or run a line on a message").
--
-- Cursio calls `act_task(input)` when a person picks `Task draft from this plan` on a message of the agent, or on the words selected in one. It is given those words and nothing else of the Thread:
--
--   input = { api = 1, action = "task", on = "message" | "selection", role = "agent", text = "...", cut = false }
--
-- `text` is the Markdown that the agent wrote. The function returns the words of a task draft, or `{ text = ..., note = ... }` with a line that says what it did, or `{ note = ... }` where it finds no steps. The
-- words are shown to the person first, with where they go (`to = "new_thread"`: the field of a new Thread, unsent); this code cannot send them, write a file or start a program.
--
-- With `on = "selection"` the words are what was selected in the drawn message, and a list that the window drew gives its steps back without their markers: two or more lines with no marker among them
-- are the steps of the task, one each.

local MAX_TITLE = 90

local function trim(text)
    return (text:gsub("^%s+", ""):gsub("%s+$", ""))
end

-- The first `most` bytes of some words, ended where a letter ends (a byte of 10xxxxxx goes on with the letter before it, so a letter of Cyrillic is never cut in two).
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

-- The words of a line of a list, without its marker (`1.`, `-`, `*`, `[ ]`, `[x]`) and the marks of emphasis round them.
local function item_words(line)
    local words = line:gsub("^%s*[%-%*]%s+", ""):gsub("^%s*%d+[%.%)]%s+", ""):gsub("^%[[ xX]%]%s*", "")
    words = words:gsub("%*%*", "")
    return trim(words)
end

local function is_item(line)
    return line:match("^%s*[%-%*]%s+%S") ~= nil or line:match("^%s*%d+[%.%)]%s+%S") ~= nil
end

-- The words of a step as a drawn list gives them back, when a selection of them has lost the markers that Markdown has: a bullet of the window, a box or a number may still be in front.
local BULLETS = { "\u{2022}", "\u{25e6}", "\u{25aa}", "\u{2023}" }

local function bare_words(line)
    local words = item_words(line)
    for _, bullet in ipairs(BULLETS) do
        if words:sub(1, #bullet) == bullet then
            words = trim(words:sub(#bullet + 1))
        end
    end
    return words
end

-- A heading, `## Plan: fix the cache`, as a title; nil for a line that is no heading.
local function heading_words(line)
    local words = line:match("^%s*#+%s+(.-)%s*$")
    if not words then
        return nil
    end
    return trim((words:gsub("^[Pp]lan:?%s*", "")))
end

-- The lines of some words that are not code, not blank and not a heading: what is left to be steps when a selection has no markers.
local function loose_lines(text)
    local lines, fenced = {}, false
    for raw in (text .. "\n"):gmatch("(.-)\r?\n") do
        local line = trim(raw)
        if raw:match("^%s*```") then
            fenced = not fenced
        elseif not fenced and line ~= "" and not heading_words(line) then
            lines[#lines + 1] = line
        end
    end
    return lines
end

function act_task(input)
    local title, steps, context = nil, {}, {}
    local heading = nil
    local fenced = false
    for raw in (input.text .. "\n"):gmatch("(.-)\r?\n") do
        local line = trim(raw)
        if raw:match("^%s*```") then
            fenced = not fenced
        elseif fenced or line == "" then
            -- Code and blank lines are not steps.
        elseif not title and heading_words(line) then
            title = heading_words(line)
            heading = title
        elseif is_item(raw) then
            steps[#steps + 1] = item_words(raw)
        elseif not title then
            title = trim((line:gsub("[:%.]+$", "")))
        elseif #context < 3 then
            context[#context + 1] = line
        end
    end
    -- Words that were selected in a list as the window draws it come without the markers of a list, so nothing in them says "step". Two or more lines of a selection are the steps then, one line each;
    -- a whole message, and one line, are not read so.
    if #steps == 0 and input.on == "selection" then
        for _, line in ipairs(loose_lines(input.text)) do
            local words = bare_words(line)
            if words ~= "" then
                steps[#steps + 1] = words
            end
        end
        if #steps < 2 then
            steps = {}
        end
        title, context = heading, {}
    end
    if #steps == 0 then
        return { note = "no steps (a list) were found in these words" }
    end
    local out = { "Task: " .. head(title or steps[1], MAX_TITLE), "", "Steps:" }
    for _, step in ipairs(steps) do
        out[#out + 1] = "- [ ] " .. step
    end
    if #context > 0 then
        out[#out + 1] = ""
        out[#out + 1] = "Context:"
        for _, line in ipairs(context) do
            out[#out + 1] = "> " .. line
        end
    end
    return { text = table.concat(out, "\n"), note = #steps .. " steps" }
end
