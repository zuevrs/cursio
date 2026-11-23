-- Project Grounds: the empty Thread of each project gets a ground of its own.
local grounds = require("grounds")

-- The host calls this with a project, { name = "api", path = "/work/api" }, and takes the key of its ground, which is what Settings,
-- Empty Thread background, keeps for a scene: `plugin-id/scene-id`.
function ground_for(project)
    local scene = grounds.pick(project)
    return { scene = scene, key = "project-grounds/" .. scene }
end

-- What the plugin draws at load: one panel that says how the grounds are given out.
local named = {}
for project in pairs(grounds.named) do
    named[#named + 1] = project
end
table.sort(named)

local rows = {}
for _, project in ipairs(named) do
    rows[#rows + 1] = ui.item(project .. ": " .. grounds.named[project])
end

cursio.panel{
    panel = "grounds",
    doc = ui.col{
        ui.text("A ground for each project"),
        ui.list(rows),
        ui.text("Any other project gets one of: " .. table.concat(grounds.scenes, ", ")),
    },
}
