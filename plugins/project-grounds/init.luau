-- Project Grounds: the empty Thread of each project gets a ground of its own.
local grounds = require("grounds")

-- The host calls this with a project, { name = "api", path = "/work/api" }, and takes the key of its ground, which is what Settings,
-- Empty Thread background, keeps for a scene: `plugin-id/scene-id`.
function ground_for(project)
    local scene = grounds.pick(project)
    return { scene = scene, key = "project-grounds/" .. scene }
end
