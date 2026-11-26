## Asking the person

A command that needs an argument, or a task that must know which of several, can ask the person while it runs. The question is drawn in the one search of the Cursio window, one at a time, and the call
waits for the answer (your `command` callback is blocked in it, and the events meant for you wait behind it):

- `ui.input { title, placeholder?, value?, confirm?, timeout? }` answers `{ value }`: one line of text. `title` is the question; `value` is what the line holds to begin with; `confirm` is what Enter does, in a word or two.
- `ui.pick { title, items, multiple?, allow_other?, placeholder?, value?, confirm?, timeout? }` answers `{ ids, text? }`. `items` are at most 2,000, each a plain string or
  `{ id, title?, subtitle?, icon?, detail?, selected? }` (an id is yours and each is used once). With `multiple` the person ticks rows and finishes; with `allow_other` the words that they type in place of a row
  come back as `text`. You are never given an id that you did not offer.
- `timeout` is in seconds: 300 when you give none, at most 3600. While the person is asked, your own 2-second budgets stop.
- A command that the person runs (a button, a row of the search) is told as done once your question is open, so nothing waits for the person. A tool (an agent's call) and a `[[cli]]` command have a caller that waits
  only as long as its own limit (a tool: its `timeout_ms` and two seconds; a CLI command: five seconds): a question asked inside one that is not answered by then is still open for the person, but the caller has
  been told that it timed out. Ask in a command, not in a call that must answer quickly.
- When there is no answer the call is an error whose code is one of `cancelled` (the person closed it), `timeout`, `no_client` (no window is attached: an Automation that runs with no window gets this, so
  have a way out), `unsupported` (no window here can draw a question), `busy` (a question is open already: one at a time, of all plugins) and `failed`. Treat all six as "no answer", never as a yes.
- A question changes nothing by itself and is never an approval: it asks for words, and what you do with them is yours.

