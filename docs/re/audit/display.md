# Display audit: the drawing half of the original's functions

The audits of October 2026 ([SUMMARY.md](SUMMARY.md)) compared the input sites, the empty display
hooks and whole functions. They missed the "goal elsewhere" flash of `match_goal_chance`
1f9d:0c3b: its logic was ported and cited, so the function counted as ported, although nothing
drew its line (found by a tester on 2026-12-16). This audit looks for that class of gap: what a
function of the original shows, compared branch by branch with the port's screen.

## Search over all functions

* Every BMMAIN function that calls a drawing, wait or dialog helper, but whose address no file of
  `crates/bmp/src` names. On the state before the fix the search lists `1f9d:0c3b`; after it no
  function is left whose screen part is unaccounted for.
* Every text of the data segment (986) that the port's sources do not contain. The ones left are
  titles the original passes but never draws, unused texts, and C runtime data.

## Live match (segments 1310, 2a58, 24a4, 1c7c, 27c2:1226)

Compared with the decompilation: `match_screen_clear_background` 1310:00fa, `matchday_show_title`
01f2, `matchday_play` 15db, `match_draw_time_bar` 1def, `match_ticker_minute` 2086,
`match_live_period` 2303, `match_event_redraw` 322c, `match_handle_panel_click` 3314,
`match_penalty_shootout` 356d, 2a58:009d, 024e, 0350, 042f, `match_ticker_events` 0ca3, 1f75,
2051, the goal scenes 24a4:01f9, 0347, 05ec and 1c7c:0004, `cup_check_ties_extra_time` 27c2:1226.

| Behaviour | Original | Port before | Status |
|---|---|---|---|
| After a goal scene that showed a penalty the assistant is not named (he gets no rating either) | 2a58:0ca3, `[BP-0x48]` | the panel named him although the logic gave him nothing | **fixed**: `SeasonUi::chance_credits` carries scorer, assistant and the flag |
| The scorer of the 21st and later missed chance of a match (shoot-out kicks count) | 2a58:0ca3 uses its local | read back from the 20 entries of the newspaper record, so no line appeared | **fixed** with the same hook |
| The screen after an injury in a cup match with three or more live panels | 1310:2ee5 passes `is_cup` to 322c | the event's bare cup row was taken for a league tier: league pairings were drawn, and cup row 3 stopped the program (index 3 of 3) | **fixed**: the running period's cup mask decides |
| The time bar at the start of a period | 1310:2303 draws it before the ball changes its half | drawn afterwards, so the bar of extra time started empty | **fixed** |
| A red card, a yellow card and an injury of one manager in the same minute | one redraw after all of them (1310:2ee5) | a redraw after each | kept: the end state is the same |

## The other screens

Compared the same way, by reading: tables and cups (3a41, 27c2), squad, training, transfers and
scorers (2ecd, 3277, parts of 212a and 24a4), office, messages, stadium, loans, contract, settings
and high scores (18bc, 1000, 212a, 362f, 4091, parts of 422b), season, newspaper, statistics, start
menu and loading (1cb5, 2a58, 3e3a, parts of 362f and 422b). Tables and cups: no difference.

| Behaviour | Original | Port before | Status |
|---|---|---|---|
| The fourth manager is told that a player will not renew his contract | 1cb5:13bd, 4091:0000 reads past the table and finds a free slot | the message was deleted at once | **fixed** (the stray writes are left out) |
| A loan from a fellow manager that is more than he owns and over the limit | 212a:200e and 20a9: two boxes in a row | only the limit | **fixed** |
| The office's notices of the day (winter break, relegation match) after a cancelled or failed load | 18bc:1b87..1b9a: shown again | only after a successful load | **fixed** |
| Floodlights and scoreboard in the stadium picture | 1000:1821, 1827: counted from the picture inside the frame | one pixel up and left | **fixed** |
| The question to another manager about a bid | 3277:1531 with `DS:07b2 = 1`: no thousands dots | with dots, also in the contract panel after it | **fixed** |
| Clicks beside the list before the first hit on the squad screen | 2ecd:1975: ignored, DI holds the squad size | switched the automatic lineup off | **fixed** |
| Row 19 of the high scores after a one or three year game | 422b:24fb, 266e: marked, whoever stands there | not marked | kept as a DEVIATION, an accident of the original |

Not compared in full: the row cells of the squad list (2ecd:06af), the fee formula (3277:25de), the
status line (1000:243f), `stats.rs`, items 20..27 of the statistics 362f:0af7 and the newspaper's
sidebar 3e3a:000e (only against the notes, the decompilation is damaged there), and most drawing
helpers of 16c7 and 176b, which the picture comparisons of `tools/visual-check.sh` exercise.

## Reproduction of the crash

The crash of the live match was reproduced with a save of four managers on a European day
(`save_patch` `clone-manager`, `cup-ties`; seed 11), and the same run passes with the fix.
