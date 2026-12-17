-- Answer Blocks: three kinds of fenced block in an answer drawn in place of their code. The window asks `block_<lang>` once for a block that is closed, with
-- `{ lang = "metrics", source = "...", status = "closed" }`, and takes a document for the answer, or nil to leave the block as code. The source is only text: it is read here as data and never run,
-- and Show original and Copy original of the block are the window's own.
local metrics = require("lib/metrics")
local tests = require("lib/tests")
local flow = require("lib/flow")

function block_metrics(request)
    return metrics.draw(request.source)
end

function block_tests(request)
    return tests.draw(request.source)
end

function block_flow(request)
    return flow.draw(request.source)
end
