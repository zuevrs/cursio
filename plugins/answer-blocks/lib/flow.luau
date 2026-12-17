-- `flow`: boxes and arrows, drawn as a diagram. Each line of the source is a chain of boxes with `->` between them, and the words after a `:` say what the last arrow is for; a line `direction: right`
-- sets the boxes in a row instead of a column:
--   direction: right
--   Agent -> Plugin : asks
--   Plugin -> Thread
-- A box is the words between the arrows. The code answers nil when the source has no arrow, and the block stays as code.
local flow = {}

local function trim(text)
    return (string.gsub(text, "^%s*(.-)%s*$", "%1"))
end

-- The words between the `->` of a line, trimmed, and none that is empty.
local function boxes_of(chain)
    local boxes = {}
    local from = 1
    while true do
        local arrow = string.find(chain, "->", from, true)
        local piece = trim(string.sub(chain, from, (arrow or #chain + 1) - 1))
        if piece ~= "" then
            table.insert(boxes, piece)
        end
        if arrow == nil then
            return boxes
        end
        from = arrow + 2
    end
end

function flow.draw(source)
    local nodes, known, edges, direction = {}, {}, {}, "down"
    for line in string.gmatch(source, "[^\r\n]+") do
        local word = string.match(line, "^%s*direction%s*:%s*(%a+)%s*$")
        if word ~= nil then
            direction = string.lower(word) == "right" and "right" or "down"
        else
            local colon = string.find(line, ":", 1, true)
            local chain = colon and string.sub(line, 1, colon - 1) or line
            local label = colon and trim(string.sub(line, colon + 1)) or ""
            local boxes = boxes_of(chain)
            for at, box in ipairs(boxes) do
                if not known[box] then
                    known[box] = true
                    table.insert(nodes, box)
                end
                if at > 1 then
                    local edge = { boxes[at - 1], box }
                    if at == #boxes and label ~= "" then
                        edge[3] = label
                    end
                    table.insert(edges, edge)
                end
            end
        end
    end
    if #edges == 0 then
        return nil
    end
    return ui.col{ ui.diagram{ nodes = nodes, edges = edges, direction = direction } }
end

return flow
