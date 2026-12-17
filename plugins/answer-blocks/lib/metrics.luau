-- `metrics`: the numbers of a block, drawn as a chart. The source is JSON in one of two shapes:
--   { "title": "Latency", "unit": "ms", "labels": ["Mon", "Tue"], "series": [ { "name": "p50", "values": [12, 14] } ] }   a series each, with "type": "line" for a line
--   { "cpu": 42, "memory": 63 }                                                                                          a bar for each number
--   [12, 14, 11]                                                                                                         one series of numbers
-- It answers nil for what is none of these, and the block stays as code.
local json = require("lib/json")

local metrics = {}

local function text_of(value)
    if type(value) == "string" then
        return value
    end
    return nil
end

-- The words of a label of the chart: a text or a number, and nothing for any other value.
local function label_of(value)
    if type(value) == "string" or type(value) == "number" then
        return tostring(value)
    end
    return ""
end

-- A value that is no number is a gap in the chart, and `false` is how a list says so.
local function number_or_gap(value)
    if type(value) == "number" then
        return value
    end
    return false
end

local function values_of(list)
    local values = {}
    for at, value in ipairs(list) do
        values[at] = number_or_gap(value)
    end
    return values
end

local function series_of(list)
    local out = {}
    for _, one in ipairs(list) do
        if type(one) ~= "table" or type(one.values) ~= "table" then
            return nil
        end
        table.insert(out, { name = text_of(one.name) or "", values = values_of(one.values) })
    end
    return out
end

-- The numbers of an object, by the order of its keys: one series, with the keys for its labels.
local function bars_of(object, order)
    local labels, values = {}, {}
    for _, key in ipairs(order[object] or {}) do
        if type(object[key]) == "number" then
            table.insert(labels, key)
            table.insert(values, object[key])
        end
    end
    if #values == 0 then
        return nil
    end
    return { { name = "", values = values } }, labels
end

-- Whether any series has a number in it: a chart of gaps has nothing to show.
local function has_numbers(series)
    for _, one in ipairs(series) do
        for _, value in ipairs(one.values) do
            if type(value) == "number" then
                return true
            end
        end
    end
    return false
end

function metrics.draw(source)
    local data, order = json.decode(source)
    if type(data) ~= "table" then
        return nil
    end
    local title, unit = text_of(data.title), text_of(data.unit) or ""
    local series, labels
    if order[data] == nil then
        -- A list: one series, with no labels.
        series, labels = { { name = "", values = values_of(data) } }, {}
    elseif type(data.series) == "table" then
        series = series_of(data.series)
        labels = {}
        if type(data.labels) == "table" then
            for _, label in ipairs(data.labels) do
                table.insert(labels, label_of(label))
            end
        end
    else
        series, labels = bars_of(data, order)
    end
    if series == nil or not has_numbers(series) then
        return nil
    end
    local chart = ui.chart{ type = data.type == "line" and "line" or "bar", labels = labels, series = series, unit = unit }
    if title == nil or title == "" then
        return ui.col{ chart }
    end
    return ui.col{ ui.text(title), chart }
end

return metrics
