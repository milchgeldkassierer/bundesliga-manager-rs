# Golden frames of the Mod 2026 playthrough

Port-vs-port golden frames (PRD R7, #194): screenshots of the playthrough scripts
`tests/mod2026/playthrough_endless.port.txt` (run A),
`tests/mod2026/playthrough_one_year.port.txt` (run B), `tests/mod2026/faces_2026.port.txt`
(run C, PRD R18), `tests/mod2026/euro_2026.port.txt` (run D, PRD R19 to R22) and
`tests/mod2026/edition_2026.port.txt` (run E, PRD R25), written by
`bmp run --script --shots` on
Mod 2026 data built from `BMP_DATA` (run E: on `BMP_DATA` itself, which builds the mod data). `crates/bmp/tests/mod2026_playthrough.rs` requires every
screenshot of the same name to equal its golden pixel for pixel; run B's office shot `b01-office`
is compared with `a01-office.png`, since the office does not show the league. Mod screens have
no DOSBox reference; these frames take its place.

| File | Screen |
| --- | --- |
| `a01-office.png` | Runs A and B: the office of the new game, 29 July 2026 |
| `a02-table-bundesliga.png` | Run A: the Bundesliga table after match day 1 (18 clubs) |
| `a03-table-2-bundesliga.png` | Run A: the 2. Bundesliga table after match day 1 (18 clubs) |
| `a04-table-3-liga.png` | Run A: the 3. Liga table after match day 1 (20 clubs) |
| `a08-play-off-1.png` | Run A: the return leg of the Bundesliga relegation play-off after 90 minutes, before its extra time |
| `a09-play-off-2.png` | Run A: the return leg of the 2. Bundesliga relegation play-off after extra time |
| `a11-season-end.png` | Run A: the "Saisonende" report of the 2026/27 season |
| `a12-office-2027.png` | Run A: the first office of season 2027/28, 29 July 2027 |
| `b02-table-bundesliga.png` | Run B: the Bundesliga table after match day 1 |
| `c01-faces.png` | Run C: the start menu with the faces chosen for slots 1 and 2 |
| `c02-office.png` | Run C: the office of the new game with the manager's chosen portrait |
| `d01-champions-league.png` | Run D: the Champions League's first match day of 2026/27 (18 pairings, four German clubs) |
| `d02-conference-league.png` | Run D: the Conference League's first match day (one German club) |
| `d03-europa-league.png` | Run D: the Europa League's first match day (two German clubs) |
| `d04-champions-league-table.png` | Run D: the Champions League's table before match day 1, places 1–18: the first two pots (PRD R22) |
| `d05-champions-league-table-2.png` | Run D: the same table, places 19–36 |
| `d06-champions-league-day-2.png` | Run D: the Champions League's second match day, shown by the list's right arrow (PRD R21) |
| `d07-five-year-ranking.png` | Run D: the five-year ranking of the countries, ranks 1–20, from its button in the cup submenu |
| `d08-five-year-ranking-2.png` | Run D: the same ranking, ranks 21–40 |
| `d09-cup-menu.png` | Run D: the cup submenu with the button `5-JAHRE WERTUNG` (PRD R22) |
| `d10-info-menu.png` | Run D: the Info submenu with the button `STATISTIK` of the league statistics (PRD R22) |
| `e01-edition.png` | Run E: the choice between the original and Mod 2026 at the start (PRD R25) |
| `e02-edition-mod.png` | Run E: the same screen with the pointer over the tile of Mod 2026, its name lit |
| `e03-start-menu.png` | Run E: the start menu of Mod 2026 after the click on its tile |

The frames show the game's artwork; they are screenshots of the port, not original files, and
a public copy keeps them (#270).
Their content comes from the mod's game, so a change to its clubs, squads, league rules or
timing that changes these screens also needs the goldens regenerated. Regenerate and review
them before committing:

```
BMP_DATA=~/Apps/bmp-pristine BMP_PLAYTHROUGH_GOLDEN_WRITE=1 cargo test -p bmp --test mod2026_playthrough
```
