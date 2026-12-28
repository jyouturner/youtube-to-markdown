---
name: audit-agent-text
description: Audit everything written for agents in a repo (CLAUDE.md, AGENTS.md, skills, rules files) and replace as much of it as possible with checks that run. Use when asked to audit, trim or clean up agent instructions, or when CLAUDE.md has grown past what anyone reads.
---

# audit-agent-text

The method is Lauren Tan's ("Audit your agent text",
https://x.com/poteto/status/2128595523787431957); the wording and the details here come
from running it once on a real repo. Her order of preference: the shape of the code, then
checks a program runs, then a way to try the change, and prose last.

Do the steps in order and stop after each one. Every step after the first changes the repo
or spends money, so each needs the user's go-ahead.

## 1. Inventory (changes nothing)

1. List every file written for agents, with its size and when it is loaded: every session,
   or only on use. Files loaded every session matter most.
2. Check the facts first. Does every function, file, flag and command the text names still
   exist? Does the code obey every rule the text states today? Report dead names and
   broken rules before anything else.
3. Sort every claim into one of three:
   - **Restates the code.** `--help`, the parser, a type or the folder already says it.
     Delete.
   - **A program could check it.** "Never call X outside Y", "every A needs a B". Convert.
   - **Judgment.** Why something is the way it is, what it costs, what was tried and
     failed. Keep, short.
4. Report: the inventory table, the dead or stale facts, a table of each checkable rule
   beside the check that would replace it, and the judgment that stays. Give sizes as
   numbers and say which are estimates.

## 2. Convert, then cut

1. Write the checks first, before deleting a word. One small script that reads the source
   is enough for most rules: no network, no keys, instant.
2. Each rule's message says what line broke it and **what to use instead**. The message is
   now the instruction.
3. Each rule carries a planted example: a broken snippet the check must catch. The script
   fails if it stops catching its own example.
4. A line with a good reason to break a rule says so on that line, by name
   (`# rule-ok: <rule>, <why>`).
5. Run it where an agent can't miss it: an edit hook that blocks the edit, and CI.
6. Only then cut the prose the checks replace, and the prose that restated the code. Move
   a long section that only some sessions need into its own file, with one line pointing
   at it.
7. Show the before and after sizes, and confirm again that every name the remaining text
   mentions exists.

## 3. Test what is left (costs money: say how much first)

1. Pick one or two real tasks from the repo's history and write a rubric for each before
   running anything.
2. Write down the decision rule beforehand: what result means "keep the cut", what means
   "put it back".
3. Run each task three times from a fresh session under each version of the instructions:
   the full text, the trimmed text, and a minimal root file. Use separate worktrees.
4. Grade blind: strip anything that tells the grader which version produced a diff.
5. Read the transcripts for which files each run actually opened. A file nobody opened
   didn't help.
6. Clean up the worktrees.

## 4. Report

A scorecard per version, the cost, what was cut and what was put back, and how much the
result can carry: a handful of runs shows whether trimming hurt here, not a general law.

## What went wrong when we ran it

- A fifth of the root file was about one feature. It moved to its own file; the root kept
  three sentences, including the one rule that must never be missed.
- Sizes quoted from memory drift. Measure the file each time you report one.
- Rules that sound checkable sometimes aren't worth it. If the check would need to run the
  program, leave the rule as one sentence of judgment.
