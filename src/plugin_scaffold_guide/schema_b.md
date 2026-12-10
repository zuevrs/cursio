# Optional: plain words for what the plugin uses; the Turn on card shows them as "Declares: ..." (declared, not enforced), but "places", which Cursio keeps (below).
capabilities = ["panes.read", "ui.rail"]
# Optional: the lowest Cursio build it runs on; Turn on refuses an older Cursio and says which one is needed.
engines = { cursio = "0.1.0-alpha.1" }
# Optional: the plugin is asked at the end of an agent's turn (`turn.check`) and may HOLD Done with a reason; it can never allow anything.
checks_turns = true

[[commands]]
id = "sync"
title = "My Plugin: Sync"
keywords = ["sync"]
description = "Optional palette subtitle"

[[rail]]
id = "status"
title = "Status"

[[panels]]
id = "overview"
title = "Overview"

[[settings]]
key = "repo"
kind = "text" # "switch" | "number" | "text" | "choice"
title = "Repository"
default = "owner/repo"
```

`capabilities` is optional: up to 24 plain words (lower case, digits, `.`, `-`, `_`, from a letter) for what the plugin uses. The Turn on card
shows them as `Declares: ...` and says they are declared, not enforced: Cursio checks none of them, so do not rely on them for safety, but one.

`places` is the word that Cursio keeps. A plugin that fills a place of the window (the chip by a pane's title, a line under a Thread's field or an item in a pane's menu with `ui.place.set`, the ground behind an empty Thread with `[[backgrounds]]`)
must have written `capabilities = ["places"]`: without it `ui.place.set` is refused with `permission_denied` (taking one away too) and its scenes are left out. The Turn on card shows it as
`Places: ...` and says it is declared, enforced; the row `For plugin authors` (Settings -> Plugins, behind More) opens the page that lists every place with the shape of its data and its limits. A plugin that adds the word is turned on again.

`engines` is optional too, and goes above the first table: `engines.cursio` is the lowest Cursio build the plugin runs on (a version such as `0.1.0-alpha.1`). Turn on refuses an older Cursio and says which
one is needed. @STAMP@: a stamp that is not a number,
or one newer than the SDK this Cursio has, is refused at Turn on in words.

`checks_turns = true` is optional and goes above the first table: the host asks the plugin `turn.check` (`{ pane, ts, agent, cwd, summary, changed }`: the agent's
last words, at most 2,000 characters, and the files the turn changed, at most 200) when an agent's turn ends, together with every other plugin that checks, and
the plugin answers `{ "verdict": "pass" | "hold" | "ask", "reason": "at most 200 characters" }` within two seconds. `hold` keeps the turn from being Done: the pane says
`Needs you`, `Held by <plugin>: <reason>`, and only the person's `Done anyway` lets it go; `ask` is a hold that also asks `Done?` in the Thread, with `Done anyway` and
`Tell the agent`. Any other answer, a late one, a crash and a plugin that is off are a `pass` and show nothing. A plugin can never allow an agent's permission ask,
mark a turn done or release a hold, and one that held three turn ends of a pane in a row is no longer asked about that pane. The Turn on card says `Checks a turn at
its end: can hold Done, never allow`, and a plugin that adds the key is turned on again.

