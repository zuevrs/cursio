-- Which ground a project gets: a few projects are named by hand, and every other project gets one of the twelve scenes of plugin.toml by the letters
-- of its folder's name, so that a project keeps its ground from one day to the next and no setting is needed.
local grounds = {}

-- The id of each scene of plugin.toml, in the order that it lists them.
grounds.scenes = { "dawn", "dusk", "night", "paper", "fjord", "dunes", "harbor", "forest", "inkwash", "cloudsea", "lanterns", "city" }

-- Projects that have a ground of their own: the name of the folder, and the id of a scene.
grounds.named = { cursio = "night", docs = "paper" }

-- A number made from the letters of `text`: the same text is the same number on every run and on every computer.
local function number(text)
    local total = 0
    for at = 1, #text do
        total = (total * 31 + string.byte(text, at)) % 65521
    end
    return total
end

-- The id of the scene for `project`, a table such as { name = "api", path = "/work/api" }.
function grounds.pick(project)
    local name = string.lower(project.name or "")
    return grounds.named[name] or grounds.scenes[number(name) % #grounds.scenes + 1]
end

return grounds
