-- CSV Table: a viewer for .csv and .tsv files (`[[file_viewers]]` in plugin.toml, and the guide, "Open a file with your own viewer").
--
-- Cursio calls `view_table(input)` when a person chooses `Open with Table` on a file, and again after each change in the filter field. It is given the head of ONE file, as text, and what was typed:
--
--   input.file  = { name = "people.csv", ending = "csv", size = 1204, cut = false, text = "..." }
--   input.state = { filter = "ann" }     -- what is in the field with the id "filter"; nothing before the first key
--
-- and shows the document that it returns. The code has no path, cannot open another file, and cannot write or run anything: the file is a string, and the document is the only thing it makes.

local MAX_ROWS = 200 -- how many rows the document holds; the filter finds the rest
local MAX_COLS = 24

-- A cell as a trimmed string for matching.
local function trim(text)
    return (text:gsub("^%s+", ""):gsub("%s+$", ""))
end

-- Splits CSV text into rows of cells (RFC 4180): a cell in quotes may hold the delimiter, line breaks and doubled quotes. Only ASCII bytes mean anything here, so the bytes of a letter go
-- through one by one and join again, and any language comes out as it went in.
local function parse(text, delimiter)
    local rows, row, buffer = {}, {}, {}
    local comma, quote, cr, lf = delimiter:byte(), 34, 13, 10
    local quoted, seen = false, false
    local at, size = 1, #text
    local function end_cell()
        row[#row + 1] = table.concat(buffer)
        buffer = {}
    end
    -- A line with nothing on it is no row.
    local function end_row()
        if seen or #buffer > 0 or #row > 0 then
            end_cell()
            rows[#rows + 1] = row
        end
        row, buffer, seen = {}, {}, false
    end
    while at <= size do
        local byte = text:byte(at)
        if quoted then
            if byte == quote then
                if text:byte(at + 1) == quote then
                    buffer[#buffer + 1] = '"'
                    at = at + 1
                else
                    quoted = false
                end
            else
                buffer[#buffer + 1] = text:sub(at, at)
            end
        elseif byte == quote and #buffer == 0 then
            quoted, seen = true, true
        elseif byte == comma then
            end_cell()
            seen = true
        elseif byte == cr or byte == lf then
            if byte == cr and text:byte(at + 1) == lf then
                at = at + 1
            end
            end_row()
        else
            buffer[#buffer + 1] = text:sub(at, at)
            seen = true
        end
        at = at + 1
    end
    end_row()
    return rows
end

-- The lower case of a letter, for the alphabets of Latin-1, Greek and Cyrillic: `string.lower` knows ASCII only.
local function lower_of(code)
    if (code >= 65 and code <= 90) or (code >= 0xC0 and code <= 0xDE and code ~= 0xD7) or (code >= 0x391 and code <= 0x3A9) or (code >= 0x410 and code <= 0x42F) then
        return code + 32
    elseif code >= 0x400 and code <= 0x40F then
        return code + 80
    end
    return code
end

-- Text folded for a filter that does not care about capitals. Text with no letter beyond ASCII (nearly all of a table) goes by the fast way.
local function fold(text)
    if not text:find("[\128-\255]") then
        return text:lower()
    end
    local out = {}
    for _, code in utf8.codes(text) do
        out[#out + 1] = utf8.char(lower_of(code))
    end
    return table.concat(out)
end

-- Whether any cell of the row holds the words. `find` is told it is a plain search: what is typed is words, never a pattern.
local function holds(row, needle)
    for _, cell in ipairs(row) do
        if fold(cell):find(needle, 1, true) then
            return true
        end
    end
    return false
end

function view_table(input)
    local file = input.file
    local rows = parse(file.text, file.ending == "tsv" and "\t" or ",")
    -- The head of a big file ends somewhere in a row: that row is left out rather than shown half.
    if file.cut and #rows > 1 then
        rows[#rows] = nil
    end
    local head = table.remove(rows, 1) or {}
    local width = #head
    for _, row in ipairs(rows) do
        width = math.max(width, #row)
    end
    local columns = math.min(width, MAX_COLS)

    local needle = fold(trim((input.state and input.state.filter) or ""))
    local shown, found = {}, 0
    for _, row in ipairs(rows) do
        if needle == "" or holds(row, needle) then
            found = found + 1
            if #shown < MAX_ROWS then
                local cells = {}
                for at = 1, columns do
                    cells[at] = row[at] or ""
                end
                shown[#shown + 1] = cells
            end
        end
    end
    local names = {}
    for at = 1, columns do
        names[at] = head[at] or ""
    end

    local words = found .. (found == 1 and " row" or " rows")
    if needle ~= "" then
        words = found .. " of " .. #rows .. " rows match"
    end
    if found > #shown then
        words = words .. ", the first " .. #shown .. " shown"
    end
    if width > columns then
        words = words .. ", the first " .. columns .. " of " .. width .. " columns"
    end
    if file.cut then
        words = words .. ". This is the start of a bigger file (" .. file.size .. " bytes)"
    end

    -- The field has no `text` of its own: what the person types stays in it, and comes back in `input.state.filter`.
    return ui.col{
        gap = 8,
        ui.input{ id = "filter", placeholder = "Filter rows" },
        ui.text{ id = "count", text = words },
        ui.table{ id = "rows", cols = names, rows = shown },
    }
end
