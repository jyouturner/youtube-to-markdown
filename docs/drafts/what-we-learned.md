# Moving agent instructions into checks: notes from one repo

Notes from applying Lauren Tan's approach to a real project: a 14,000-line Python tool with
a Rust desktop app, built almost entirely with Claude Code. Her
[audit post](https://x.com/poteto/status/2128595523787431957) and her talk "All Code Is Slop
(Except Mine)" are the source; this is what happened when we did it.

Her order of preference, which everything below follows: the shape of the code first, then
checks a program runs, then a way for the agent to try its own change, and prose rules last.

## What we did

| Step | What changed | Result |
|---|---|---|
| 1. Audit the instructions | Sorted every claim in `CLAUDE.md`: restates the code, a program could check it, or judgment | 198 names checked, none dead; two stale facts; eight rules a program could check |
| 2. Convert, then cut | One 325-line script holds the rules; an edit hook blocks an edit that breaks one | `CLAUDE.md` 34.7 KB → 29.5 KB |
| 3. Move what few sessions need | One feature's notes went to their own file, behind a three-sentence pointer | 29.5 KB → 22.8 KB |
| 4. Test the cut | Same tasks, three versions of the instructions, three fresh runs each, graded blind | Full and trimmed both scored a median of 10; a minimal file scored 9.5. About $14 |
| 5. Let the agent try the app | A 218-line script opens a screen with no window, presses things, prints what is there; a map lists 29 things to try | Caught a bug planted in a button |
| 6. Check before merging | The rule check, the engine check, the app tests and eight click-throughs on every pull request | 14 minutes a run, free on a public repo |

## What carries over

1. **A rule's error message is the instruction.** A message such as "line 412: use `find_tool`, not
   `shutil.which`" arrives at the moment it matters. The same sentence in a long file is
   read once, if at all.
2. **Every check carries a planted example.** A broken snippet it must catch, and the
   check fails if it stops catching it. We accepted the app check only after planting a
   real bug and watching it fail.
3. **Write the map from what the screen showed.** Six of our 29 rows described what the
   code should do and were wrong when run.
4. **Keep the map honest by program.** A check fails when the map names a button that is
   gone or leaves a screen out. Otherwise it rots like any other doc.
5. **A long section for one feature belongs in its own file.** A fifth of our root file
   was read by every session and needed by few.
6. **Measure, don't guess.** We guessed the pull-request checks would take 5 to 10
   minutes. The first full run took 28, and failed first on a test that assumed a fast
   machine.

## What doesn't carry over

- The script that drives our app depends on its toolkit's headless mode. A web app would
  use Playwright; a command-line tool needs nothing but running it. The map and its check
  are the reusable part.
- The rules themselves are ours. The structure (rule, message, planted example, named
  exception) is what to copy.

## How far to trust this

- The experiment was three runs per version of the instructions. It shows that trimming did not hurt here. It does
  not show that shorter instructions are better in general.
- The app check has not been tried with fresh sessions that weren't told about it.
- It can't see anything that needs real time to pass, playback, or AI calls.
- One repo, one person, one model family.

## If you want to try it

Start with the inventory, which changes nothing: list every file written for agents with
its size, check that every name in them still exists, and sort each claim into the three
kinds. The table of "rule in prose" beside "check that would replace it" tells you whether
the rest is worth doing.
