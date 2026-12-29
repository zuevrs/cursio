-- The builders of `ui`: one function for each kind of node of a plugin's document. `ui.rs` runs this when a VM opens, before the sandbox closes, with the
-- kinds of node and the property that a plain string stands for in each kind that has one.
--
--   ui.col{ gap = 8, ui.text("Build"), ui.button{ id = "go", label = "Run" } }
--
-- is the node { k = "col", p = { gap = 8 }, c = { ... } }. In the table a builder takes, a name is a property of the node (`id` is the node's own, not a
-- property) and the entries from 1 on are its children. A string stands for the property that the kind shows as its face (`ui.text("Hi")`). A child is a node,
-- a list of children (its entries are put in its place) or `false` (left out, so that `cond and ui.text("x")` works). A mistake is raised at the line of the plugin
-- that made it. What the nodes add up to (ids, how many, how much text) is checked when the document is handed over (`document.rs`), not here.
local kinds, faces = ...

local type, error, next, pairs, ipairs, rawget, tostring = type, error, next, pairs, ipairs, rawget, tostring

-- A table with a kind is a node.
local function is_node(value)
    return type(value) == "table" and type(rawget(value, "k")) == "string"
end

-- What a value is called in a message.
local function describe(value)
    if value == nil then
        return "nil"
    end
    if value == true then
        return "true"
    end
    return "a " .. type(value)
end

-- The length of the list in `items` (its keys from 1 on), or nil and what is wrong with it. Names are allowed beside the list where `names` says so.
local function shape(items, names)
    local top = 0
    for key in pairs(items) do
        if type(key) == "number" then
            if key < 1 or key % 1 ~= 0 then
                return nil, "a key that is not a position from 1 (" .. tostring(key) .. ")"
            end
            if key > top then
                top = key
            end
        elseif not (names and type(key) == "string") then
            return nil, "the entry " .. tostring(key) .. " is not a position"
        end
    end
    for at = 1, top do
        if rawget(items, at) == nil then
            return nil, "item " .. at .. " is missing (a nil among the children?)"
        end
    end
    return top
end

-- Puts what `entry` stands for at the end of `into`: a node, the entries of a list (to any depth) or nothing for false. Returns nil, or why it cannot be a child.
local function adopt(into, entry, where)
    if entry == false then
        return nil
    end
    if type(entry) ~= "table" then
        return where .. " is " .. describe(entry) .. ", and a child is a node (ui.text(\"...\") makes words)"
    end
    if is_node(entry) then
        into[#into + 1] = entry
        return nil
    end
    local length, why = shape(entry, false)
    if length == nil then
        return where .. " is a table that is neither a node made by ui.* nor a list of children: " .. why
    end
    for at = 1, length do
        local refused = adopt(into, entry[at], where .. "." .. at)
        if refused then
            return refused
        end
    end
    return nil
end

local function builder(kind, face)
    local name = "ui." .. kind
    return function(argument)
        local props, children, id = {}, {}, nil
        if type(argument) == "string" then
            if face == nil then
                error(name .. " takes a table of properties and children, not text", 2)
            end
            props[face] = argument
        elseif type(argument) == "table" then
            local length, why = shape(argument, true)
            if length == nil then
                error(name .. ": " .. why, 2)
            end
            for key, value in pairs(argument) do
                if type(key) == "string" then
                    if key == "id" then
                        if type(value) ~= "string" then
                            error(name .. ": id is " .. describe(value) .. ", and an id is text", 2)
                        end
                        id = value
                    else
                        props[key] = value
                    end
                end
            end
            for at = 1, length do
                local refused = adopt(children, argument[at], "child " .. at)
                if refused then
                    error(name .. ": " .. refused, 2)
                end
            end
        elseif argument ~= nil then
            error(name .. " takes a table, or text for a kind that shows words; it was given " .. describe(argument), 2)
        end
        local node = { k = kind }
        if id ~= nil then
            node.id = id
        end
        if next(props) ~= nil then
            node.p = props
        end
        if #children > 0 then
            node.c = children
        end
        return node
    end
end

local ui = {}
for _, kind in ipairs(kinds) do
    ui[kind] = builder(kind, faces[kind])
end
return ui
