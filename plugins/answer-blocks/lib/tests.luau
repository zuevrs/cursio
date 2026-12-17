-- `tests`: the result of a run of tests, drawn as a table. Each line of the source is `result | name | time | note`, with the time and the note left out when there is none:
--   pass | parser reads a fence | 12 ms
--   fail | the plugin is refused | 3 ms | expected 2, got 3
--   skip | slow network test
-- The result is `pass`, `fail` or `skip` (`ok`, `passed`, `failed`, `error`, `skipped` and `ignored` are read as these); a line that is none of them is not a row. The code answers nil when no line is a
-- row, and the block stays as code.
local tests = {}

local ROWS = 500
local TONES = { pass = "ok", fail = "error", skip = "dim" }
local WORDS = { pass = "pass", ok = "pass", passed = "pass", fail = "fail", failed = "fail", error = "fail", skip = "skip", skipped = "skip", ignored = "skip" }

local function trim(text)
    return (string.gsub(text, "^%s*(.-)%s*$", "%1"))
end

-- The cells of a line, cut at the bars.
local function cells_of(line)
    local cells = {}
    local from = 1
    while true do
        local bar = string.find(line, "|", from, true)
        if bar == nil then
            table.insert(cells, trim(string.sub(line, from)))
            return cells
        end
        table.insert(cells, trim(string.sub(line, from, bar - 1)))
        from = bar + 1
    end
end

function tests.draw(source)
    local entries, counts, left, notes = {}, { pass = 0, fail = 0, skip = 0 }, 0, false
    for line in string.gmatch(source, "[^\r\n]+") do
        local cells = cells_of(line)
        local result = WORDS[string.lower(cells[1])]
        if result ~= nil and cells[2] ~= nil and cells[2] ~= "" then
            counts[result] = counts[result] + 1
            if #entries < ROWS then
                local note = cells[4] or ""
                notes = notes or note ~= ""
                table.insert(entries, { result = result, name = cells[2], time = cells[3] or "", note = note })
            else
                left = left + 1
            end
        end
    end
    if #entries == 0 then
        return nil
    end
    local table_of = { cols = { "Result", "Test", { label = "Time", align = "end" } } }
    if notes then
        table.insert(table_of.cols, "Note")
    end
    for _, entry in ipairs(entries) do
        local cells = { ui.badge{ text = entry.result, tone = TONES[entry.result] }, ui.text(entry.name), ui.text(entry.time) }
        if notes then
            table.insert(cells, ui.text(entry.note))
        end
        table.insert(table_of, ui.row(cells))
    end
    local summary = ui.row{
        ui.badge{ text = counts.pass .. " passed", tone = "ok" },
        ui.badge{ text = counts.fail .. " failed", tone = counts.fail > 0 and "error" or "dim" },
        ui.badge{ text = counts.skip .. " skipped", tone = "dim" },
    }
    local page = { summary, ui.table(table_of) }
    if left > 0 then
        table.insert(page, ui.text("and " .. left .. " more"))
    end
    return ui.col(page)
end

return tests
