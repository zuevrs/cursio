# Product Hunt kit

What the launch form of Product Hunt asks for, made ready: the texts to paste, five pictures and one GIF to upload, and the points of the first comment. Nothing here is sent or scheduled. A launch is posted by a person from his own account, and the owner picks the day, the tags and the final words of every text.

The limits used here are 60 characters for the tagline, 260 for the description, 1270 by 760 pixels for a picture and 3 MB for a GIF. They are the ones the plan was made with. The form's own help page ("Build your product page") was not read, so the counters on the form have the last word.

## The day

- A launch goes live at 12:01 AM Pacific Time on the day it is set for and runs until midnight Pacific. In winter that is 11:01 in Moscow.
- It can be scheduled from tomorrow up to 30 days ahead, and kept as a draft until then.
- It is meant to go five days after the day the repository opens, the day of the Show HN post: a Sunday when that day is a Tuesday. It does not go first. Product Hunt says weekends are quieter in both traffic and competition, which suits a small team.
- The account that posts is a personal one with a verified e-mail address and a filled profile (name, short headline, website, social links). Product Hunt advises comments on other launches in the weeks before.

## Name, link, logo

| Field | Value |
| --- | --- |
| Name | `Cursio` |
| Product URL | `https://cursio.dev` |
| Logo | `icon/AppIcon-1024.png`, 1024 by 1024 |
| Role | maker |
| Launch tags | from the form's own list: the ones about developer tools and AI coding |

## Tagline

At most 60 characters. The first row is the one to use.

| Text | Characters |
| --- | --- |
| `A fast ADE for every coding agent` | 33 |
| `Run every coding agent side by side` | 35 |
| `Every coding agent in its Thread, side by side` | 46 |

Product Hunt shows `Cursio` and the tagline together, so the first row makes the listing read "Cursio, a fast ADE for every coding agent": the name with the words that tell it from the unrelated services that use the same word. The second row is the landing page's headline.

## Description

At most 260 characters. The first row is the one to use.

| Text | Characters |
| --- | --- |
| `Cursio is an ADE (agentic development environment) for Claude Code, Codex, Gemini CLI and the other coding agents you use. Each has its Thread and its own terminal a key away, side by side, in tabs or floating. Fast, native, free; Mac and Windows.` | 247 |
| `Cursio is an ADE for Claude Code, Codex, Gemini CLI and the other coding agents you use. Each has its Thread and its own terminal one key away, side by side, in tabs or floating, on the Mac and on Windows.` | 205 |

The first sentence says what the README says, and spells out ADE once, because a listing is read by people who have not met the word. "Open source" is true once the repository is public, which the plan has happen before this launch.

## Pictures

Five, 1270 by 760 pixels, in `launch/product-hunt/`, to be uploaded in this order. Each is a still from `docs/img/` laid whole on a flat ground, never cut and never scaled up, with no text added.

| File | What it shows | Made from |
| --- | --- | --- |
| `launch/product-hunt/01-hero.png` | the headline, the one sentence and two Threads side by side | `docs/img/social-preview.png` |
| `launch/product-hunt/02-thread-at-work.png` | a Thread: Claude Code reads files, searches, edits two and runs the tests, with the field to write to it below | `docs/img/thread-at-work-dark.png` |
| `launch/product-hunt/03-thread-asks.png` | a Thread where the agent asks to edit a file: the change as a diff, with Always allow, Reject and Allow | `docs/img/thread-asks-dark.png` |
| `launch/product-hunt/04-branch-ready.png` | one task in its own worktree: three files changed, Review and Undo all, and the panel beside it saying it is ready to merge | `docs/img/branch-ready-dark.png` |
| `launch/product-hunt/05-settings-agents.png` | Settings, Agents: which agents are ready and which need one step | `docs/img/settings-agents-dark.png` |

`python3 launch/product_hunt_images.py` makes them again and needs Pillow. Run it again whenever the stills are redrawn, and look at each picture once. `--scheme light` makes the set from the light stills (the first picture has no light version and stays dark) and `--out DIR` puts it somewhere else.

## The GIF

One: `docs/img/gif/rail-reply.gif`. Two agents ask side by side. The rail at the edge of the screen opens a card for each: Codex is answered with a click on a choice and Claude Code with a line typed into its card, and both go on. It shows what the sentence promises, so it goes second in the gallery, after the first picture. It is far under the 3 MB limit.

## The first comment

Product Hunt calls it the maker comment, "the first comment on a launch, written by the maker". It is a story and not an advertisement, it is his, and it is in his own voice. These are the points, in the order a reader needs them.

1. What it is: the sentence of the description, and what an ADE is, said once.
2. Where it stands: an alpha (say the version the releases page shows that day), free, Apache-2.0, for Macs with Apple silicon and macOS 15 or newer, and a first build for Windows 11.
3. Why he made it: one honest reason in his own words. This is the one point nobody can write for him.
4. What to try first: start two agents, go to another app, and wait for the dot on the thin rail at the edge of the screen; the card it opens answers the agent from there. It is what the GIF shows.
5. What he asks: that people try it and say what is missing or broken, with the link to the releases page and to the issues.
6. What he leaves out: any ask for votes, upvotes or likes, in the comment and in every message that points to the launch, and any comparison with another product by name.
7. The replies: every comment gets an answer, and the first ones within the hour.

Product Hunt's own rule is "Never ask for upvotes", and it asks for "feedback, comments, and help spreading the word" instead; people may be asked to "try it, comment, and share feedback". It also bars paid votes and extra accounts, and says to split the day so that "someone is always answering comments".

A draft of the facts, to be rewritten:

```text
Cursio is an ADE, an agentic development environment, for Claude Code, Codex, Gemini CLI and the other coding agents you already use: each has its Thread and its own terminal one key away, and they sit side by side, in tabs or floating.

It is an alpha, free and open source (Apache-2.0), fast and native, written in Rust, for Macs with Apple silicon and macOS 15 or newer; there is a first build for Windows 11.

Try it and tell me what is missing: https://github.com/zuevrs/cursio/releases
```

## Before it goes

- The repository has been public for five days, and the releases page has the build that the comment points to.
- The five pictures were made again from the stills of that day, and each was looked at.
- The form's counters accept the tagline and the description.
- The profile is filled, and the account has commented on other launches for a few weeks.
- The day is a Sunday, and he can be at the screen from 11:01 Moscow time until the evening.
