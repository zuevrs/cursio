-- Waiting Board: a section under the lanes of the Board with the Threads that wait for you, the one that has waited longest first.
--
-- The window calls `board_waiting` with a picture of the Threads that the Board shows now (only agents of this window, as the Board draws them): the id that the window made for each (`t12`), its
-- title, its project, how it stands and for how long, and its panes. This answers with a document that names those Threads by their ids. The window draws the rows and opens them: a press brings the
-- pane that the row names, the one that asks. Nothing here can open, send or read anything.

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

function board_waiting(ctx)
    local waiting = {}
    for at, thread in ipairs(ctx.threads) do
        if thread.state == "waiting" then
            thread.at = at
            waiting[#waiting + 1] = thread
        end
    end
    -- The longest wait first, and the order of the window where two have waited alike.
    table.sort(waiting, function(left, right)
        local a, b = left.minutes or 0, right.minutes or 0
        if a ~= b then
            return a > b
        end
        return left.at < right.at
    end)

    local items = {}
    for _, thread in ipairs(waiting) do
        items[#items + 1] = { thread = thread.id, pane = waiting_pane(thread), note = thread.project_name, badge = age(thread.minutes), tone = "warn" }
    end
    return { items = items, empty = "nothing waits" }
end
