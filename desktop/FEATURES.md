# What is on each screen

A map for checking a change the way a person would: open the screen, press the thing, read
what it shows. Each row can be run with `python3 tests/try_app.py <scene> <steps>` from the
folder above (free, no window; see the top of that file). `python3 tests/check_rules.py`
fails when a row names a scene or an element that is no longer in `src/`, or when a screen
is missing from this file.

How to read a row: **Scene** is where to start, **Steps** are what to press, **Works when**
is what the listing shows afterwards. `<id>`, `<name>` and `<n>` stand for a value the
listing prints, for example `digest-local-8f2b14e64f`.

Limits that apply to every row:

- The sample library is the engine check's: three short recordings and a fourth that is hidden, one
  failed job, two topics, no AI keys. Anything that would call an AI answers "needs a key" instead.
- Time is made up, so a digest that is running never finishes. The file picker, video and
  audio playback and notifications are outside what this can see.
- A step further down a long page makes the window taller by itself; the listing says so.

## Library (`Route::Library`)

| What | Scene | Steps | Works when |
|---|---|---|---|
| See what is in the library | `library` | | one `digest-<id>` button per video, and the counts beside Library and Unread |
| Open a digest | `library` | `click:digest-<id>` | the reader: a `back` button and the six tabs |
| Show only unread, saved or hidden | `library` | `click:nav-unread`, `click:nav-saved`, `click:nav-hidden` | the toolbar says Unread, Saved or Hidden, and only those videos are listed |
| Show one topic | `library` | `click:topic-<name>` | the toolbar says the topic, and only its videos are listed |
| Search | `library` | `tap:search` `type:clip` `key:Enter` | `hit-<n>` buttons, each with the part it was found in |
| A search already made | `search` | | the word "harness" in the search box; the sample library has no match, so "Nothing in the library matches “harness”." and `clear-search` |
| Open the Add dialog | `library` | `click:add` | a dialog "Add to your library" with `add-start` and `add-cancel` |
| A video that failed to arrive | `library` | | "Couldn't add this." with `arrival-retry-<id>`, `arrival-details-<id>` and `arrival-close-<id>` |
| Videos on their way | `arriving` | | invented rows above the library, each with what it is doing ("Downloading 42%", "Step 1 of 4") and `arrival-details-<id>` |

## Reader (`Route::Reader`)

The reader scenes open the first digest; `--digest <id>` picks another.

| What | Scene | Steps | Works when |
|---|---|---|---|
| Read the digest | `reader` | | the title, the headings, and a `yt2md:seek/<n>` link per timestamp |
| Change tab | `reader` | `click:segment3` | the Transcript tab is "(selected)" and the spoken words are listed; `segment0` to `segment5` are Digest, Panel, Takeaway, Transcript, Slides, Audio |
| Mark read or unread | `reader` | `click:mark-read` | the button's words change between "Mark read" and "Mark unread" |
| Save | `reader` | `click:save` | the button says "Unsave" |
| Hide | `reader` | `click:hide` | the button says "Unhide" |
| Add a topic | `reader` | `tap:tag-input` `type:fresh` `key:Enter` | a link "fresh" and a button "Remove topic fresh" |
| Ask before deleting | `reader` | `click:delete` | a dialog "Delete this digest?" with `keep` and `delete-now` |
| Delete | `reader` | `click:delete` `click:delete-now` | the library, without that video |
| Download as Markdown | `reader` | `click:download` | a dialog with `download-copy` and `download-save` |
| Go back | `reader` | `click:back` | the library |

## Ideas (`Route::Ideas`)

Every `ideas-…` scene except `ideas` paints an invented notebook over the page, because a
real run costs money and a real notebook is private. The engine underneath has no such idea,
so a press that saves something (an answer, a note, a bet) answers "Problem: No finished
idea 4". Presses that only change the page work.

| What | Scene | Steps | Works when |
|---|---|---|---|
| The page with no Anthropic key | `ideas` | | "Ideas needs an Anthropic key" and `ideas-settings` |
| Ready to start | `ideas-ready` | | `idea-find`, `idea-other`, and the price line |
| Start without a key | `ideas-ready` | `click:idea-find` | a notice "Problem: Ideas needs an Anthropic key." |
| A run in progress | `ideas-running` | | the step it is on ("Step 2 of 5: Reading 9 pages"), "$0.31 so far", and `idea-stop` |
| A finished idea | `ideas-idea` | | the title, the claim, the four `answer-<key>` buttons and `idea-copy` |
| Its sources | `ideas-idea` | `click:fold-sources` | each source's title, and "What the author sells" where it has one |
| Why others lost, and the cost | `ideas-idea` | `click:fold-lost`, `click:fold-cost` | under "Ideas that lost (1)" the reason it lost; under "Cost ($1.28)" a line per stage such as "$0.52 for 9 calls" |
| A run that found nothing, failed, or was refused | `ideas-nothing`, `ideas-failed`, `ideas-blocked` | | "Nothing good enough this time"; "The last run didn't finish" with `idea-again`; "A spending limit stops new ideas for now" |
| The notebook | `ideas-ready` | | `question-add`, and for each question `question-<id>-edit`, `question-<id>-pause` or `question-<id>-resume`, `question-<id>-remove` |
| Fields you know | `ideas-ready` | | a box "A field you know well" and `field-add` |

## Settings (`Route::Settings`)

| What | Scene | Steps | Works when |
|---|---|---|---|
| See which version this is | `settings` | `click:about` | a dialog "About yt2md" with "Version" and its number, `about-releases` and `about-close` |

## Not mapped yet

`Route::Discover`, `Route::Ask`, `Route::Jobs`, `Route::Subscriptions`, `Route::Backfill`,
`Route::Activity`, `Route::Setup`. Each has a scene
(`python3 tests/try_app.py --list`), so they can be opened and read; nobody has written down
what should be there.
