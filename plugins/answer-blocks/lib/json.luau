-- A small reader of JSON. A block's source is text that the code reads as data: nothing in it is run, and what comes out is a table. It reads objects, lists, text, numbers, true, false and null;
-- it goes no deeper than DEPTH, and it answers nil and why for anything else, so that a block that is not JSON stays as code. A table has no order, so `decode` gives the keys of every object
-- in the order of the source beside the value, in a table that has the object for a key.
local json = {}

local DEPTH = 12
local ESCAPES = { ['"'] = '"', ["\\"] = "\\", ["/"] = "/", b = "\b", f = "\f", n = "\n", r = "\r", t = "\t" }

-- What `null` is when it is read: a table that is no value of its own, so that a list that has a null in it has no hole.
json.null = {}

local function skip(text, at)
    local _, stop = string.find(text, "^[ \t\r\n]*", at)
    return stop + 1
end

-- The text that begins at the quote `at`, and where it ends; or nil and why.
local function read_text(text, at)
    local parts = {}
    local from = at + 1
    while true do
        local stop = string.find(text, '["\\]', from)
        if stop == nil then
            return nil, "a text is not closed"
        end
        table.insert(parts, string.sub(text, from, stop - 1))
        if string.sub(text, stop, stop) == '"' then
            return table.concat(parts), stop + 1
        end
        local letter = string.sub(text, stop + 1, stop + 1)
        if ESCAPES[letter] ~= nil then
            table.insert(parts, ESCAPES[letter])
            from = stop + 2
        elseif letter == "u" then
            local hex = string.match(text, "^%x%x%x%x", stop + 2)
            if hex == nil then
                return nil, "a \\u escape needs four digits"
            end
            local code = tonumber(hex, 16)
            if code >= 0xD800 and code <= 0xDFFF then
                code = 0xFFFD
            end
            table.insert(parts, utf8.char(code))
            from = stop + 6
        else
            return nil, "a text has an escape that JSON does not have"
        end
    end
end

local read

-- A list or an object: `open` is its first letter. Returns the value and where it ends, or nil and why.
local function read_group(text, at, depth, open, order)
    local close = open == "[" and "]" or "}"
    local out = {}
    local count = 0
    if open == "{" then
        order[out] = {}
    end
    at = skip(text, at + 1)
    if string.sub(text, at, at) == close then
        return out, at + 1
    end
    while true do
        at = skip(text, at)
        local key = nil
        if open == "{" then
            if string.sub(text, at, at) ~= '"' then
                return nil, "a key is not a text"
            end
            local named, after_key = read_text(text, at)
            if named == nil then
                return nil, after_key
            end
            key = named
            at = skip(text, after_key)
            if string.sub(text, at, at) ~= ":" then
                return nil, "a key has no ':' after it"
            end
            at = at + 1
        end
        local value, after = read(text, at, depth + 1, order)
        if type(after) ~= "number" then
            return nil, after
        end
        count = count + 1
        if open == "[" then
            out[count] = value
        else
            if out[key] == nil then
                table.insert(order[out], key)
            end
            out[key] = value
        end
        at = skip(text, after)
        local here = string.sub(text, at, at)
        if here == "," then
            at = at + 1
        elseif here == close then
            return out, at + 1
        else
            return nil, "a ',' or a '" .. close .. "' was expected"
        end
    end
end

-- A value that begins at `at`, and where it ends; or nil and why (the second is then a text, and a number is never a reason).
function read(text, at, depth, order)
    if depth > DEPTH then
        return nil, "the data is nested too deep"
    end
    at = skip(text, at)
    local letter = string.sub(text, at, at)
    if letter == "{" or letter == "[" then
        return read_group(text, at, depth, letter, order)
    elseif letter == '"' then
        return read_text(text, at)
    elseif string.sub(text, at, at + 3) == "true" then
        return true, at + 4
    elseif string.sub(text, at, at + 4) == "false" then
        return false, at + 5
    elseif string.sub(text, at, at + 3) == "null" then
        return json.null, at + 4
    end
    local number = string.match(text, "^-?%d+%.?%d*[eE]?[+-]?%d*", at)
    if number ~= nil and number ~= "" and tonumber(number) ~= nil then
        return tonumber(number), at + #number
    end
    return nil, "something here is not JSON"
end

-- The value that `text` says and the order of the keys of its objects, or nil and why.
function json.decode(text)
    local order = {}
    local value, after = read(text, 1, 1, order)
    if type(after) ~= "number" then
        return nil, after
    end
    if skip(text, after) <= #text then
        return nil, "there is more after the data"
    end
    return value, order
end

return json
