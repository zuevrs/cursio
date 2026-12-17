-- Thread Layouts: a whole alternate layout for the messages of a Thread (`[messages]` in plugin.toml, and the guide, "Draw the messages of a Thread").
--
-- Cursio calls `render_message(subject)` when a message that is complete comes into view, and again when its words change. `subject` is the message as it is lent to a plugin, and nothing more:
--
--   subject.role   = "agent" or "user"
--   subject.agent  = "omp"            -- who is speaking, for a message of the agent, when it is known
--   subject.words  = 41               -- how many words the message has
--   subject.text   = "..."            -- its words, cut when it is long (`subject.cut` says so)
--   subject.blocks = { { index = 1, kind = "prose", text = "..." }, { index = 2, kind = "code", lang = "lua", text = "..." }, ... }
--   subject.files  = { "shot.png" }   -- the names, never the paths, of what went along with a message of the person
--
-- and returns the tree to draw: boxes, words, badges, signs, and the places where Cursio's own drawing of the whole message (`body`), or of one block of it (`block`), stands. A tree has no colour, size or font
-- of its own: each is a step of the scale that Cursio keeps, in the colours of the theme in use. It cannot be pressed, typed in or put over anything, so Cursio's buttons, its questions and its warnings are never
-- in it, and the message's own words stay the message's: they are selected, searched and copied as they were said, whatever is set round them.

-- A message that has more blocks than this is drawn whole, so that the tree stays well inside the 160 nodes that a tree may have.
local MOST_BLOCKS = 40

local function count_of(number, one, many)
    return number .. " " .. (number == 1 and one or many)
end

-- The line over an answer: who said it, and how long it is.
local function head_of(subject)
    local kids = {}
    kids[#kids + 1] = { kind = "icon", name = "agent", ink = "accent" }
    if subject.agent then
        kids[#kids + 1] = { kind = "text", text = subject.agent, style = "small", weight = "strong", ink = "accent" }
    end
    kids[#kids + 1] = { kind = "text", text = count_of(subject.words, "word", "words"), style = "caption", ink = "faint" }
    return { kind = "row", gap = "sm", align = "center", children = kids }
end

-- The first characters of a heading, never half of one: a heading that goes on for a page must not make the tree too big for Cursio to take.
local function short(text, most)
    local length = utf8.len(text)
    if length and length > most then
        return text:sub(1, utf8.offset(text, most + 1) - 1) .. "\u{2026}"
    end
    return text
end

-- The headings of a long answer, in one line under its head: a way to find the part that is wanted.
local function outline_of(subject)
    local names = {}
    for _, block in ipairs(subject.blocks) do
        if block.kind == "heading" and #names < 4 then
            names[#names + 1] = short(block.text, 40)
        end
    end
    if #names < 3 then
        return nil
    end
    return { kind = "text", text = table.concat(names, "  \u{b7}  "), style = "caption", ink = "dim", lines = 1 }
end

-- The answer itself, block by block in the order it was said. An answer that is cut short for a plugin, that has none of the blocks listed, or that has very many is set whole.
local function words_of(subject)
    local blocks = subject.blocks
    if subject.blocks_cut or #blocks == 0 or #blocks > MOST_BLOCKS then
        return { { kind = "body" } }
    end
    local placed = {}
    for _, block in ipairs(blocks) do
        placed[#placed + 1] = { kind = "block", index = block.index }
    end
    return placed
end

local function agent_card(subject)
    local kids = { head_of(subject), { kind = "rule" } }
    local outline = outline_of(subject)
    if outline then
        kids[#kids + 1] = outline
    end
    for _, node in ipairs(words_of(subject)) do
        kids[#kids + 1] = node
    end
    return { kind = "col", gap = "sm", pad_x = "md", pad_y = "xs", edge = "start", tone = "accent", children = kids }
end

-- What the person said: a small label over their words, and the names of the files that went along.
local function user_card(subject)
    local label = { { kind = "badge", text = "You", ink = "dim" } }
    for _, name in ipairs(subject.files) do
        label[#label + 1] = { kind = "badge", text = name, ink = "faint" }
    end
    return {
        kind = "col",
        gap = "xs",
        children = {
            { kind = "row", gap = "xs", align = "center", children = label },
            { kind = "body" },
        },
    }
end

function render_message(subject)
    if subject.role == "user" then
        return user_card(subject)
    end
    return agent_card(subject)
end
