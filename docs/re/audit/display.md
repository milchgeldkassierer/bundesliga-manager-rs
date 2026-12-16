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

The crash was reproduced with a save of four managers on a European day (`save_patch`
`clone-manager`, `cup-ties`; seed 11), and the same run passes with the fix.
