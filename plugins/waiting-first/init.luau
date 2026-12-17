-- Waiting First: the Threads that wait for you come first, in a group for each project, with the one that has waited longest on top, and the rest of the Threads follow in groups of their projects.
--
-- The window calls `sidebar_waiting_first` with a picture of the Threads that its own list shows now: the id that the window made for each (`t12`), its title, its project, how it stands and for how
-- long, and its panes. This answers with a document that names those Threads by their ids. The window draws the rows (the dots, the titles, the keys and the search at the foot are its own), and a
-- press on a row brings the pane that the row names. Nothing here can open, send or read anything.

local function age(minutes)
    if minutes == nil then
        return nil
    elseif minutes < 60 then
        return string.format("%dm", minutes)
    end
    return string.format("%dh", math.floor(minutes / 60))
end

-- The pane that asks for something, which is where a press should land.
local function waiting_pane(thread)
    for _, pane in ipairs(thread.panes) do
        if pane.state == "waiting" then
            return pane.id
        end
    end
    return nil
end

-- The Threads in groups of their projects, a project first where it first appears.
local function by_project(threads)
    local groups, order = {}, {}
    for _, thread in ipairs(threads) do
        local key = thread.project or "none"
        local group = groups[key]
        if group == nil then
            group = { key = key, name = thread.project_name or "Other", threads = {}, longest = 0 }
            groups[key] = group
            order[#order + 1] = group
        end
        group.threads[#group.threads + 1] = thread
        group.longest = math.max(group.longest, thread.minutes or 0)
    end
    return order
end

-- The rows of Threads that wait, the longest wait first and the order of the window where it is the same.
local function waiting_rows(threads)
    table.sort(threads, function(left, right)
        local a, b = left.minutes or 0, right.minutes or 0
        if a ~= b then
            return a > b
        end
        return left.at < right.at
    end)
    local rows = {}
    for _, thread in ipairs(threads) do
        rows[#rows + 1] = { thread = thread.id, pane = waiting_pane(thread), badge = age(thread.minutes), tone = "warn" }
    end
    return rows
end

-- The rows of the other Threads: a helper stands under the Thread that began it when both are in the group.
local function other_rows(threads)
    local here, kids = {}, {}
    for _, thread in ipairs(threads) do
        here[thread.id] = true
    end
    for _, thread in ipairs(threads) do
        if thread.parent ~= nil and here[thread.parent] then
            kids[thread.parent] = kids[thread.parent] or {}
            table.insert(kids[thread.parent], thread)
        end
    end
    local placed = {}
    local function row(thread, depth)
        placed[thread.id] = true
        local items = {}
        for _, kid in ipairs(kids[thread.id] or {}) do
            if depth < 2 and not placed[kid.id] then
                items[#items + 1] = row(kid, depth + 1)
            end
        end
        return { thread = thread.id, items = #items > 0 and items or nil }
    end
    local rows = {}
    for _, thread in ipairs(threads) do
        if thread.parent == nil or not here[thread.parent] then
            rows[#rows + 1] = row(thread, 0)
        end
    end
    -- What a chain of parents that goes round left out, so that no Thread of the group is lost.
    for _, thread in ipairs(threads) do
        if not placed[thread.id] then
            rows[#rows + 1] = row(thread, 2)
        end
    end
    return rows
end

function sidebar_waiting_first(ctx)
    local waiting, rest = {}, {}
    for at, thread in ipairs(ctx.threads) do
        thread.at = at
        if thread.state == "waiting" then
            waiting[#waiting + 1] = thread
        else
            rest[#rest + 1] = thread
        end
    end

    local items = {}
    if #waiting == 0 then
        items[#items + 1] = { text = "Nothing waits for you", tone = "good" }
    else
        local groups = by_project(waiting)
        table.sort(groups, function(left, right)
            return left.longest > right.longest
        end)
        local shown = {}
        for _, group in ipairs(groups) do
            shown[#shown + 1] = { group = "waiting-" .. group.key, title = group.name, items = waiting_rows(group.threads) }
        end
        items[#items + 1] = { group = "waiting", title = "Waiting for you", items = shown }
    end

    if #rest > 0 then
        local shown = {}
        for _, group in ipairs(by_project(rest)) do
            shown[#shown + 1] = { group = "rest-" .. group.key, title = group.name, items = other_rows(group.threads) }
        end
        items[#items + 1] = { group = "rest", title = "The rest", items = shown }
    end
    return { items = items, empty = "No Threads yet" }
end
