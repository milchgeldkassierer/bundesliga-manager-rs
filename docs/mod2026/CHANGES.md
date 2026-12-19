# Mod 2026: changes to the original behaviour

Every change of the port's v1.0.0 behaviour made for Mod 2026 (`PRD.md`) is listed here and
marked `// MOD2026:` in the code. All of them switch on only when the data directory contains
the marker file `MOD2026.DAT`; without it the port behaves exactly like v1.0.0, except that it
refuses a Mod 2026 save (an obvious-bug fix of MISSION invariant 1, "Saves of the other league
layout"), that a window run first asks which of the two games to play ("Choice between the
original and Mod 2026 at the start") and that the window takes less of the processor
("Processor load of a window run").

## Generator and mod switch

- **`bmp mod2026 build --from <dir> --out <dir>`** (`crates/bmp/src/main.rs`,
  `crates/bmp-game/src/mod2026.rs`): writes the mod data directory, a deterministic copy of
  every file below `--from` plus the marker `MOD2026.DAT` with fixed content. Into the copy of
  `MANA.DAT` it writes the 64 German club slots from the dataset `docs/mod2026/data/`
  (`clubs.json`, `squads.json`, embedded in the program): the name, the crest picture number,
  the 20 player names (slots without a player all zero bytes, as in the original), the 2025/26
  table as the 2-point pair `[2W+D, 2L+D]`, the goals and the rank, and the strengths (below).
  The 136 foreign clubs keep their bytes; an invalid `MANA.DAT` or a dataset entry that does
  not fit it (a name too long, more than 20 players, a number above 255) is refused before
  anything is written; the dataset's own rules are checked by its tests. `--out` must not exist or be an empty directory, and is never
  the `--from` directory (or inside it) nor `<repo>/BMP` (or inside it); these are refused with a
  non-zero exit code before anything is written. A new command, so the original game is not
  affected.
- **Crest pictures** (`crates/bmp-game/src/mod2026.rs`, `crates/bmp-game/build.rs`, PRD R5):
  the generator encodes every `docs/mod2026/crests/<n>.png` (embedded in the program by
  `build.rs`) with the game's compressor `vga::encode`, in the PNG's size and palette indices,
  and writes it as `PIC/<n>.VGA`, replacing the copied original picture; picture numbers
  without a PNG keep the original. A crest PNG that is not 8-bit indexed is refused before
  anything is written. The game and the team editor load the crests unchanged, so the mod
  clubs show their 2026 crests wherever a crest is drawn.
- **Office captions** (`crates/bmp-game/src/mod2026.rs` `third_tier_captions`, PRD R1): the
  generator copies the "2. LIGA" caption of the tables submenu's table, fixtures and strength
  icons (`PIC/3.VGA` codes 13/16/19) over their "AM-OBERL." captions (14/17/20) and draws a
  "3" in place of the "2" (a 3 x 5 mask in the caption's own colours and shadow), so the
  buttons read "3. LIGA". Nothing of the original sheet is committed; a sheet whose captions
  are not laid out as in the original is refused before anything is written, a source without
  one gets none.
- **Cup submenu captions** (`crates/bmp-game/src/mod2026.rs` `cup_captions`, PRD R1c): the
  generator replaces the caption band (rows 12..21) of the cup submenu's European cup icons
  (`PIC/3.VGA` codes 28/29/30, "LANDES MEISTER", "POKAL SIEGER", "UEFA-CUP") by two lines in
  the 3 x 4 font of the original's two-line captions, in their colours and shadow, centred:
  "CHAMP." / "LEAGUE", "CONF." / "LEAGUE" and "EUROPA" / "LEAGUE". "CHAMPIONS" and
  "CONFERENCE" are 33 and 39 columns wide in this font and do not fit the 32-column button, so
  they are cut like the original's "BUNDESL.". The letters of the original's captions are
  committed as small masks, `C`, `F`, `H`, `U` and `.` are drawn new in the same style;
  nothing of the original sheet is committed. The band starts in the background: the
  single-line "UEFA-CUP" caption and the crests' bottom shadow pixels in row 12 give way. A sheet whose cup icons are not laid out as in the original (checked by redrawing
  "SIEGER" from the masks) is refused before anything is written.
- **Strength grouping** (`crates/bmp-game/src/strength.rs`, `strength::MOD2026`): the team
  editor's strength recomputation moved unchanged from `bmp` to `bmp-game`, with its league
  grouping as a parameter. The generator runs it with the groups 0..17 / 18..35 / 36..55 /
  56..63 (Bundesliga, 2. Bundesliga, 3. Liga, pool), base strengths 70 / 34 / 20 / 20 and
  league sizes 18 / 18 / 20 / 20 for the rank term `size - rank`, and no random group: unlike
  the original's amateurs (group 2, random strengths), the 3. Liga and the pool get strengths
  from their 2025/26 table. Ranks are used as stored (a promoted club's rank in its 2025/26
  league). The 2. Bundesliga scaling is unchanged; the RNG starts at the MSC start state
  (`srand(1)`), so the output is deterministic. The team editor's save ("MACH MAL !",
  `crates/bmp/src/teamed/save.rs`) follows the data: `strength::grouping(Host::mod2026)` picks
  `MOD2026` on mod data, so saving in the editor keeps the table-based 3. Liga and pool
  strengths instead of replacing them with random ones (#224), and `ORIGINAL` on the original
  data, unchanged from v1.0.0.
- **Mod switch** (`bmp_game::mod2026::is_active`): the game and the team editor read it once at
  start-up into `Host::mod2026`, the flag mod behaviour switches on.

## League structure

- **One owner** (`crates/bmp-game/src/league_layout.rs`, PRD R1): the league tables of the
  original (DS:225e..DS:2278: first club, club count and rounds per tier, relegation and play-off
  places, the club ranges) and the season calendar (DS:2280) are one `LeagueLayout`.
  `game::run_main` selects `MOD2026` when `Host::mod2026` is set and `ORIGINAL` otherwise,
  before any game state is built; `Runtime::default` and `GameState::program_start` copy it,
  every other reader calls `league_layout::layout()`.
- **Mod values**: 18 / 18 / 20 clubs with the ids 0..=17, 18..=35 and 36..=55, the pool
  56..=63 (no league), 34 / 34 / 38 rounds, 2 / 2 / 4 clubs relegated directly and a play-off
  place in the Bundesliga and the 2. Bundesliga. Tables, fixtures, statistics, the top scorers,
  the history graph and the season end follow them; the fixtures of the 18-club 2. Bundesliga
  are the Bundesliga's round permutations. The history graph's bars and the high score's
  position and season terms count from the league clubs (the original's immediates 0x3a, its 58
  league clubs, and 0x39, its last league club id), so the last club of the 3. Liga draws one
  line and scores nothing in both layouts. The save format is unchanged: the 18 / 18 / 20 tiers
  fit the `[tier][20]` and `[tier][38][20]` blocks.
- **Calendar**: the 2. Bundesliga plays on the Bundesliga's days. Week 23 (only a Bundesliga
  round, `0x01`) gets a 2. Bundesliga round (`0x03`), weeks 7, 13, 25, 29 and 69 (2. Bundesliga
  and 3. Liga, `0x06`) keep only the 3. Liga round (`0x04`). Without this the 2. Bundesliga
  would play four more match days that replay round 17 without counting.
- **DFB-Pokal draw** (PRD R2): the draw takes clubs up to the last club of the lowest tier
  (DS:2277, 57 in the original), i.e. 0..=55 in the mod; the pool stays out like the original's
  reserve clubs 58..63. The field itself is the mod's since PRD R9 (see "DFB-Pokal field").
- **Promotion and relegation** (PRD R1): the Bundesliga's 17th and 18th go down, its 16th plays
  the 2. Bundesliga's 3rd; the 2. Bundesliga's 1st and 2nd go up, its 17th and 18th go down,
  its 16th plays the 3. Liga's 3rd; the 3. Liga's 1st and 2nd go up and its 17th..20th swap
  with four pool clubs, so no club leaves the game. Up to PRD R11 these were the pool clubs 59
  or 60, then 58, 57 and 56 (the original's replacement rule, `relegation-replacement.md`);
  now the pool clubs with the best reputation go up (see "Club reputation"). The second play-off
  (`cups::matchday_second_relegation_match`) runs the first one's code on the same play-off
  days (weeks 91 and 92), right after it with its own "Relegationsspiel" title and results
  screen (the live match when a human manager's club plays; like the original's play-off it
  has no newspaper); the office notice and the "Relegation" banner reach its clubs too. Its first-leg
  goals, result and leg flag live in save block 59 (`DS:05b8`, read by no original code), so the
  save format is unchanged. The season end skips the swap of a play-off place whose club won
  (`season_promotion_relegation`).
- **Team editor** (`crates/bmp/src/teamed/mod.rs` `league_group`, `league_name`,
  `crates/bmp/src/teamed/club.rs` `group_ranks`, `set_rank`): `teamed::run` selects the layout
  like the game, and the editor's league groups, rank limits and rank swap read it: on mod data
  ids 18..=35 are the 2. Liga (ranks 1..18, the swap scans only those ids), 36..=55 the third
  tier (ranks 0..20), 56..=63 the pool, and the panel names the third group `3. LIGA` instead
  of `REGIONALLIGA`. Its save recomputes the strengths with the generator's grouping
  (`crates/bmp/src/teamed/save.rs`, `strength::grouping`, see "Strength grouping", #224).
- **Not yet**: which clubs fill the pool (#177).

## Texts

- **Third tier** (`crates/bmp/src/game/tables.rs` `league_names`,
  `crates/bmp/src/game/season_events.rs` `christmas_bonus_lines`, `league_layout::is_mod2026`):
  a mod game names the third tier `3. Liga` instead of `Am.-Oberliga` (`UI[44]`), and
  `3. LIGA` where the original upper-cases it or prints `AMATEUR-OBERLIGA`. This covers the
  table, fixture and strength titles, the club info, the DFB-Pokal group headings, the
  season-end rank line, the manager history and the Christmas bonus line. Every replacement is
  narrower than the original in all three fonts, so no short form is used. The newspaper, the
  offers and the start menu name no tier; the settings screen already reads `3.Liga`. The
  office's button captions are pictures, which the generator changes (see "Office captions").
- **European cups** (`crates/bmp/src/game/stats_screens.rs` `cup_names`, `trophies`,
  `history_cup_texts`, `crates/bmp/src/game/live_match.rs` `title_winner_texts`,
  `crates/bmp-game/src/finance.rs` `season_goal_messages`, `crates/bmp/src/teamed/uefa.rs`,
  PRD R1c): a mod game names the Pokal der Landesmeister `Champions League`, the Pokal der
  Pokalsieger `Conference League` and the UEFA-Pokal `Europa League` (`UI[128..130]`; owner
  decision of 2026-10-25, #256, which swapped #190's first mapping), in upper case where the
  original upper-cases. Format, qualification and draws are unchanged.
  The sites: the match list's title and the draw's question (`cup_screens.rs`), the title
  screen of a won cup, which reads "gewinnt die" for the three leagues instead of "gewinnt
  den", the manager history, the eternal table's trophy rows (`CHAMPIONS LEAGUE`, `CONFERENCE
  LEAGUE`, `EUROPA LEAGUE` for `LANDESMEISTER-POKALE`, `POKALSIEGER-POKALE`, `UEFA-POKALE`),
  the Bundesliga's season goal messages for the UEFA cup places (now the Europa League's), the
  team editor's refusal of too weak foreign clubs ("UEFA-CUP SONST ZU LEICHT."), and the status
  line of a player with status 3 in the player info and the squad list, which shows `UI[130]`
  (a quirk of the original: "STATUS: UEFA-Pokal", now "STATUS: Europa League").
  The Champions League is narrower than the Pokal der Landesmeister in every font, and the
  Conference League narrower than the Pokal der Pokalsieger. The Europa League is wider than
  the short "UEFA-Pokal" in every font, so like the Conference League it is measured against
  the field or screen at each site (PRD R1c: every renamed text must fit its original field).
  The history, which shortens two original names to `POKAL DER LANDESM.` and `POKAL DER
  POKALS.`, shows the real names whole because they fit its panel. The full names fit at every
  site but these:
  - **Short form**: the team editor's refusal reads `EUROPA L. SONST ZU LEICHT.`; the full
    name would not fit its 118 px message box.
  - **Reworded**: "die letzte Chance verspielt, / die EUROPA LEAGUE zu erreichen." would not
    fit the message box of the season goals, so the mod's message reads "die letzte Chance auf
    die / EUROPA LEAGUE verspielt."; the secured place is "den EUROPA-LEAGUE-PLATZ".
  The newspaper and the offers name no European cup by name ("EUROPAPOKAL", "EUROPA-POKAL"
  stay).

## Three-point rule

- **Owner** (PRD R1b): the points for a win (DS:2271, a byte of the league tables) are
  `LeagueLayout::points_per_win`, 2 in `ORIGINAL` and 3 in `MOD2026`; a draw gives 1, a loss 0.
  The constant `POINTS_PER_WIN` is gone.
- **Sites that follow it**: the match result (`league::apply_result`), the points still available
  in the season goal messages (`finance::season_goal_messages`), the high score's tier term
  (`highscore_compute_score` reads DS:2271 as `tier_base[3]`) and the manager's career points
  lost (`season_record_manager`: points per win × games − points; the original multiplies by 2,
  which the original layout keeps).
- **Display**: the league table shows a single points number in the mod, through the original's
  own branch for DS:2271 > 2. It fits under "PUNKTE": `"     ^6 "` is 22 px wide in the row
  font, the original's `"^6:^4"` 23 px; from 100 points on the goals column moves 4 px right.
  The career record on the eternal table screen shows its points as one number too, so 3-point
  values never appear as a plus:minus pair. Both screens ask `LeagueLayout::single_points_column`.
- **Ranking unchanged**: points, then fewer games played, goal difference, goals scored, as the
  original ranks (PRD R1b: "as the original ranks apart from the points"). The played-games key
  only separates clubs with a postponed match; DS:224d, which would drop it, is the original's
  international switch and stays off.
- **Unchanged**: the save format (at most 19 home wins × 3 = 57 points per side fit the bytes),
  MANA.DAT block 3 and the strength recomputation (2-point previous-season values, PRD R3), and
  the eternal table and board verdict (they rank by prestige, not points).

## Season 2026/27

- **Start year** (`crates/bmp-game/src/newgame.rs` `apply_game_options`, PRD R2): a new mod
  game with the modern start begins in 2026 (`MOD2026_START_YEAR`); with "Histor. Start" it
  keeps the original's 1963/64, with the mod's clubs, squads and rules (owner decision
  2026-10-25; before, both settings started in 2026). The game
  logic reads the mod switch from `Runtime::mod2026`, which `Runtime::default` sets when the
  selected league layout is `MOD2026`. The option still selects its end-year code and the endless and one-year
  rules as before.
- **End year** (`newgame::game_end_year`): save block 43 (FAR:513c) keeps the original's codes
  (1964 / 1966 / 22222 historical, 1993 / 1995 / 22251 modern). Where the original compares or
  shows the code as a year (the game end in `season_final`, the "ENDE:" line of the settings
  screen), a mod game uses its first season year (`start_year - logged_rounds`) plus the code's
  length instead: a one-year game ends in 2027, a three-year game in 2029, an endless game never.
  An original save is refused on mod data (#218, "Saves of the other league layout").
- **Youth players** (`season_end_youth_player`): the original lets youth players join from
  1967 (historical) or 1996 (modern), three seasons after the start. A mod game counts the three
  seasons from its first season year, i.e. from 2030 for a 2026 game, and also after loading
  (the original's FAR:56f4 is not saved, so a loaded original game falls back to the 1966 rule).
- **History season column** (`crates/bmp/src/game/stats_screens.rs`
  `screen_manager_history`): the original prints `1963 + 28 * later start + season`, which is
  1991 for the season 1992/93. A mod game prints the season label from the first season year in
  the original's two-digit form, `26/27`, `27/28`, ..., `99/00`: the 30 px column holds five
  micro4 glyphs, `2026/27` would run into the rank.
- **History places of an original save** (`crates/bmp/src/game/stats_screens.rs`
  `history_place`, no behaviour change, #260): a season's place is not stored as such. The season end
  (`crates/bmp-game/src/season.rs` `season_record_manager`) stores the overall rank across all
  league clubs, `table position + 1 + first_team[tier]`, under the layout in force then, and the
  history subtracts `first_team[tier]` of the layout in force when it is shown. A mod game writes
  and reads under the mod layout and shows every place exactly. An original save read under the
  mod layout would show each 3. Liga/Amateur season two places lower (`first_team[2]` is 38 in
  the original, 36 in the mod; e.g. 5./2. become 7./4.), but since #218 the loader refuses an
  original save on Mod 2026 data ("Saves of the other league layout"), so the history never
  reads a foreign-layout rank. The high-score term and the history graph bars read the same
  stored byte; the season-end rank line reads it right after the season end wrote it.
- **Saves of the other league layout** (`crates/bmp/src/game/load_game.rs` `read_save`,
  `crates/bmp-game/src/league_layout.rs` `saved_layout`, #218): the save format is unchanged and
  has no layout marker; the layout a save was played under is read from save block 32, each
  tier's row of club ids (original 18 / 20 / 20 clubs with tier 2 ids 38..=57, mod 18 / 18 / 20
  with 36..=55; every row is a permutation of its tier's ids, so a save fits only one). A save of
  the other layout is refused with a port-only box "Achtung ! / Spielstand passt nicht / zu
  diesen Spieldaten ! / Vorgang abgebrochen." and the running game is untouched; like a corrupt
  save, its id is forgotten again, so picking it again shows the box again instead of "Keinen
  heutigen Spielstand laden !". A save that fits no known layout loads as in v1.0.0. The shipped
  original saves that `bmp mod2026 build` copies into the mod directory are refused there. On the
  original data, a Mod 2026 save is refused the same way: a deviation from v1.0.0, which loads
  rows the original never writes (`docs/re/logic/stats.md` §7a item 4); every save the original
  or the port writes on the original data still loads. The mod display tests
  (`crates/bmp/src/display.rs`) therefore write a new mod game as `07072019.MAN` into their mod
  data and run `tests/mod2026/matchday_2026.port.txt` on it (`tests/display/README.md`).
- **No change needed**: the office calendar, the newspaper and message dates, the credits and
  the saves use the full year number; no site hard-codes a `19` century prefix. No other screen
  of the original shows a season label.

## 2x display layer

- **Display buffer** (`crates/bmp/src/display.rs`, `crates/bmp/src/gfx.rs`, PRD R5b): with
  Mod 2026 data the SDL host keeps a second indexed buffer at twice the resolution (640x480,
  640x484 in the team editor) and presents it instead of the logical frame (`host.rs`,
  `video.rs`). It mirrors VRAM with one 2x2 block per VRAM byte, so every VRAM write of the
  library also draws into it: blits, fills, lines, pixels, text, page copies, clears, the mouse
  pointer and the palette slots; scrolling and blanking show it like the logical page. XOR
  draws apply to each display pixel; page copies and blits carry the blocks. A memory bitmap
  gets a display side (one block per pixel) once a block other than its doubled pixel is
  written into it, so `blit_bitmap` from the screen and the pointer background keep the blocks
  instead of flattening them. Transparent blits are transparent per display pixel: display
  pixels 0 of the source keep the destination's, also where the logical pixel is 0. It uses
  the same DAC, so fades and palette changes are unchanged. Text and the mod crests have 2x
  detail (**2x fonts**, **High-resolution crests** below); every other block is the doubled
  logical pixel.
  Hit tests, `get_pixel`, the cheat check, the spinners, screenshots and the visual tests read
  the logical frame as before.
- **2x fonts** (`docs/mod2026/fonts/`, `crates/bmp-formats/src/hires_font.rs`,
  `crates/bmp/src/gfx.rs`, `crates/bmp/src/host.rs`, PRD R5b): micro4, flow and newbold have a
  2x version, the Scale2x image of every original glyph, generated by
  `cargo run -p bmp-formats --example hires_fonts -- <data dir>` and embedded in the program
  (`docs/mod2026/fonts/README.md`). The host installs them with the display layer only with
  the option `--hires-fonts` (owner decision 2026-10-25; by default the display layer shows
  the original glyphs pixel-doubled) (`Gfx::set_hires_fonts`); `draw_text` then gives each glyph's temporary bitmap the 2x glyph
  as its display side, in the foreground colour and the background colour (opaque) or 0
  (transparent). The logical frame, every advance, text width and centring are unchanged. Each
  file also holds the 2x euro glyph (`glyph 0xd5`, #205), the Scale2x image of the mod's 1x
  euro glyph (**Euro sign** below) with twice its advance and height; `draw_text` uses it for
  0xd5 when the mod's euro glyph is installed. `normal.font` stays a stub.
- **Crest colours** (`tools/crest-convert.py`, `docs/mod2026/crests/`, `mod2026::crest_colours`,
  `mod2026::build`, `Host::screen_fade`, `teamed::init`, owner decision 2026-10-25): the original
  crests use only the 32 colours of palette entries 0..31, which have no violet, no medium blue
  and only olive greens, so many logos came out grey-blue. No original picture uses an entry above
  31 (a test checks every `PIC/<n>.VGA`), so the mod gives the crests 64 colours of their own in
  entries 64..127: k-means centres of the logo pixels the 32 colours show worst, in 6-bit DAC
  precision, stored as entries 64..127 of the palette every crest PNG carries. The converter maps
  each logo pixel to the allowed colour that keeps its hue (a Lab distance that weighs chroma and
  hue more for saturated colours). The generator writes them into all three palettes of
  `PIC/1.PAL`; the fade (`screen_fade`), which in the original covers only entries 0..31, fades
  them along with the same stepping (`pal::fade_frames_rgb6`), and the team editor loads them
  after its own 32-colour palette. Without mod data nothing changes.
- **High-resolution crests** (`docs/mod2026/crests/hires/`, `tools/crest-convert.py --hires`,
  `crates/bmp-game/build.rs`, `mod2026::hires_crest`, `Host::load_picture`,
  `Gfx::set_display_side`, PRD R5b): every mod crest has a 2x version (76x76), converted from
  the same logo as the crest, in the crest palette and only with colour indices the crests use,
  and embedded in the program as `mod2026::HIRES_CRESTS` (the generator writes nothing new).
  While the display layer is on with its 2x fonts (`Host::enable_display_layer`),
  `Host::load_picture` gives a loaded picture the 2x crest of the same number as its display
  side, but only when the picture is exactly the mod crest, so an original crest or one changed
  in the team editor never shows another crest. The block propagation then carries it through
  the crest caches (`FAR:5354`, the live screen's badges, the team editor's crests) and every
  copy on screen: the start menu's carousel and manager slots, the office, the manager header,
  the live match panels and the team editor's grid, boxes and preview. Doubled by design: the
  team editor's enlarged crest (drawn pixel by pixel), painted pixels and imported pictures
  (an edited crest no longer equals the mod crest), and the foreign clubs' live-match crests
  (`PIC/144+`, no mod crest). The tables, cup draws and the newspaper draw no crest
  (`docs/mod2026/crest-sites.md`).
- **Off switch** (`crates/bmp/src/main.rs`, `host::display_layer_on`): the layer is off with
  the original data, in the headless (`--script`) host and with the new option `--lowres` of
  `run` and `teamed`.
  The live window path is covered by the test
  `host::tests::window_host_presents_the_display_layer_with_mod_data_only` (#210): it builds
  `Host::with_window` under SDL's `offscreen` (or `dummy`) video driver, so no window opens
  on the desktop, and checks that a frame on Mod 2026 data goes through
  `Window::present_display` (640x480 texture) and one with `--lowres` or on the original data
  through the 320x240 `Window::present`. It skips with a notice when no headless SDL video
  driver is available.

## Euro sign

- **Euro glyph** (`crates/bmp-formats/src/font.rs`, `crates/bmp-formats/data/euro_glyphs.txt`,
  `crates/bmp/src/gfx.rs`, `crates/bmp/src/host.rs`): the mod's texts write the euro sign as
  the byte code **0xd5** (`font::EURO`). 0xd5 is where IBM code page 858 puts the euro sign; in
  CP437 it is a box-drawing character the game never prints, it is not printable ASCII and
  none of the eight codes `map_char` translates, so v1.0.0 draws it as a space. The three
  glyph fonts **micro4** (5 x 6 pixels), **flow** (7 x 8) and **newbold** (13 x 16) got a
  euro glyph, new art in each font's style (its `C` with two bars), with the font's cell
  height, descent row and spacing column. With the mod flag `Gfx::set_euro_glyphs` installs
  them and text drawing and text widths use them for 0xd5; `map_char` and the font tables are
  unchanged, and without the flag 0xd5 stays a space. `encode_cp437('€')` gives 0xd5.
  `normal.font` stays a stub.
- **Euro in the season and statistics texts** (`crates/bmp-game/src/season.rs`,
  `crates/bmp/src/game/{season_events,season_end,stats_screens,scorers}.rs`, PRD R1d): with
  the mod flag (`Runtime::mod2026` in the season logic, `Host::mod2026` on the screens) the
  hooligan damage message, the season-end report (promotion bonuses, "Sie beginnen neu mit
  500.000 €.", the top scorer's bonus), the transfer fee of a leaving player, the Christmas
  bonus (`"BUNDESLIGA: 850.000 €, 2.LIGA: 425.000 €,"`), the forfeit fine, the balance, debts,
  monthly income and expenses of the statistics and the market value in the player info show
  `" €"` (`bmp_game::mod2026::currency`) where v1.0.0 shows `" DM"`. The unit stays where the original's
  was; every text starts and is centred as before and gets narrower. The amounts paid and
  stored are unchanged.
- **Euro on the money screens** (`crates/bmp/src/game/{credits,stadium,contract,negotiation,
  transfer_screen,squad_screen}.rs`, PRD R1d): with the mod flag (`Host::mod2026`) the loans,
  stadium, sponsor contract, contract negotiation, transfer market and squad list screens show
  every amount in euros: the `" DM"` after an amount becomes `" €"` (`bmp_game::mod2026::currency`, re-exported as `game::currency`), so
  `"ZINSEN PRO MONAT: 7.000 €"`, `"maximal 1 Mio. €"`, `"von 1.000.000 € belegt."`,
  `"GEHALT PRO MONAT (IN €)"`, `"150.000 € PRO 1000"`, `"1.000 €/Woche."` (training camp
  prices on the status line). The unit stays where the original's was, and the amounts keep
  their padding and position, so columns stay aligned; the euro glyph is narrower than `DM` in
  every font. The money values themselves are unchanged. Without the flag every text is
  v1.0.0's.
- **Pictures** (PRD R1d): no picture needed a correction. Every `PIC/*` the money screens
  load was rendered from the v1.0.0 data with its palette and checked by eye: the loans
  (`7`), stadium (`9`..`20`, `40`), value spinner (`21`), sponsor contract (`31`, `32`,
  `46.CP`), squad (`6`, `37`), training (`1`, `5`, `28`, `37`, `43`), statistics (`36`) and
  the office frame they share (`3`, `4`, `22.CP`, `23`..`26`, `39`), plus the newspaper and
  special-day pictures. None has "DM" or another currency unit painted in: the contract
  board's amount fields are empty and filled at run time, and the negotiation, transfer
  market, finance and season-end screens load no screen-specific picture, only the shared
  buttons (`37`) and value spinner (`21`). The generator copies these pictures unchanged,
  except `3` (`PIC/3.VGA`), whose third-tier captions it redraws (see "Office captions").

## DFB-Pokal of 64 clubs

PRD R9 (owner decisions 2026-12-09). The original draws all 32 first-round places from every
league club, so Bundesliga clubs often miss the cup; the mod's cup has all 64 German clubs and
one round more.

- **Field** (`cups::mod_dfb_pokal_field`): the 18 Bundesliga clubs meet 18 of the 28 lower clubs
  (3. Liga and pool), the other 10 lower clubs meet 2. Bundesliga clubs, the 8 2. Bundesliga
  clubs left over play 4 ties among themselves. The lower club is at home (the even slot); the
  clubs of each level are shuffled and the ties come in random order, then
  `cups::mod_dfb_sort_field` orders them by the cup list's groups (1-1, 1-2, 1-4, 2-2, 2-4, 4-4
  by the lower and the higher level of a tie), keeping the order within a group, so the list's
  two pages read as one. `mod_dfb_first_round` sorts a field stored before that too.
- **Round counter**: the draw leaves `event_state[0]` at 0, the original's unused entry of
  DS:07d6 with 32 pairings; every manager's stage is 0 (in the cup while it equals the round
  counter, `office.rs`). Stage 0 enters the history as 1 ("1.Runde"), stage 1 as 2 ("2.Runde",
  `stats_screens::dfb_stage`); the European cups keep the original's stage names.
- **Storage** (`cups::mod_dfb_store_field`, `cups::mod_dfb_first_round`): each club's slot + 1
  in `TeamTable::unknown_22[0]` (save block 16), read by no original code and moved with the
  club by `team_swap_slots`; the first 16 ties also stand in the DFB-Pokal row. The bytes are
  cleared once the round is played. A mod save from before the 64-club cup has no stored field
  and plays its running cup as before; its next draw adds the first round's week.
- **Calendar** (`league_layout::MOD_DFB_FIRST_ROUND_WEEK`): week 3, free in the original, is a
  DFB-Pokal day (0x08).
- **Match day** (`season.rs`, `cups::cup_round_complete`, `cups::cup_draw_next_round`): a cup
  row holds 16 ties, so the day plays two halves (`Runtime::dfb_first_round_half`) under one
  title. The half with a human manager's club plays second (`Runtime::dfb_first_played_half`
  is the field half played first). The first one runs without result screens: the season
  hooks' `period_end` keeps its row after each period and `matchday_results` its final row
  (before the round completion writes the winners) in `Runtime::dfb_first_half_periods`.
  After the first half the round completion only decides the ties and the day keeps the 16
  winners (`Runtime::dfb_first_half_winners`); after the second it puts all 32 winners into
  the row and draws the 2. Runde from them without the original's compaction.
- **Random numbers** (`cups::cup_draw_first_round`): the original's draw still runs on the
  game's generator and its result is dropped; the mod's field is drawn from a copy (like the
  advertising offers), so the generator leaves the draw where v1.0.0 leaves it. The matches
  after it differ: the endless playthrough (`tests/mod2026/playthrough_endless.port.txt`) got a
  new automatic play time, two clicks for a play-off in extra time and fewer season-end clicks,
  and new goldens a08, a09, a11 and a12. The amateur home rule is not run on the mod's field,
  which already has the lower clubs at home.
- **Draw screen** (`cup_screens::DrawBoard::animate_slot`): slots 32..63 go to a second board
  after "TASTE DRÜCKEN".
- **Cup list** (`cup_screens::screen_cup_matches`, `cup_matches_layout`): the first round shows
  the 16 ties of the row (the original's 32 pairings of round 0 would read into the next row);
  before the round the list has two pages ("1/2", "2/2"). The original lists the pairings in six
  league groups and writes "no pairing" under each empty group; the mod's fields leave groups
  empty, which grew the list past the screen and pushed all text off it, so the mod leaves empty
  groups out. On the match day the second half's result screens (minute 45, 90, 105, 120 and
  after penalties) show both pages: the live half and, from
  `cups::mod_dfb_first_played_row`, the other half's row at the same minute; once the live half
  is decided (90 minutes without a level tie, or 120) the other half's final row, which may
  already carry "n.V." or "n.E.".

## League statistics

PRD R10 (owner decision 2026-12-09). Logic in `crates/bmp-game/src/league_stats.rs`, screen
in `crates/bmp/src/game/league_stats.rs`, both mod-only.

- **Menu** (`office.rs`, `sub_count`): in a mod game the Info submenu has 7 entries; the 7th
  draws button code 12, the Tables' league table button (no new icon art; since PRD R22 a
  cell of its own with the caption "STATISTIK"), and opens `screen_league_stats`.
- **Data** (`league_stats::played_matches`): the rounds before `competition_rounds` of a
  league, paired by `league::round_pairings` (the fixture list of
  `fixtures_build_round_pairings`, built on a scratch state) with the goals of
  `league_results`; postponed matches still to be played (0x1e) are left out. Nothing is
  stored and no random number is drawn.
- **Pages**: cross table (rows: home clubs in table order, columns: away clubs, results in
  alternating column colours because "2:0" is 13 of the 14 / 15 pixels of a column), first
  half and second half table (`TableView::FirstHalf` / `SecondHalf`), form table of the last
  6 matches with their results, records (`league_stats::facts`). The tables rank by points
  (the layout's points per win), goal difference, goals scored; the records' ties go to the
  earlier match or the better-ranked club.
- **Buttons**: 12 text buttons below the panel in three rows of four: the 9 pages in the
  first three columns, the 3 leagues in the fourth (6 pages since PRD R13, 9 since R15), the
  selected ones in colour 0xb; the exit icon closes the screen. It opens on the current
  manager's league. The screen tests the clicks itself (`button_positions`, `button_hit`):
  the original's text button widget keeps only ten buttons.

## Club reputation

PRD R11 (owner decisions 2026-12-09). Logic in `crates/bmp-game/src/reputation.rs`, mod-only.

- **Storage** (`state::TeamTable::unknown_2f`): bytes 0 and 1 hold the reputation in 1/256
  points (0 = not set, read as `BASE_REPUTATION` of the club), byte 2 the season form as a
  signed byte. The original never reads or writes these bytes; the record moves with the club
  in `team_swap_slots`. The save format is unchanged.
- **Identity** (`club_identity`): the club's crest number, which the mod's MANA.DAT numbers in
  the order of `data/clubs.json`; `BASE_REPUTATION` is in that order.
- **Weekly drift** (`ai::league_strength_drift`, mode 1): after the original's steps of a
  club, `pull_strength` draws once and moves each of the six strength and base strength
  values one point towards `strength_target` with a chance of distance / 24. The target is the
  reputation, kept between the lower bound and 10 above the upper bound of the club's
  league (`LEAGUE_STRENGTH_BOUNDS`), plus the season form.
- **Season start** (`league_strength_drift`, reset mode): `draw_season_form` draws each club's
  form after its step size (one or two draws).
- **New game** (`newgame::new_game`): `assign_initial_strengths` sets the strength and base
  strength of every club without a human manager to its target, after the original's reset.
- **Season end** (`season::season_final`, after the all-time table): `season_end_update` moves
  every German club's reputation by (level - reputation) / 12 on the final tables, before
  promotion and relegation. No random number is drawn.
- **Promotion from the pool** (`cups::season_promotion_relegation`): `promotion_pick` replaces
  the fixed slots; one draw per pool club that is still down (8 + 7 + 6 + 5 per season instead
  of the original's single draw).
- **Random numbers:** a mod game draws more numbers per week and per season end than before,
  so its seasons differ from those of earlier mod versions; the original data is untouched.
- **Report** (`season::tests::mod_long_run_report`, ignored): plays `BMP_SEASONS` seasons of
  `BMP_SEEDS` games on `BMP_MOD_MANA` and prints every club's seasons per league, titles,
  places and reputation.

## Player skills from market values

PRD R12 (owner decision 2026-12-09), mod-only.

- **Table** (`mod2026::MARKET_SKILLS`, `market_skill`): the market values of
  `data/squads.json` (embedded in the program) by club identity and MANA.DAT name slot, mapped
  to a skill by linear steps between 13 anchor values. Integer arithmetic only.
- **Pool names** (`newgame::mana_pick_unused_player_name`): a mod game draws the name's club
  among all 64 German slots instead of the Bundesliga's; `mod_market_skills` then sets the
  record's two playing skills to the skill of the value plus `random_range(-4, 4)` each.
- **Clubs** (`newgame_init_player_pool`): the record keeps the name's club in an endless game
  too. The pool reshuffle of a new game (`newgame::assign_pool_players_to_teams` →
  `stats::player_pool_shuffle` without moves) still drifts every skill by up to 3, but a mod
  game leaves out its 5 to 15 moves to a club that suits the player's value (and the draw of
  their number), so every pool player starts at his real club. A game started before this
  change keeps the players it moved. The season end is described under "Player pool at the
  season end".
- **Transfer market** (`transfer::refill_market_slot`): the draws of the original's fresh
  skills stay, but a mod game does not write them; only the third skill is new.
- **Real ages** (`mod2026::real_age`, `newgame::mod_real_age`): the birth dates of
  `data/squads.json` give the age in whole years on `AGE_DATE` (1 July 2026). A pool record
  gets it with its name, a human squad's record right after the original's age draw
  (`newgame_init_player_pool`), which stays. A name of another club that fills a gap in a
  human squad keeps the drawn age. The ages enter the players' values, salaries and form, so
  a mod game plays differently from earlier mod versions: the scripted endless playthrough
  stops its automatic play earlier, its play-offs end after 90 minutes, and its golden frames
  and the newspaper frame of the scripted match day were regenerated.

## Opponent's counters and crowds

PRD R13 (owner request 2026-12-10), mod-only. Logic in `crates/bmp-game/src/crowd.rs` and
`league_stats.rs`, screens in `crates/bmp/src/game/live_match.rs` and `league_stats.rs`.

- **Opponent's column** (`live_match::opponent_bar_stats`, `match_draw_opponent_bar_stats`):
  the score panel has a counter column under each crest, which the original fills only for
  a manager's club. A mod game fills the other column for a computer club: its cards,
  injured players and players of `Runtime::opponent_match` (PRD R14; 0, 0, 0 and 11 before
  it) and the chances that the manager's own counters hold for the other side
  (`counters[m][5]` of a home manager, `[4]` of an away manager). It is drawn with the live
  screen and after every ticker event.
- **Stadiums** (`mod2026::stadium_capacity`): the `stadium.capacity` of `data/clubs.json`
  (embedded in the program) by club identity.
- **Crowd** (`crowd::home_crowd`): capacity * share / 100 with share = `BASE_SHARE` of the
  home club's tier + (home reputation - `TIER_REPUTATION`) + (visitor's reputation -
  `TIER_REPUTATION`) / 4 + ((31 * home + 17 * away + 7 * round) mod 9 - 4), kept in 20..=100.
  Integer arithmetic, no random number, nothing stored.
- **Away match** (`live_match::match_draw_live_screen_slots`): when the newspaper record
  holds no spectators, the match is a league match and the home club has no manager, the
  panel shows `home_crowd` of the round `competition_rounds[tier]`. The newspaper record is
  not changed, so the newspaper still treats the match as an away match.
- **Crowd table** (`league_stats::crowd_table`, page `Page::Crowd`): a computer club's row
  sums `home_crowd` over its played home matches (`played_matches`); a manager's club takes
  `values_13a[0]` (home matches), `records[0]` (spectators of the season's league home
  matches) and the manager's stadium. Ordered by the average, then the club id.

## Cards and injuries of the computer opponent

PRD R14 (owner decision 2026-12-10), mod-only. Logic in `crates/bmp-game/src/opponent.rs`,
screen in `crates/bmp/src/game/live_match.rs`.

- **State** (`Runtime::opponent_match`, one `OpponentMatch` per manager): yellow cards left,
  red card possible, substitutions left, the booked players and the players off the pitch
  (bit masks over the club's 20 MANA.DAT name slots), the three counters and the missing
  players. `matchday_play` clears it, the kick-off of a manager's match
  (`season::match_aftermath`) sets it with `OpponentMatch::kick_off` (6 yellow cards and a
  red card in a league match, none in a cup match, 3 substitutions). Not saved.
- **Draws** (`opponent::minute_draws`, called by `minute_events` from
  `matchsim::match_minute_card_injury_events` after the manager's own events): red
  `random_range(0, (level + 5) * 50 + 70 * 20) == 0`, yellow `random_range(0, 5 * level +
  2 * 20 + 37) == 0`, injury `random_range(0, 55 * 20 + 60 * level + 200) == 0`, each followed
  by the draw of a player still on the pitch. A booked player is only drawn again while a red
  card is possible and then gets yellow-red. Nothing is drawn below four players. These
  draws are new: a mod match runs on other random numbers than before R14.
- **Strength** (`opponent::match_strength`, used by `ai::match_simulate_quick_result` and
  `ai::match_goal_chance`): the strength value of a computer club in its running match
  against a manager's club is multiplied by (11 - missing) / 11. `minute_events` returns
  true when a player was lost, and the caller plans the rest of the period again
  (`match_reschedule_chances`), as after a manager's red card or injury.
- **Screen** (`MatchHooks::opponent_event` / `SeasonUi::opponent_event` with empty default
  bodies, `live_match::opponent_event`): the event panel, sound and sprite of the manager's
  event on the computer club's side, the text of `opponent_event_text` with the name of
  `newgame::mana_team_player_name_ptr` (MANA.DAT is read at the first event of a program
  run), then the opponent's column and the panel is cleared (`event_redraw`, split from
  `ticker_event_end`). No substitution screen.

## Assists and cards of the season

PRD R15 (owner request 2026-12-10), mod-only. Logic in `crates/bmp-game/src/match_stats.rs`,
pages in `crates/bmp/src/game/league_stats.rs`.

- **Storage:** a club's cards are bytes 1..=3 of `TeamTable::unknown_22` (yellow, yellow-red,
  red; byte 0 is the cup slot of PRD R9), a player's assists are byte 25 of `Player::name`
  (`ASSISTS_BYTE`; only used while the name ends before it, the longest name has 13
  letters). The original's goal minute probe of the cup rows reads past its table into the
  player records (kept by the port); a mod game's probe can read an assist byte there as it
  reads the letters of a name.
- **Cards of a manager's club** (`season::match_ticker_events`): the yellow and the red card
  events also call `match_stats::add_card` for the manager's club.
- **Cards of the computer opponent** (`opponent::minute_events`): every card of a league
  match is counted for the club.
- **Cards of the other matches** (`match_stats::matchday_computer_cards`, called by
  `matchday_play` after `matchday_assign_ai_scorers` of a league's round): each club of a
  match without a manager plays 90 minutes of `opponent::minute_draws` on a fresh
  `OpponentMatch` and counts its cards. New draws, so the season's random numbers change.
- **Assists** (`season::ticker_chance`: the assistant of a manager's league goal, where the
  original adds 10 to his match rating; `stats::match_assign_ai_scorers` →
  `match_stats::ai_assist`: after a computer club's goal `random_range(0, 2) != 0` gives
  another candidate of the match the assist). `squad::squad_insert_player` clears a
  player's assists with his goals when he joins a manager's club.
- **Season end** (`match_stats::season_reset`, in `season::season_final` next to the
  reputation's update): all cards and assists are cleared.
- **Pages** (`Page::Scorers`, `Page::Assists`, `Page::Cards`): `match_stats::scorer_table`
  (the league goals of `Player::counters`, then fewer games, more assists, pool index),
  `assist_table` (assists, then goals, fewer games, pool index), both 20 rows with a shared
  rank for equal values, and `card_table` (fairness points 1 / 3 / 5, then fewer red and
  yellow-red cards, then the club id).

## Foreign clubs of 2026/27

PRD R16. The original's `MANA.DAT` holds 136 foreign clubs of 1992, and every European cup
draws its first round from all of them (`cups::cup_draw_first_round`,
`random_range(64, 199)`).

- **Data:** `mod2026::write_mod_clubs` writes the name and the three strength bytes of the
  foreign slots 64..199 from `docs/mod2026/data/foreign.json`. The original data and its
  `MANA.DAT` are untouched.
- **Draw:** in a mod game a European cup draws its foreign clubs from its own field
  (`cups::MOD_EURO_FIELDS`: Champions League 64..=108, Europa League 109..=153, Conference
  League 154..=199) instead of 64..=199. The original re-draws a club that is in the row of
  another European cup; the mod compares the cup's own row only, because the fields do not
  overlap and a save from before this change may hold clubs of a field in another cup's row.
- **Random numbers:** the draws of a mod game differ from the original's from the first
  European draw on (another range).
- **Colours of the draw** (`cup_screens::foreign_label_color`): the original colours a foreign
  club's label by its mean strength, the seven colours spread over 75..=92. The mod's fields
  reach from 30 to 99, so a mod game spreads them over 40..=92; with the original's scale
  most clubs would show the palest colour.
- **Effect of the strength** (checked on the owner's request of 2026-12-10 to fit the
  foreign clubs' strength to their market values, which the data does since R16): the
  weekly drift moves German clubs only, so a foreign club keeps the strength of its squad
  value. In 150 simulated seasons with the league phase (PRD R20) the Champions League's
  foreign clubs of strength 95 and more finished on place 7 on average, those of 90..=94 on
  place 10, those of 80..=89 on place 16 and those below 65 on place 30; the Europa League
  and the Conference League show the same order.
  `season::tests::mod_league_phase_follows_the_squad_values` keeps that order.

## Player pool at the season end

PRD R17 (owner request 2026-12-10), mod-only. Logic in `crates/bmp-game/src/pool.rs`.

- **Original** (`season::season_rebalance_player_clubs`): the reshuffle
  (`stats::player_pool_season_shuffle`) returns for each league tier the tier's share of the
  human squads applied to the free pool players; persons of other tiers are moved to random
  clubs of a tier until that number is reached, and the reshuffle runs again. With a manager
  in the 3. Liga a new mod game went from 28 / 36 / 33 free pool players in the three leagues
  to 4 / 31 / 64 after one season end. The reshuffle's own 5 to 15 moves take the player's
  value from a record the original addresses with the pool index instead of a squad slot
  (`stats::pool_value_byte`).
- **Mod** (`pool::season_end`, called instead): two reshuffles without moves (the skills
  drift as in the original), two draws `random_range(5, 15)` for the number of transfers,
  then `pool::transfer` for each: three draws for the mover (the largest gap between
  `pool::level` and the club's standing wins), one draw for a club of
  `reputation::reputation` within `LEVEL_WINDOW` (6) of his level, with fewer than
  `MAX_CLUB_PLAYERS` (4) pool players and no human manager. A player abroad may come back;
  nobody goes abroad.
- **Retirements** (`season::retirements`): after the original's new age and skills a mod
  game calls `pool::new_identity`: the record takes the name of a squad player of its club
  (`mod2026::squad_name`, the embedded `squads.json`) nobody in the pool is named after, the
  youngest of the record's position group (`newgame::POOL_GROUP_BOUNDS`,
  `NAME_SLOT_BOUNDS`); up to 25 years of real age also his age and the skill of his market
  value (two draws, as in a new game). A record whose club is a human's, foreign or none
  joins a random German computer club with room (one draw).
- **Random numbers:** a mod game's season end draws other numbers than the original's.
- **New game:** unchanged (`newgame::assign_pool_players_to_teams`, PRD R12).

## Manager portraits

PRD R18 (owner requests 2026-12-10), mod-only.

- **Sheets** (`docs/mod2026/portraits/sheet.png`, `hires/sheet.png`, `SOURCES.md`,
  `tools/portrait-make.py`): the original's `PIC/0.VGA` is 163x40, four portraits of 40x40 in
  cells of 41 pixels. `sheet.png` holds the mod's 26 portraits, made from photos of coaches,
  in the same cells, and `hires/sheet.png` the same at twice the size. Both are indexed PNGs
  embedded in the program (`mod2026::PORTRAIT_SHEET`, `HIRES_PORTRAIT_SHEET`); the original's
  portraits are not in the repository. The tool needs Pillow, NumPy and rembg (model
  `u2net_human_seg`, which removes the photo's background).
- **Generator** (`mod2026::build`, `mod_portraits`, `mod_palette`): writes `PIC/0.VGA` as
  the source's sheet with one empty column and the mod's portraits behind it (30 faces,
  1229x40) and the 48 portrait colours (`mod2026::portrait_colours`, the sheet's palette
  entries 128..175) into all three palettes of `PIC/1.PAL`. A source whose `PIC/0.VGA` is
  not a sheet of four portraits is refused before anything is written.
- **Fade** (`Host::screen_fade`): the entries `mod2026::MOD_COLOURS` (64..175, crest and
  portrait colours) fade with entries 0..31.
- **2x display** (`mod2026::hires_portraits`, `hires_picture`, `display::hires_side`,
  `Host::load_picture`): picture 0 gets a 2x sheet as its display side when the loaded sheet
  ends with the mod's portraits: the Scale2x images of its first four portraits, computed
  from the loaded sheet, then the mod's 2x portraits; the
  blits of every screen that shows a portrait carry it along (start menu, office and the
  others draw the cell of the manager's slot of the loaded sheet, as in the original).
- **Choice** (`start_menu.rs` `Screen::change_face`, `next_face`): in the original two
  clicks on two portraits swap them (`start_menu_swap_portraits`), and the manager's `slot`
  byte (1..4) names his portrait in the file. With the mod's sheet a click on a portrait
  instead gives the slot the next (right half) or previous (left half) face no other slot
  shows: the face is copied from the file's sheet into the slot's cell of the loaded sheet
  and onto the screen, and `slot` becomes its number. Loading a game copies the faces by
  `slot` as before (`load_game.rs`), which works for any face of the sheet.
- **DEVIATION** (`load_game.rs`): a `slot` beyond the sheet (a mod save with one of the
  mod's portraits, loaded with the original's sheet) is repaired like slot 0, to the slot's
  own number; the original would copy what follows the sheet in memory.
- **Tests:** `crates/bmp-game/tests/mod2026_portraits.rs` (sizes, palette, entries used,
  sources), `mod2026::tests::build_writes_the_portrait_sheet`,
  `hires_portraits_need_the_mod_sheet`,
  `display::tests::load_picture_gives_the_portrait_sheet_its_2x_version`,
  `start_menu::tests::next_face_skips_the_other_slots_faces`, and the scripted run
  `tests/mod2026/faces_2026.port.txt` (`mod2026_playthrough.rs`, goldens `c01-faces`,
  `c02-office`, face numbers in the save).

## Modern rules of the European cups

PRD R19. The original qualifies the champion (Champions' Cup), the DFB-Pokal winner or its
runner-up (Cup Winners' Cup) and the next four of the Bundesliga (UEFA Cup), decides a level
tie by away goals and plays its finals over two legs (`cups::euro_cup_qualifiers_build`,
`cup_tie_winner`, `cup_round_complete`).

- **Qualification:** `cups::mod_euro_qualifiers_build` fills the same rows
  (`competition_slots`, six cells per cup) and the same list by the rules of 2026/27. The
  Champions League's row takes five clubs at most: its sixth cell stays free, because the
  first-round draw reads a row up to its first free cell and a newspaper headline reads
  that cell as a selector.
- **New game:** `GameState::program_start` sets the DFB-Pokal's holder and runner-up of
  2025/26 (`mod2026::DFB_POKAL_WINNER_2026`, `DFB_POKAL_RUNNER_UP_2026`) in a mod game; the
  league shuffle moves the bytes with the clubs.
- **Away goals:** in a mod game `cup_tie_winner` gives `TIE_LEVEL` for every level
  aggregate, and after a shoot-out (home goals with the mark 0x14) its score decides alone.
  This also holds for the mod's relegation play-offs, which had no away goals rule already.
- **Single final:** `cup_draw_next_round` marks a drawn final as a return leg
  (`euro_second_leg_pending`) with the goalless first leg the draw leaves. The match day
  then runs the original's return-leg code: extra time, penalties, winner, holder byte and
  title screen. `league_layout::MOD_EURO_FREE_WEEK` (77) has no European day in the mod's
  calendar, so the finals are played in week 81.
- **Gate:** replaced by the prize money of R48 (see "Finals on neutral ground").
- **Screen:** the cup list shows no first-leg result for the single final
  (`cup_screens`).
- **Saves:** `cups::mod_single_final_fixup` runs when a mod game is loaded
  (`load_game`): it frees week 77 and marks a final that waits for its first leg while a
  European day is still ahead.
- **Random numbers:** a mod game's draws differ from before R19 from the first European
  draw of a new game on (seven German clubs are placed).
- **Tests:** `cups::tests::mod_qualifiers_follow_the_rules_of_2026`,
  `mod_ties_have_no_away_goals_rule`, `mod_final_is_one_match`,
  `mod_fixup_frees_the_first_final_day`,
  `season::tests::mod_season_plays_single_european_finals` (a new game's rows and draws, nine
  European days, three decided finals),
  `mod2026::tests::the_cup_final_of_2026_names_its_clubs`, and the scripted run
  `tests/mod2026/euro_2026.port.txt` (`mod2026_playthrough.rs`, goldens `d01`..`d03`).
  `save_patch single-final` builds a save at a final for a check by hand.
- **Playthrough script:** `playthrough_endless.port.txt` closes an inbox the new draws
  bring up in week 2 and waits longer in automatic play (the season's timing changed).

## League phase of the European cups

PRD R20. The original draws 16 ties of 32 clubs as the first of five rounds
(`cups::cup_draw_first_round`). A mod game plays a league phase of 36 clubs first
(`bmp-game/src/euro_league.rs`).

- **Rounds:** the round counter (`event_state`) keeps its five values: 1 is the league
  phase, 2 the play-offs and then the round of 16, 3 to 5 the quarter-finals, semi-finals
  and the final. A phase byte per cup tells them apart: the number of match days played,
  then `PHASE_PLAYOFF`, then `PHASE_KNOCKOUT`.
- **Store:** 80 bytes per cup in save bytes no traced code reads: the managers'
  `unknown_01f` and `unknown_1c4`, `far_90c2`, `ds_05d6`, `ds_061c` and the upper halves of
  the `cup_first_leg_goals` rows (a mod cup has at most eight two-leg ties once the league
  phase is over, and none during it). A block holds wins and draws (one byte per club), the
  goal difference, a bit mask of the cup's foreign clubs over its field, the seed of the
  league order and the phase. The original writes none of these bytes; a save of the
  original loaded by the mod has zeros there.
- **Clubs and schedule:** `euro_league::draw` takes the German qualifiers of
  `competition_slots` and shuffles the field for the rest. `clubs` rebuilds the 36 clubs
  from the mask and the seed; `schedule` (the circle method, fixed for all cups) gives
  every league index eight different opponents, four at home; the Conference League plays
  its first six days. (Since PRD R22 the schedule comes from `euro_schedule.rs` and
  differs by the number of match days.)
- **Match day:** a cup row holds 16 pairings, a match day has 18. `load_day` puts 16
  of them into the row, among them every pairing with a German club; the other two are
  played by `play_extra_pairings` in a silent pass of the match engine before the
  day's matches, and `Runtime::euro_extra` keeps their half-time and full-time scores for
  the lists. `cups::cup_round_complete` records the day (`complete_day`) and loads the next
  one or draws the play-offs (`next_day_or_playoffs`), later the round of 16
  (`draw_round_of_16`).
- **Managers:** `values_132` keeps its meaning (the round a club is in, or the round it
  went out in): 1 in the league phase; after it 1 for the places 25–36 and 2 for the rest.
  A club of the top eight has no match on the play-off days; the office shows the league's
  day or "Spielfrei" then.
- **Calendar:** `league_layout::mod_calendar` holds the days of
  `MOD_EURO_LEAGUE_WEEKS` and `MOD_EURO_KNOCKOUT_WEEKS`. A day's bits name the cups that
  play: the first two league days are 0x50, without the Conference League. In a mod game
  `season::play_slot_matches` and the minute loop of the match engine honour that mask (the
  original plays all three cups on every European day).
- **Format switch:** there is no marker in the save. `euro_league::active` reads the
  calendar: week 11 is a European day only in the league format. `season_final` installs
  the layout's calendar in a mod game, so a save from before R20
  (`league_layout::mod_knockout_calendar`) finishes its knock-out season and draws the
  league phase at the season end.
- **Screens:** `cup_screens::cup_matches_layout` lists 18 pairings with the head
  "n.Spieltag" or "Play-offs" and no first-leg column in the league phase;
  `screen_euro_league_table` is new (two pages, zone bars in the colours 0x0f, 0x0c and
  0x11, German clubs highlighted, a click on a club opens its information). The history
  (`stats_screens`) names stage 1 of a European cup "Ligaphase" in a mod game; that also
  holds for seasons of a save from before R20.
- **Deviations from the real format:** no pots (they came with PRD R22), tie-break without
  goals scored (the store keeps the goal difference only), free draw from the
  quarter-finals on. Country protection came with PRD R21.
- **Random numbers:** a mod game's stream differs from before R20 from the new game's
  draws on. On a relegation day a mod game no longer runs the minute events of cups 2
  and 3.
- **Tests:** `euro_league::tests` (schedule, draw, store, table, seeding of the play-offs
  and the round of 16), `league_layout::tests::calendars_give_each_tier_its_rounds`,
  `season::tests::mod_season_plays_single_european_finals` (17 European days, three full
  tables), `mod_league_phase_with_a_human_club`,
  `mod_knockout_season_is_followed_by_the_league_phase`, and the scripted run
  `tests/mod2026/euro_2026.port.txt` (goldens `d01`..`d05`).
- **Playthrough script:** `playthrough_endless.port.txt` waits longer in automatic play
  (17 European days instead of nine).

## Five-year ranking, country protection and match day arrows

PRD R21. Not part of the original: its cups draw from all foreign clubs, and a list has no
pages (`bmp-game/src/euro_coeff.rs`, `euro_league.rs`, `cup_screens.rs`).

- **Data:** `docs/mod2026/data/foreign.json` names each club's country (`country`),
  `coefficients.json` the 40 countries with their German names and the real coefficients
  of 2021/22 to 2025/26. Both are compiled into `bmp-game` (`include_str!`); the original
  data is not involved.
- **Store:** `euro_coeff::store` uses the last three bytes of each of the 136 foreign name
  fields (408 bytes): a marker (0xc5), the cup of every foreign club (two bits), and per
  country five season coefficients in eighths of a point and the half points of the running
  season's knock-out rounds. `ensure_ready` writes the real coefficients and cuts the
  foreign names at 19 characters; without the marker all reads give the real ranking. The
  original writes a name with `strcpy` and never reads behind its end.
- **Clubs of the cups:** `euro_league::draw` calls `euro_coeff::allocate` once per season
  (with the Champions League's draw). It orders each country's clubs by strength plus a
  random 0..=9, gives the places of `quota` (and `performance_places`) to the first of
  them, Champions League first, then Europa League, then Conference League, and draws the
  places left among the next club of every country below its `cap` with the weight
  `(strength - 29)^6`, doubled for a country without a club in the cup. `clubs` reads the
  choice back from the store; the field mask of R20 in the cup's block is unused now.
  `cups::MOD_EURO_FIELDS` only serves the knock-out draw of a save from before R20.
- **German qualifiers:** `cups::mod_euro_qualifiers_build` takes Germany's places from
  `euro_coeff::places` (4–1–2 in the order of the cup rows at a new game, so the first
  season is the one of R19).
- **Points:** `cups::cup_round_complete` reports every knock-out day
  (`record_knockout_day`) and every winner of a tie from the quarter-finals on
  (`round_bonus`), `euro_league::draw_round_of_16` the 16 clubs of that round. The league
  phases' wins and draws come from the tables at the season end. `season_final` calls
  `season_rollover` before the qualifiers are built, so the new season's places follow the
  new ranking.
- **Country protection:** `euro_league::league_order` places the clubs on the league
  indices of the fixed schedule, the countries with the most clubs first, each on a random
  index that meets no club of its country (up to 60 tries, then the plain shuffle; the
  result is kept per seed). `apart` swaps the unseeded clubs of a pair of play-off ties
  when that leaves fewer ties inside a country.
- **Screens:** `cup_matches_page` draws the icons 0x28 and 0x27 of
  `tables::screen_fixtures`. In a league phase they show another match day from a copy of
  the state (`euro_league::with_day`, date from `day_week`); with two pages (DFB-Pokal's
  first round) they turn the page, and the panel has the height of the longer page.
  `screen_euro_league_table` pages through the table (2 × 18 clubs) and the ranking
  (2 × 20 countries, `ranking_page_draw`; `places_text` gives "QUALI" for a country without a
  sure place) with the same icons; its OK icon closes it
  (before R21 it led from the first page to the second).
  The draws of a new game run without the icon sheet (`game::run` frees it like the
  original, whose OK icon is a picture of its own), so `cup_matches_page` loads the sheet
  for the arrows there and frees it again.
- **Deviations from the real rules:** no qualifying rounds (a draw by strength instead),
  no place for a foreign title holder, a simplified bonus table, 40 countries instead of
  55, the divisor of a country's coefficient is a fixed number of entered clubs.
- **Random numbers:** a mod game's stream differs from before R21 from the new game's
  European draws on.
- **Tests:** `euro_coeff::tests` (data, real ranking, store and names, allocation by the
  ranking, a season moves the ranking, small clubs stay out),
  `euro_league::tests::the_league_phase_keeps_countries_apart`,
  `the_playoff_draw_keeps_countries_apart`, `another_day_is_shown_from_a_copy`,
  `tests/mod2026_foreign.rs` (`countries_have_a_five_year_coefficient`), and the scripted
  run `tests/mod2026/euro_2026.port.txt` (goldens `d06`..`d08`).
- **Playthrough script:** `playthrough_endless.port.txt` no longer closes an inbox in
  week 2 (the new stream brings no message there) and waits shorter in automatic play: a
  list of two pages and the table screen are one screen each now.

## Pots of the league phase, buttons for the ranking and the statistics

PRD R22. Not part of the original (`bmp-game/src/euro_schedule.rs`, `euro_league.rs`,
`mod2026.rs`, `bmp/src/game/office.rs`, `cup_screens.rs`).

- **Fixture lists** (`euro_schedule.rs`, written by `tools/euro-schedule.py`): `EIGHT_DAYS`
  for four pots of nine (league index `9 * pot + i`) and `SIX_DAYS` for six pots of six
  (`6 * pot + i`) replace the circle method of R20. Eight days: inside a pot club `i`
  hosts club `i + 1` (a ring of nine), and two pots are joined by two matchings with
  different shifts, one of them at home for each side. Six days: one day inside the pots
  (`i` against `i + 3`) and five days on which the pots play a round robin. The script
  only spreads these pairings over the match days (seeded, so its output is fixed) and
  keeps the spread with the shortest rows of home or away matches.
- **Pots** (`euro_league::clubs`): the cup's clubs are sorted by `pot_strength` (falling,
  then by club number) before `league_order` places them. A foreign club's strength is its
  `base_strength`; a German club's is stored at the draw in the cup's block (bytes 72..78,
  one per cell of the cup's row of `competition_slots`; the field mask of R20 lived
  there), because a German club's strength drifts during the season and the table is kept
  by league index.
- **Country protection** (`league_order`): a club gets a random free place of its own pot
  among those that meet the fewest clubs of its country, the countries with the most clubs
  first. The first of 200 tries without such a meeting is taken, else the try with the
  fewest. With the mod's clubs and five German clubs in the Champions League 119 draws of
  all three cups gave no meeting inside a country
  (`the_mods_clubs_stay_apart_in_their_pots`).
- **Ranking screen:** `screen_five_year_ranking` is a screen of its own;
  `screen_euro_league_table` shows the table's two pages only. Both use `paged_screen`.
- **Menu** (`office.rs`): `sub_count` gives the cup submenu a fifth entry in a mod game;
  `mod_submenu_icon_code` draws the cells `mod2026::RANKING_CELL` (43) and
  `STATISTICS_CELL` (42) for it and for the Info submenu's seventh entry. An icon sheet
  without that row (mod data built before R22) falls back to the old button codes.
- **Icon sheet** (`mod2026::mod_buttons`): the generator adds an eighth row of cells to
  `PIC/3.VGA`. Cell 42 is the league table button with "STATISTIK" in place of
  "BUNDESLIGA"; cell 43 keeps twelve rows of the table picture above "5-JAHRE" and
  "WERTUNG". The small font got the glyphs `-`, `5`, `J`, `K`, `T` and `W`. The generator
  refuses a sheet whose cells 12 and 13 do not show the same table picture.
- **Random numbers:** a mod game's stream differs from before R22 from the first European
  match day on (other pairings).
- **Tests:** `euro_schedule::tests` (every pairing once, the opponents per pot, home and
  away), `euro_league::tests::every_club_meets_every_pot`, `a_german_club_keeps_its_pot`,
  `the_mods_clubs_stay_apart_in_their_pots`,
  `mod2026::tests::build_writes_mod_captions_into_the_icon_sheet`,
  `office::tests::mod_submenus_have_the_statistics_and_the_ranking`, and the scripted run
  `tests/mod2026/euro_2026.port.txt` (goldens `d09`, `d10`; `d07`, `d08` through the new
  button).
- **Playthrough script:** `playthrough_endless.port.txt` waits longer in automatic play,
  and both relegation return legs go into extra time in the new stream (four more
  "WEITER").

## Crests of the foreign clubs

PRD R23. The original draws a foreign club in a live match with `PIC/<row + 0x90>.VGA`,
one of four pictures chosen by the match's row on the screen
(`match_draw_live_screen` `2a58:042f`).

- **Pictures:** `docs/mod2026/crests/foreign/<slot>.png` (38x38, the palette of the German
  crests) and `foreign/hires/<slot>.png` (76x76), one per club of `foreign.json`, made by
  `tools/crest-convert.py --foreign` (and `--hires`) from the logos of
  `foreign/SOURCES.md`. The logos were found through the clubs' Transfermarkt numbers in
  Wikidata (property P7223) as the picture of the club's Wikipedia article; three rows
  were set by hand (a missing page picture, a stadium photo, a WebP file).
- **Program** (`bmp-game/build.rs`, `mod2026.rs`): `FOREIGN_CRESTS` and
  `FOREIGN_HIRES_CRESTS` embed the PNGs by club number. `foreign_crest_picture(team)` is
  the picture number `team + 236` (300..435; the original's numbers end at 229, and the
  one-byte numbers left free are too few). `mod2026::build` writes the pictures;
  `hires_crest` finds a foreign picture's 2x version like a German crest's.
- **Live match** (`live_match.rs`, `mod_foreign_crest`): a computer club of 64 and up loads
  its own picture in a mod game when the data directory has it (`Host::has_picture`), else
  the original's picture of the row. The badge cache and the event panel copy it as
  before.
- **Tests:** `tests/mod2026_foreign_crests.rs` (one crest and one 2x crest per club,
  embedded, listed in `SOURCES.md`, size, palette and colour indices, no two alike),
  `mod2026::tests::foreign_clubs_have_crest_pictures`,
  `build_copies_the_data_and_writes_the_marker` (the 136 new pictures).

## Start in the club's own league (withdrawn)

PRD R24, withdrawn by the owner on 2026-12-11. A mod game starts like the original's
(`newgame::init_manager`, label `18bc:3950` of `start_menu_new_or_load`): the start tier
comes from the game's length (2 for an endless game, else 0), and the chosen club changes
places with a random club of that tier that is in no European cup list, which takes over
its league slot and cup places.

- **Removed:** the switch `bmp run --own-league` (`main.rs`), `Host::own_league`,
  `Runtime::mod_own_league`, `newgame::own_league_tier` and its branches in `init_manager`,
  `euro_league::enter_qualified_cups`. The new game's code and random stream are again
  those of the original.
- **Kept:** `euro_league::stages_fixup` (then `league_stage_fixup`), called by `load_game` for mod data. A game
  started with the switch's first version has its managers outside the cups their clubs
  play (the office banner read "Spielfrei" on the cup's days although the match was
  played); while a cup's league phase runs, the fixup sets the stage of every manager whose
  club is among the cup's clubs. Games started with the switch otherwise play on unchanged.
- **Tests:** `newgame::tests::mod_endless_game_starts_in_the_third_tier`,
  `euro_league::tests::draw_fills_each_cup_with_the_chosen_clubs` (the fixup),
  `tests/mod2026_cli.rs` (`own_league_is_gone`).

## Choice between the original and Mod 2026 at the start

PRD R25. The original starts its title picture at once; the port did the same with either
data directory.

- **Start** (`crates/bmp/src/main.rs`, `run_game`): on a data directory without the marker,
  a window run (and a scripted run with `--select`) opens a host on the original's data and
  shows `game::edition::choose` before the intro. `--game original|mod2026` skips the
  screen; `--game original` on mod data is refused. The game then runs on a new host of the
  chosen data directory, which takes over the script's remaining steps
  (`Host::take_script`).
- **Screen** (`crates/bmp/src/game/edition.rs`): the marble background
  (`office_show_cached_background`), the title banner `PIC/4.VGA` as the start menu places
  it, two panels of `tables::panel` with the name in font 3, the season and the list in
  font 2, and three crests each: `PIC/80..82.VGA` of the original's data, and the mod's
  crests from the pictures the program embeds (`mod2026::CRESTS`, `FOREIGN_CRESTS`). The
  mod's crest colours are written into DAC entries 64..127, and `Host::fade_mod_colours`
  makes `screen_fade` fade them on this host without mod data. The pointer over a tile
  redraws its name in white; a left click on a tile fades out and returns the choice. The
  program's version (`game::PROGRAM_VERSION`, as in the settings) stands below the right
  tile; the goldens `e01` and `e02` are compared without it.
- **Mod data** (`crates/bmp/src/moddata.rs`): `default_dir` is the sibling
  `<original>-MOD2026`; `prepare` builds a missing or empty directory with
  `mod2026::build` and writes the stamp `MOD2026.VER` (package version, size and
  modification time of the executable). With another stamp it builds into
  `<dir>.rebuild-<pid>` and copies every file over the directory's, except `*.MAN` and
  `HIGH.*` files the directory already has; a file modified after the last build that
  differs from the new one is first copied to `<name>.OLD`. Nothing but the rebuild
  directory is deleted. A non-empty directory without the marker is refused.
- **Original data:** the screen only reads them. A scripted run without `--select` and a
  run with `--game original` never create the first host, so all scenarios against the
  original data are unchanged; the tile "Original" leads to the same start menu, pixel for
  pixel (`the_original_tile_plays_the_original`).
- **Tests:** `game::edition::tests`, `moddata::tests`, `tests/mod2026_cli.rs`
  (`game_names_the_original_or_the_mod`), `tests/mod2026_playthrough.rs`
  (`start_offers_the_original_and_mod_2026` with the goldens `e01`..`e03`,
  `the_original_tile_plays_the_original`).

## Processor load of a window run

PRD R26. Host code, for both data directories; no game logic, screen or scripted run
changes.

- **Frames** (`crates/bmp/src/host.rs`, `Host::pump`; `crates/bmp/src/gfx.rs`,
  `Gfx::frame_stamp`): v1.0.0 composed, converted and presented a frame every 14 ms.
  `Gfx` now counts the writes of the `vram_write` family (`vram_put`, `vram_update`, the
  transparent `vram_blit_put`); `FrameStamp` holds that count, the display layer's state,
  the CRTC start, the blanking, the visible lines and the shown DAC. The window composes
  (`to_vga`, `to_display`) and presents only when the stamp differs from the last one or
  `Window::needs_frame` (first frame, or a window event since: `Window::invalidate`). The
  intro's raw video frames go to `Window::present` every time; `present_indexed` skips a
  frame whose indexed pixels and DAC equal the shown one.
- **Colour conversion** (`crates/bmp/src/video.rs`, `rgb24`): the 256 colours are converted
  once per frame instead of once per pixel.
- **Vsync** (`Window::open`): the renderer is created without `present_vsync()`; SDL's hint
  `SDL_RENDER_VSYNC=1` switches it on.
- **Title tune** (`crates/bmp-sound/src/mixer.rs`, `Mixer::fill`): after the driver has
  stopped and 49716 native samples in a row stayed below `QUIET` (32), `Mixer::music`
  becomes `None`. `music_poll_status` reads 0 then, as for a stopped tune. Deviation: the
  stopped tune's remaining tone of level 11 ends there.
- **Build** (`Cargo.toml`): `[profile.dev] opt-level = 1`; overflow checks and debug
  assertions stay on.
- **Tests:** `mixer::tests::a_stopped_tune_is_dropped_after_its_silence`; the window tests
  of `host.rs` still get their first frame.

## European match days: results, table and the manager's cup

PRD R27. Mod games with a league phase only.

- **Kept results** (`crates/bmp-game/src/euro_league.rs`, `DayResults`, `remember_day`;
  `Runtime::euro_results`): the store of the league phase is full, so the results live in
  the runtime: goals by cup, match day and pairing in the order of `day_pairings`, `0xff`
  for none. `matchday_play` calls `remember_day` after the day's last period, before
  `cup_round_complete` loads the next day: it copies the cup row's goals and the results
  of the pairings played outside the row (`Runtime::euro_extra`). The pass of those
  pairings and the relegation mode keep nothing.
- **In the save** (`crates/bmp/src/game/disk.rs`, `mod_trailer`, `savegame_write_man`;
  `crates/bmp/src/game/load_game.rs`, `screen_load_game`): a mod game's save ends with
  a block: `BMPMOD26`, a version byte and 864 result bytes, after the twelve tail bytes of
  the original format. `SaveGame::parse` ignores what follows the tail, as the original's
  loader does. The load screen reads the block; without it (an older save, an unknown
  version) the results start empty. The original's saves get no block and stay
  byte-identical. Since PRD R33 the block is built and read by `bmp-game/src/mod_save.rs`
  and has version 2, with the knock-out rounds behind the results.
- **List** (`crates/bmp/src/game/cup_screens.rs`, `cup_list_draw`): a day already played
  (`ListPage::other`, `Other::LeagueDay { played: true }`) draws `DayResults::of` for each pairing, nothing
  for a pairing without a kept result.
- **Table after the day** (`crates/bmp/src/game/live_match.rs`, `matchday_results`): after
  the shoot-out lists, for each listed cup in its league phase, `screen_euro_league_table`
  on `euro_league::with_day_played`, a copy of the state with `complete_day` applied (the
  game itself enters the day afterwards, in `cup_round_complete`). The cups are those of
  `period_end_cup_rows`, so the option of the European lists rules the table too.
- **The managers' cups** (`euro_league::managers_cups`; `period_end`, `matchday_results`):
  the rows of `period_end_cup_rows` and `shootout_cup_rows` are cut down to the cups in
  which a manager's stage (`values_132`) equals the cup's round, the office's test for a
  match day of its own. No such cup, no league phase or a relegation day: all rows, as in
  the original.
- **Loading a save of the play-offs** (`crates/bmp-game/src/state.rs`,
  `check_saved_indices`): `next_day_or_playoffs` and `draw_round_of_16` fill the rest of
  the cup row with `NO_CLUB` (`0xff`), which the index check of `cup_pairings` refused
  (`SavedIndex`), so every save from the play-offs on was reported as damaged. The check
  accepts `NO_CLUB` in the cells of the European rows when `euro_league::active`.
- **Tests:** `euro_league::tests::a_played_day_keeps_its_results`,
  `the_table_after_a_day_comes_from_a_copy`, `a_match_day_shows_the_managers_cups`, the
  load checks in `the_table_seeds_the_playoffs_and_the_round_of_16`;
  `disk::tests::a_save_carries_the_kept_results_after_its_last_byte`. Checked by hand in
  scripted runs: a Bayern game's autosave of 30 September shows the results of the first
  two Champions League days when turned back; its third day lists the Champions League
  only, then the table with three matches; an autosave of the play-offs written before
  the fix loads and shows the final table after the play-offs' list. No golden run covers
  these screens.

## Stadium and training camp pictures in the 2x display

PRD R30, owner requests 2026-12-11. The 2x versions are not in the repository: they are
enlargements of the original's artwork, made on the player's machine.

- **Loader** (`crates/bmp/src/host.rs` `Host::load_picture`, `picture_2x_side`;
  `crates/bmp/src/display.rs` `file_side`, `PICTURES_2X_DIR`): with the display layer on, a
  loaded `PIC/<n>.VGA` without a built-in 2x version (`hires_side`: crests, portraits) gets
  its display side from `PIC2X/<n>.PNG` of the data directory, an 8-bit indexed PNG of the
  game's palette indices (read by `mod2026::decode_crest`). The file must be exactly twice
  as wide and high; anything else is ignored. The blits then carry the blocks as for a
  crest: opaque and transparent blits, the page-2 cache, fades.
- **Tool** (`tools/upscale-pictures.py`): reads `PIC/<n>.VGA` (the RLE of
  `bmp_formats::vga`) and palette 0 of `PIC/1.PAL`, enlarges each region four times with
  `RealESRGAN_x4plus` through `spandrel` on the processor (eight pixels of context around
  the region), reduces it to 2x with a Lanczos filter and picks every 2x pixel's palette
  index by serpentine error diffusion among the indices the picture has within two pixels
  (three quarters of the error are passed on, at most 48 per channel). Index 0 of the
  overlay picture `40` stays transparent exactly where it is. Regions: all of `9`..`20` and
  `40`; in `5` the eight camp pictures inside their frames (79x34 at x 48 and 132, y
  `39 * row + 2`), so the frames and the rating legends stay doubled. The model file is
  fetched from the project's release page into `~/.cache/bmp-upscale/` and refused when its
  SHA-256 sum differs.
- **Sponsor logos** (`crates/bmp-game/src/mod2026.rs` `hires_logos`,
  `SPONSOR_LOGOS_PICTURE`): `hires_picture` gives picture `32` the Scale2x image of the
  loaded sheet, so the contract screen's large and small logos show rounded in the display
  layer. Nothing is stored; the built-in 2x versions come before a `PIC2X` file.
- **Checked:** the display test `a_2x_picture_file_becomes_the_display_side`; by eye in a
  window on a virtual display (Xvfb): the stadium screen and the camp screen of a mod save
  with and without `PIC2X`. The tool itself has no automatic test: it needs the network's
  packages and the original data.
- **Models tried** (2026-12-11, on the stadium, the camps and the logo sheet):
  `RealESRGAN_x4plus` keeps the content and gives the cleanest lines; `x2plus` smears,
  `x4plus_anime_6B` invents structures (a brown tree across a house),
  `realesr-animevideov3` keeps the dither, `realesr-general-x4v3` is close to `x4plus`.
  Scale2x-like filters change next to nothing on these dithered pictures.

## Start money and start skills by game level

PRD R31, owner request 2026-12-11. `crates/bmp-game/src/difficulty.rs` (new) holds the two
values a new manager gets from the game level; `newgame::manager_init_loop` asks it instead
of computing them in place.

- **Original:** `start_balance` gives 1,500,000, and 1,900,000 at the stored level 4 only
  (shown level 1); `start_skill_base` gives `level / 2 + 27` (stored level, 5 = easiest).
- **Mod:** `MOD_START_BALANCE` is a ladder from 1,200,000 (shown level 5) to 1,900,000
  (shown level 0); the skill base is `level + 25`. Both equal the original's at the
  preselected level (shown 2, stored 3), so a mod game at that level draws the same
  numbers as before.
- **Not changed:** the bank's base rate and the training threshold. Both looked like
  oddities at first and are not: the rate only rises at the three easiest levels, which
  ends with the cheapest long loans (table `7 5 3 2 2 2`), and the threshold of the
  easiest level is one lower, so the training effect lifts skills sooner. The comment of
  `season::training_week` said "target" and is reworded.
- **Checked:** `difficulty::tests` (the original's values, the mod's ladder) and
  `newgame::tests::mod_start_money_and_skills_follow_the_level` (a mod endless game at
  each level: balance and the skill range of every player).
- **Not checked:** how much harder a season at level 5 plays with the lower skills; no
  long run was made for it.

## Goal difference column of the European tables

PRD R32, owner remark 2026-12-11. `cup_screens::table_page_draw` set the goal difference
with the number format's padding, which `format_long_thousands` leaves out for a negative
number (as the original does), so negative differences stood left of the others.
`right_aligned_x` now places the text so that it ends at the right edge of three digits in
the selected font. Checked by eye on both pages of a Champions League table after two
match days (a headless run on a saved game); the golden frames of the table show it before
the first match day, without a negative number, and did not change.

## Paging back through the knock-out rounds of the cups

PRD R33, owner request 2026-12-11. Private repository only for now.

- `bmp-game/src/cup_history.rs` (new): `CupHistory` in `Runtime::cup_history` keeps the
  rounds played, six for the DFB-Pokal (the two halves of the 64-club first round by the
  field's half, whichever the game plays first, then the rounds 1 to 4 of the round
  counter) and four per European cup (play-offs to semi-finals); a tie is six bytes: the
  clubs, the goals as the cup row has them and the first leg's goals. `remember_round` is
  called in `matchsim::matchday_play` next to `euro_league::remember_day`, after the day's
  result screens and before `cup_round_complete` overwrites the row; a European round is
  kept after its return leg. A round that is kept takes the later rounds out of the store,
  the first half played of the DFB-Pokal's first round all of them: what is left of an
  earlier season cannot show up. `rounds_over` lists the kept rounds before the current
  one, `with_round` gives a copy of the state with such a round in the cup row.
- `bmp-game/src/mod_save.rs` (new): the block after the original save, taken out of
  `euro_league.rs`. Version 2 is the league results followed by the rounds; version 1
  (results only) is still read. `disk::mod_trailer` and the loader use it.
- `euro_league::with_day` gives its copy the league phase's round counter, so that a
  league match day is listed with all its pairings from a later phase too.
- `cup_screens::cup_matches_page`: `past_pages` lists the pages before the current list
  (league match days, kept rounds) for an office list that is neither a league phase nor
  the two-page first round. An arrow removes the buttons, which restores the background,
  and draws the page with its own panel, since the lists differ in height. `ListPage` has
  an `Other` in place of the flag for another league day; a kept round has no date in its
  head.
- Tests: `cup_history::tests` (what is kept when, the halves' order, the copies, the save
  bytes), `mod_save::tests` (versions 1 and 2), `season::tests::
  mod_season_keeps_the_cup_rounds_played` (a whole season: every round with the ties of
  its size, the clubs of a round are the winners of the round before). Checked by eye on
  headless runs from autosaves of an automatic game: the DFB-Pokal from the semi-finals
  back to the first round's second page, the Champions League from the play-offs back
  into the league match days and from the final back to the round of 16. Not checked: the
  Conference League and the Europa League on screen, and the lists in the 2x window.

## A club outside Europe is not in a European cup

PRD R34, owner report 2026-12-11. `newgame::startup` draws the European cups with no
manager, so `Manager::values_132[1..4]` of a new game's managers stayed 0 instead of
`NOT_IN_CUP`. `euro_league::set_stages`, called with the play-off draw and the draw of the
round of 16, sets every manager whose stage is not `NOT_IN_CUP` and whose club is not in
the draw to the league round, the stage of a club that went out there. The season's log
(`season`, `round_log[e][3]`) then held stage 1 of cup 3, which the history shows as
"Ligaphase Europa League", and `highscore` counted the three stages.

`euro_league::stages_fixup` (the former `league_stage_fixup`, which only put managers
into a running league phase) now also sets `NOT_IN_CUP` for every manager whose club is
not among a cup's clubs. `newgame::new_game` calls it after the draws of a mod game, the
loader as before. `euro_league::first_season_log_fixup`, called by the loader, clears the
European byte of a manager's first logged season when that season was played in the
3. Liga and the byte is a league phase without a title; a log that has moved on past its
50 seasons is left alone. Tests: `euro_league::tests` (the fix-ups), `season::tests::
mod_season_keeps_the_cup_rounds_played` (the stages after a new game and at the season's
end). Checked by eye on a copy of the owner's save: the history's line of 2026/27 reads
"NICHT IM WETTBEWERB".

## An automatic save every game day

PRD R35. `crates/bmp/src/game/office.rs` `office_autosave`, `Session::autosave_day`.

- The original writes `AUTOSAVE.MAN` at the start of an office turn when the month end asked
  for it (months divisible by four). A mod game also writes it at the first office turn of
  every game day: `Session::autosave_day` holds the game day (`GameState::day_counter`) the
  last office turn saw, and a turn on another day saves.
- The value is `None` after the program start and after a load (`load_game.rs`), and the
  first office turn only notes its day: the day a game was started or loaded on writes
  nothing.
- The save's header numbers (save id, key, pad byte) are drawn from the session's random
  generator; the daily save puts the generator back afterwards, so the game's random stream
  is the one of a game without daily saves. The original's own save every fourth month
  draws as before.
- Tests: `office::tests::a_mod_game_is_saved_every_game_day` (not in the original's game,
  not on the first day, once a day, generator untouched). By eye: an automatic mod game
  holds an `AUTOSAVE.MAN` after its first days, months before the original's first save.

## The clubs' own colours in the goal scenes

PRD R36. `crates/bmp-game/src/scene_kits.rs`, `crates/bmp/src/game/goal_scene.rs`
`dress_players`, `docs/mod2026/data/kits.json`.

- The player sheet `PIC\27.VGA` paints the first side with palette entries 17 (shirt) and 16
  (shade) and the second side with 5 and 8; the referee uses neither. For a goal scene of a
  mod game `scene_kits::recolour_sheet` repaints the sheet in memory: in every player cell
  the kit pixels become entries of the mod's own range. In a cell that shows an upright
  figure (kit at most 5 pixels wide) the rows from the fifth kit row on are the shorts.
- The colours are 12 palette entries after the mod's picture colours
  (`scene_kits::KIT_COLOUR_FIRST`, 176..187): shirt, shade and shorts for the home side, the
  away side and the two goalkeepers. They are set at every scene (loading the scene's
  palette resets them) and the host's fades cover them. A shirt's second colour takes the
  place of the shade; a kit of one colour gets a darker (or, when dark, lighter) shade so the
  figure keeps its shape.
- `scene_kits::match_kits` dresses the away side: its home kit, the alternative kit when the
  shirts are closer than `CLASH` (a weighted colour distance), plain white or black when both
  are. `keeper_outfits` picks the two keepers' colours from a fixed list, away from both
  sides and from each other.
- A scene file has no lasting figures: every frame lists its 27 objects ordered by row.
  `scene_kits::keeper_objects` finds each side's goalkeeper (the player nearest his goal line
  in the first frame) and follows him through the frames by the nearest player of his side;
  the scene player draws these objects from a second sheet in the keepers' colours.
- A club's row is its identity (`reputation::club_identity` for the German clubs, the slot
  for the foreign ones), so a club keeps its colours wherever it plays. The manager's club
  has its colours like its name and its crest.
- `kits.json` was built from the infobox of each club's article in the English Wikipedia
  (`pattern_b1`, `body1`, `shorts1`, `pattern_sh1` and the same with `2`) and the kit pattern
  pictures of Wikimedia Commons: the most frequent colour of the shirt's area is the shirt, a
  colour that fills a quarter of it and is clearly different is the second colour.
- The scene player calls `goal_scene(.., kits)` with `None` in the original's game, which
  then plays exactly as before.
- Tests: `scene_kits::tests` (clash rule, outfits, keepers, sheet repaint, keeper tracking,
  every club has kits), `crates/bmp-game/tests/mod2026_kits.rs` (the data). By eye: `bmp
  show-scene 13.T --kits 0,1` and its mirrored run show the two clubs in their colours with
  keepers apart.

## More goal scenes

PRD R38. `crates/bmp-game/src/scene_gen.rs`, `crates/bmp/src/game/goal_scene.rs`
`tore_scene_play`, `crates/bmp/src/game/season.rs` `ScreenSeason::goal_scene`.

- `scene_gen::scene(kind, goal, seed)` builds a `tore::Scene` like a file's: every frame
  holds the 22 players, the referee, the ball, its shadow and the two goal markers, ordered
  by row, with the first side attacking the right goal. The scene player mirrors it for the
  away side, dresses it (R36) and plays it like a file; its author is `MOD 2026`.
- A play is a list of figures with key frames (place and frame) and a list of ball stretches
  (carried by a figure, or flying from a point to a point with a height). A figure's pose
  follows from its movement: the run cycle of its direction (`5,4,3` to the right, `53,54,55`
  to the left, and so on), standing with the face to the ball, or a set pose (header `19,20`,
  keeper dive `12,13,14` or `46,45,44`, arms up `27`).
- The measures were read from the 84 shipped scenes: players run about 2 pixels a frame, the
  ball flies 3 to 8, the keeper dives in the four frames before the ball arrives, sound 2 is
  the cheer and sound 5 the groan. The posts of the right goal stand at (294,28) and
  (314,38) of the pitch picture; a goal ends with the ball in the net behind that line.
- The camera (`camera_of`, `glide`): the first version copied the ball's column in every
  frame. The ball hops at a runner's feet (+3, +4, -1 pixels), so the whole picture did too:
  28 changes of the step in 100 frames and 5.4 turns back a scene, against 11 and 0.12 in the
  shipped scenes. Those let the ball run inside the window (columns 47 to 147) and move in few
  even runs. The play is known before its first frame, so the track is now planned as a whole,
  per axis, by dynamic programming over place and step: whole pixels, the step changes by one
  pixel a frame at most, few changes weighed against keeping the ball's ground point inside
  the window's columns 47 to 147 and rows 51 to 75, and at the goal two frames before the
  ball. It starts with the ball in column 100, or at the goal when that is 14 columns away at
  most. Now 4.3 changes in 100 frames and no turn back along the pitch. The plays and their
  random numbers are the same as before.
- Ten kinds (`scene_gen::Kind`): solo run, through pass, cross, corner, free kick, long shot,
  cut-back, lob, rebound, keeper's mistake; each as a goal or as a miss (saved, wide, over,
  post). A keeper's mistake is always a goal.
- `ScreenSeason::goal_scene` asks `scene_gen::for_chance` for every chance of a mod game:
  `MADE_PERCENT` (90; 50 until 2026-12-16) of 100 get a made scene. The seed comes from the
  game day, the two clubs and a counter of the session (`Session::scene_count`), mixed by a
  hash; the made scene's generator is a xorshift of its own.
- `kind_of` draws among all kinds evenly (a keeper's mistake only for a goal), without the
  kinds of the last three made scenes (`Session::recent_kinds`, not saved).
- The shares, counted in headless automatic play over about four seasons (1047 chances with
  50, 1089 with 90): made scenes 46.2 and 85.3 of 100, plain files 49.1 and 10.0, penalty
  files 4.5 and 4.5, joke files 0.2 and 0.2. The game draws a penalty scene for 1 of 16 goals
  and 1 of 26 misses; nothing else drops a made scene. The files the game draws are the same
  with both values.
- `tore_scene_play` draws the scene file as always, so the game's random numbers are spent
  as before; a made scene then takes the place of a plain file. A penalty (`E`) or joke (`J`)
  draw drops the made scene. A replay shows the same made scene again.
- `bmp show-scene made:<kind>:<goal|miss>:<seed>` draws a made scene into a PNG.
- Tests: `scene_gen::tests` (every kind and end: a whole scene the file reader takes, the
  same seed makes the same scene, a goal rests in the net and a miss does not, nobody
  jumps, the camera is as calm as in the shipped scenes and shows the ball and the goal, the
  kinds come evenly and none again at once, nine of ten chances are made). The long wait of
  `tests/mod2026/playthrough_endless.port.txt` depends on the length of the scenes.

## Archive of the seasons and all-time lists of the players

PRD R37, owner request 2026-12-11. Private repository only for now.

- `bmp-game/src/archive.rs` (new): `Archive` in `Runtime::archive`. It only reads the
  state and draws no random number.
  - Careers: one per person of the player pool, with eight totals (league games, league
    goals, assists, cup games, cup goals, yellow, yellow-red and red cards) of his time at
    a human manager's club: a day's changes count when he was a manager's player before
    and after it, and `Archive::all_time` lists only careers with that flag. The game
    clears a player's counters at the season end and when he joins a manager's club, so
    the archive looks at them around every match day: `before_matches` (in
    `season_main_loop` before `play_slot_matches`, and at the end of `season_final`) only
    notes what the counters hold, `after_matches` adds the day's changes to the career. A
    pool record with another name, or with a younger player who does not play on for a
    manager, is a new person. The cup counters and the cards come from the squad record
    of a manager's player; other players have none.
  - Transfers: a player whose club has another name than at the last look. Clubs are kept
    by name, since promotion and relegation swap club slots. `transfer_paid`, called by
    `transfer_screen` after a manager's purchase or sale, notes the transfer at once with
    its fee or as a loan.
  - Seasons: `season_over`, called in `season` before a manager's season is logged
    (`season_record_manager` clears his crowd records), keeps the season once: tables,
    crowd tables (`league_stats::crowd_table`), scorer and assist lists
    (`match_stats`), the cup rounds of `CupHistory`, the finals (`remember_final`, called
    in `matchsim::matchday_play` next to `cup_history::remember_round`, before the cup row
    loses its marks of extra time and penalties), the European tables
    (`euro_league`) and the transfers noted since the last season.
  - Limits: 50 seasons (the oldest goes), 1000 careers (then the retired one with the
    fewest league games that no slot, transfer or kept season names is reused), 400
    transfers a season, 255 club names.
- `bmp-game/src/mod_save.rs`: block version 3 is the league results, the rounds, the
  archive's bytes and their length as 32 bits little-endian at the very end; versions 1
  and 2 are still read (`Kept::archive` is `None`). The archive's bytes: the club names;
  the careers (name, club, flag "played for a manager", first and last year, eight 16-bit
  totals); 150 slots of 13 bytes (career, counters seen, club, age, flag); the running
  season's transfers (9 bytes each); the four finals; the seasons (year, the managers'
  clubs, 8-byte table rows, 10-byte crowd rows, 6-byte list rows, 6-byte ties, 7-byte
  European table rows, the transfers). An empty archive is 1972 bytes, the first look
  adds about 5 KB of careers, a season about 3.5 KB plus its new careers; two automatic
  seasons made the save 18 KB longer.
- `bmp/src/game/load_game.rs`: a mod save without an archive gets an empty one, which
  takes the running season's counters as the careers' first numbers.
- `bmp/src/game/archive_screens.rs` (new): the overview, the season screen (sixteen text
  buttons below a panel of twenty rows), the all-time lists and the list of the running
  season's transfers (`Archive::running_transfers`). `office`: Info entry 8 in a mod game
  (`sub_count`, `mod_submenu_icon_code`).
- `bmp-game/src/mod2026.rs`: `ARCHIVE_CELL` (44) of the icon sheet's eighth row, the
  mod's own drawing of a cabinet over the caption `ARCHIV` (new glyph `V` of the small
  font). A mod data directory built before has no picture in that cell; the office then
  shows the manager history's button for the archive (`icon_cell_drawn`) until the
  directory is rebuilt, which the start does after a program update.
- `tests/mod2026/golden/d10-info-menu.png`: the Info submenu with its eighth button.
- Tests: `archive::tests` (what a match day adds, cleared counters, cups and cards of a
  manager's player, new persons, transfers with and without a fee, a season kept once,
  the all-time sums, the limits, the bytes), `mod_save::tests` (versions 1 to 3),
  `season::tests::mod_seasons_fill_the_archive` (two whole seasons: the tables are the
  game's own, the cups' rounds lead to their finals, the careers' sums are the sums of
  the game's counters at both season ends, the bytes come back and stay below 8 KB a
  season), `archive_screens::tests` (buttons, pages, titles, columns),
  `office::tests`, `mod2026::tests` (the button). Checked by eye on headless runs: every
  page of both seasons of an automatic game of two seasons; the all-time lists; an
  automatic game of 22 seasons (the overview's two pages, a season in its middle, the
  lists; its save is 127 KB, 93 KB of them the block); a manager's purchase in the
  transfer market, which is listed with its fee at once among the running season's
  transfers and after the season's end in that season; a save of block version 2 (no
  season, the lists from the running season's counters); a mod data directory from
  before the archive (the fallback button). Not checked: a manager's sale and a loan on
  screen (the fee and the loan mark are covered by `archive::tests` only), a game with
  several managers, and the screens in the 2x window.

## Fair cards and injuries

PRD R41, owner request 2026-12-12, mod-only. Logic in `crates/bmp-game/src/matchsim.rs`.

- **Pick** (`mod_pick_event_player`): one `random_range(0, total - 1)` over the weights of
  the listed records that are on the pitch and available, instead of the original's
  rejection loop of `match_pick_event_player` (accepted by `skills[1] - skills[0]`). `None`
  when no weight is left; the event is then dropped.
- **Weights:** `mod_card_weight` is `MOD_CARD_LINE_WEIGHT` (goalkeeper 4, defence 20,
  midfield 16, attack 8) of the record's board row (`mod_line_of_row`: row 7, 5..=6, 2..=4
  and unplaced, 0..=1), plus a half when technique is `MOD_LATE_TACKLER_GAP` (4) or more
  above condition. For a yellow card a booked record has half of it while the red card of
  the match is possible and 0 afterwards. `mod_injury_weight` is the exhaustion clamped to
  50..=150, a third for the goalkeeper.
- **Red card:** the bound of the red card draw in `match_minute_card_injury_events` and in
  `opponent::minute_draws` is multiplied by `MOD_RED_CARD_RARITY` (3).
- **Ban:** `season::match_ticker_events` maps the original's draw of 1..=7 through
  `mod_red_card_ban` to 1, 1, 2, 2, 3, 3, 4 games; the draw itself is unchanged.
- **Random numbers:** a mod match draws other numbers than before (one draw a pick instead
  of two or more a try). The scripted season of `tests/mod2026/playthrough_endless.port.txt`
  took another course: its waiting time, the clicks of the play-off return legs and the
  goldens of the tables and play-offs are new, as are the two mod display goldens of the
  match day.
- The original's data takes the original's path in every place.

## Injuries of today

PRD R42, owner request 2026-12-12, mod-only. Logic in `crates/bmp-game/src/stats.rs`.

- **Table** (`MOD_INJURIES`, 38 `ModInjury { name, weeks, weight }`): entries 0..=17 are the
  original's `INJURY_NAMES` in the original's order with new weeks, 18..=37 are new. The
  weights sum to `MOD_INJURY_WEIGHTS` (270). The injury type is still the byte
  `SquadPlayer::injury` of the save; a mod save may hold 18..=37 there.
- **Injury** (`mod_player_injure`, called by `season::squad_week` and
  `season::match_ticker_events` in a mod game instead of `player_injure`): the form drop of
  the original, one `random_range(0, 269)` over the weights for the type, then the
  original's `random_range(0, weeks / 4 + 1)` on top of the weeks. The weekly countdown
  (`player_suspension_countdown`) is unchanged.
- **Names on screen:** `squad_screen::injury_text` (squad screen and player window) and the
  injury line of the live match read `stats::mod_injury_name` in a mod game instead of
  `UI[53 + type]` / `INJURY_NAMES`.
- **Random numbers:** a mod game draws other numbers than before. The scripted season of
  `tests/mod2026/playthrough_endless.port.txt` has a new waiting time and new goldens of the
  play-offs.
- The original's data takes the original's path in every place.

## Advertising contracts

PRD R8, owner decision 2026-12-08. The logic is in `crates/bmp-game/src/sponsors.rs`; every
site is marked `// MOD2026:`. The save format is unchanged: every value lives in the
original's fields.

- **Brand value** (`sponsors::brand_value`, `stats::advertising_offers_generate`): with the mod
  flag the offer generator uses the brand value instead of `stadium_attraction` plus the
  original's "+20 below 50 with more than 29 fans": the stadium part keeps that bonus up to
  attraction 30 and fades it out by 70 (`sponsors::stadium_points`; the original's 49 gives 69,
  50 gives 50, the mod's 59 and 60), the table position adds -5..+5 once four league games are
  played, the advertising expenses add +1 per 10 000 (at most +5). The base amount draw keeps
  `q` in tenths (`sponsors::base_amount_range`), so the offers grow without the original's
  steps of 5; the fans keep the original's factor; the result is 95 % (`FIXED_SHARE`). The
  game's generator still draws the original's offers (and drops them); the mod's offers draw
  the same formula from a copy of it, so a mod game keeps v1.0.0's random numbers and the
  playthrough goldens stay as they are.
- **Contract screen** (`crates/bmp/src/game/contract.rs`): while no slot is selected, the
  offer panel shows "MARKENWERT: n", "STADION n  TABELLE ±n", "WERBUNG +n  FANS n" (also after
  a change of the advertising expenses).
- **Haggling** (`contract.rs` `haggle_dialogs`, PRD R29): the accept button on a free slot
  asks, under the manager's name, "ANGEBOT: <amount> € / UNTERSCHREIBEN ODER / MEHR VERLANGEN ?"
  with "MEHR !" and "OK". "MEHR !" draws `random_range(0, 99)` from the session's generator
  (`sponsors::haggle_round`): below 30 in the first round, 50 in the second and 70 in the
  third the offer is set to 0 ("Das war zuviel ! / Der Partner ist weg."); else the offer
  stands 4 % of the first amount higher and the question comes again ("NA GUT: <amount> € /
  DER PARTNER WIRD / LANGSAM UNRUHIG...", then "MEINETWEGEN: <amount> € / DER PARTNER SCHAUT /
  SCHON ZUR T]R..."). After the third round the box of the screen shows "Mehr ist nicht
  drin: / <amount> € pro Monat" and the contract is signed at +12 %. "OK" signs what stands.
  The amount shown is `haggle_amount_text`, the amount `raise_signed_contract` gives the
  contract. The offer itself keeps its amount (the shirt offer stays, as in the original).
  Until 2026-12-11 the haggle was one question in mixed case and one draw (+10 %, +5 % or
  gone); the question's lines are drawn in `micro4`, whose lower-case glyphs the original
  never uses.
- **Fan growth** (`finance::month_end`): a successful monthly growth draw adds the original's
  `random(1, 3)` plus one fan per 10 000 of advertising expenses (at most 5); same draws.
- **Extension offers** (`finance::month_end`, `FinanceEvent::SponsorRenewal`,
  `SeasonUi::sponsor_renewals`, `crates/bmp/src/game/season_events.rs`
  `sponsor_renewal_dialogs`): a contract that runs out keeps its full amount for that month's
  income and its partner asks, over the office with the manager's header, "IHR
  TRIKOTSPONSOR WILL / IHR BANDENPARTNER WILL", "2 JAHRE VERL[NGERN:", "<amount> € PRO MONAT"
  (capitals since PRD R29: the lines are drawn in `micro4`) with "JA" / "NEIN". "JA" runs the slot for 24 more months at +10 %, "NEIN" leaves the
  original's tenth. Automatic play accepts. No random draw. The office is drawn with the
  screen off, so the question switches the screen on (`widgets::dialog_two_choice_on`, as
  `dialog_okay` does); until 2026-12-11 it did not, and the game waited for the answer on a
  black screen (owner report: "black screen").
- **Season end** (`season::season_end_bonuses`, `mod_sponsor_season_end`): with a running
  contract, the success bonus (`sponsors::season_bonus_months`: Bundesliga title 2 monthly
  payments, a lower league's title 1, promotion 1, European cup place 1) goes to the balance
  ("Ihre Werbepartner zahlen Erfolgspr{mien."); a promotion raises the running contracts by
  20 % ("Ihre Werbepartner zahlen 20 Prozent mehr.") and then releases them as the original
  does (PRD R40, owner request 2026-12-12; `sponsors::release_contracts` sets their months to
  0, the amounts stay, and the report shows the original's "Werbepartner" dialog); until then
  the mod kept them bound. The free slots are not cut again. A relegation, a refused licence or a fresh start
  cuts them by 25 % ("Ihre Werbepartner k]rzen um 25 Prozent.").
- **Mail about new offers** (PRD R39, R45; `season::advertising_offers_renew`,
  `mod_mail::new_offers`, `sponsors::open_offers`, `new_offers_mail_lines`): the offers are
  drawn anew every second week (`season::day_advance`, day counter divisible by 14) and at the
  season end, as in the original. Right after that draw a manager with a free slot, also one
  released by a promotion, and an offer for it gets a mail: "Es gibt neue Werbeangebote:",
  "Trikot frei: bis <amount> €", "<n> Bande[n] frei: bis <amount> €" (the best offer per month;
  only kinds with a free slot and an offer). Until 2026-12-16 the offer had to pay more than
  the slot paid, and later offers had to be more than 10 % better (`OfferNotice`, gone).
- **Calibration** (owner: the sponsor money must stay in balance with the salaries and the
  costs; the absolute prices stay): expected monthly income from the best shirt offer and the
  best six board offers of one offer round, level 2, simulated against v1.0.0 (2000 rounds
  per scenario), the mod's success bonus spread over twelve months:

  | Scenario | v1.0.0 | Mod | Difference |
  | --- | ---: | ---: | ---: |
  | Bundesliga, start, mid-table (attraction 24, 50 fans) | 361 027 | 346 900 | -3.9 % |
  | Bundesliga, mid-table, attraction 50, 70 fans | 412 204 | 460 346 | +11.7 % |
  | Bundesliga, relegation fight, attraction 50 | 406 290 | 422 749 | +4.1 % |
  | Bundesliga, 3rd and European cup, attraction 80 | 657 887 | 716 114 | +8.9 % |
  | Bundesliga champion, attraction 100, expenses 50 000 | 856 567 | 1 017 170 | +18.7 % |
  | Bundesliga, attraction 100, 16th | 817 549 | 739 921 | -9.5 % |
  | Bundesliga, attraction 49 (the original's peak before the drop) | 525 188 | 436 603 | -16.9 % |
  | Bundesliga, attraction 55 (the original's dip) | 425 698 | 467 722 | +9.9 % |
  | 2. Bundesliga, start, mid-table | 327 865 | 314 925 | -3.9 % |
  | 2. Bundesliga, 2nd and promoted, attraction 40 | 436 631 | 433 513 | -0.7 % |
  | 3. Liga, start, mid-table | 186 240 | 178 889 | -3.9 % |
  | 3. Liga champion | 212 460 | 251 923 | +18.6 % |

  The mean of the scenarios is +2.7 %; an average club earns about 4 % less, success up to
  about 19 % more. Not in the table: the original's promotion release (contracts paid in full
  for ever) is gone, the relegation cut, the extension raise and haggling (+4 %,
  +8 % or +12 % for one, two or three rounds, with the risk of losing the offer in 30, 65 or
  90 of 100 cases since 2026-12-16; PRD R29).

## Program version in the settings

Owner request 2026-12-15. The settings screen's top line names the DOS game's version,
`"V2.0 - ENDE: "` (`FAR:4a20`). `disk::version_line` gives a mod game the version of this
program instead (`"V1.1.1 - ENDE: NIE. (LEVEL 4)"`, from `CARGO_PKG_VERSION`); the original
keeps `V2.0`. Test: `disk::tests::settings_name_the_program_version_in_mod2026_only`.
Checked by eye on a headless run of a mod save: the line fits the panel.

## Stadium picture

PRD R43, owner request 2026-12-15. A mod game draws its own stadium instead of `PIC/9.VGA` to
`20.VGA` and the sheet `PIC/40.VGA`.

- `crates/bmp-game/src/stadium_view.rs`: `StadiumView::of` maps the manager's stadium to the
  stages of the picture; `pictures` lays the stadium, its stalls, its floodlights and its board
  over each other from the embedded sheets of `docs/mod2026/stadium/` (320x240 and 2x) and
  turns the blocks of seats that `blocks.png` names for the share of standing places into
  terraces; `colours` gives the palette entries 188..251: 40 fixed colours and eight shades
  each of the club's two colours (`scene_kits::club_colours`) and of the terraces.
- `crates/bmp/src/game/stadium.rs`: `stadium_draw_view` draws it in place of
  `stadium_draw_picture` when `Host::mod2026` is set; a stadium with floodlights is drawn by
  night, one without by day (`StadiumView::sheets`).
- `crates/bmp/src/host.rs`: the entries fade with the mod's other colours (`MOD_COLOURS`);
  `Host::own_picture` makes a bitmap of an embedded picture and its 2x version.
- The original game calls none of this.

## Mails about news and their switches

PRD R45, owner request 2026-12-16. `bmp-game/src/mod_mail.rs` (new).

- `ModSwitches` in `Runtime::switches`, a bit for each `News` (`Offers`, `Transfers`,
  `Records`) switched off. `disk.rs` `screen_settings` draws the panel (`draw_mod_panels`) and
  takes the clicks in a mod game only.
- `new_offers` (above); `new_on_transfer_list`: `season_main_loop` compares the clubs' players
  on the list (`club_listed`) around `office_turn_start`, the only place that refills it;
  `milestones`: `Archive::after_matches` returns the full hundreds (`archive::Milestone`) a
  match day brought, counted from the careers' totals before and after it.
- `finance::message_queue_add_today` posts a mail like the original's `message_queue_add`
  (template 2, kept for three half-weeks), but dated today (`news::message_post_dated`), so it
  needs no random number. It takes a slot of row 0, which the original never uses, then of
  rows 1 and 2; without a free one there is no mail.
- The original's flag for new messages (`GameState::far_56e2`) counts them in a mod game
  (`news::message_post`, `message_delete`); the office hands the count to
  `screen_messages_inbox`. `messages::mod_messages_click` turns whole pages. A save from before
  has the flag 1 and shows only the newest message by itself, once.
- `mod_save`: the switches are the block `BMPNEWS1` and a byte before the block with the
  archive, whose version and place from the file's end stay as they were.
- Tests: `mod_mail::tests`, `season::tests::the_mails_about_news_come_and_change_nothing` (three
  seasons with every mail and without each kind end in the same state and random numbers),
  `disk::tests::the_settings_switch_the_mails_and_the_charge`,
  `messages::tests::the_mails_about_players_fit_the_panel` (every name of the mod's squads and
  of MANA.DAT).

## Newspaper: everybody who played

PRD R44, tester request 2026-12-16. `news::mark_players_used` notes the players on the pitch in
`Runtime::players_used` (cleared at kick-off, not saved), called by `match_live_period` in every
minute of a mod game; `news::played` is the rule of `rate_players` and `layout_sidebar`. Tests:
`news::tests::mod_newspaper_lists_everybody_who_played`, `mod_player_list_grows_upwards`.
Measured with the mod's and the original's names: the 14 longest names of a squad need at most
four lines.

The same tester found that "ANZEIGEN" in a club's info window did nothing. That was a gap of the
port, not a change of the mod: the goal in another match is now shown in both editions
(`MatchHooks::goal_elsewhere`, `live_match::goal_elsewhere`; BMMAIN.EXE 1f9d:0c3b). In a mod game
the two pairings of a European league match day outside the cup rows (R20) are played before the
live match and are not reported.

## Newspaper: match reports that tell the match

PRD R46, owner request 2026-12-16. `bmp-game/src/match_report.rs` (new) with the texts in
`match_report/texts.rs`, one pool for each situation.

- `news::newspaper_generate` runs the original's analysis, choice and expansion as before, so
  the grades and the random numbers stay the same; in a mod game `mod_match_report` then puts
  the report's headline and body on the page. The report draws its texts with its own generator,
  seeded from the game's, and `Runtime::report_texts` keeps the texts used lately.
- `Runtime::match_log` holds what the match record lacks: who started (`mark_players_used` in the
  first minute), the minute of a sending-off and of an injury (`Runtime::match_minute`), the
  opponent's first sending-off and, from the difference of the goal counters around
  `matchday_assign_ai_scorers`, the opponent's scorers. Cleared at kick-off, not saved.
- `match_ticker_events` clears the assistant of a goal in the match record when the match named
  none (a goal scene that showed one); only the report reads him.
- `NewsEnv::headline_width` measures the headline's font.
- Tests: `match_report::tests` (3000 random matches among them). Read with the mod's data: 101
  papers of three simulated seasons.

## Newspaper: 190 more photos

PRD R47, owner requests 2026-12-16 and 2026-12-17. `docs/mod2026/photos/` holds the pictures by mood (`play`,
`joy`, `grief`) and their sources, made by `tools/newsphoto-make.py`; `build.rs` embeds them.

- `bmp-game/src/news_photos.rs` (new): `choose` draws a photo by the goal difference from the
  original's 30 and the mod's 190 (numbers 1001 to 1190), `own_photo` decodes one of the mod's.
- `news::newspaper_generate` still draws the original's photo, so the game's random numbers stay
  the same; in a mod game `choose` then replaces it with a generator of its own.
  `Runtime::news_photos` keeps the photos shown lately (not saved).
- `newspaper_show` takes a photo of the mod from the program instead of the data directory.

## Finals on neutral ground

PRD R48, owner request 2026-12-17. The original plays the DFB-Pokal's final with the home
side's odds for the club drawn first (`ai::match_simulate_quick_result`, `match_goal_chance`)
and pays both clubs 532 000; the mod's single European finals (R19) did the same and paid each
club the gate of a final at home.

- `cups::mod_neutral_final` tells whether a cup row of a mod game is at its final (not in the
  relegation play-offs, which borrow row 1).
- **Odds:** in such a match a draw of `random_range(0, 1)` decides which club gets the home
  side's odds, once for each planned period and once for each chance, so both clubs have the
  same distribution. The penalty shoot-out had no home side already.
- **Money:** `season::match_gate_receipts_and_aftermath` books nothing at a European final and
  gives it the 76 000 spectators of the DFB-Pokal's; `cup_round_complete` pays
  `cups::MOD_FINAL_PRIZES` to the managers of the winner and the loser.
- **Draw:** `cup_draw_screen_open` treats a European final like the DFB-Pokal's: no question,
  no board, only the pairing.
- **Hooligans:** `news_record_start` keeps its draw but does not set the flag after a final.
- **Random numbers:** a mod game's draws differ from before from the first final on.
- Tests: `cups::tests::mod_finals_are_on_neutral_ground` (8 000 match days of equal clubs: the
  first club wins 50 % of the finals, 80 % with the original's odds), `mod_final_pays_prize_money`,
  `mod_european_final_has_no_draw_question`, `season::tests::mod_european_final_pays_no_gate`,
  `mod_final_has_no_hooligans_at_home`.

## HD view

PRD R49, owner request 2026-12-17; the view itself is by Weyoune. The structure of the code is
described in `uebergabe.md`, the pictures and how they were made in `HD.md` (both German).

- `crates/bmp/src/hd.rs` and `hd/`, `intro/hd.rs`, `assets.rs`: beside the VGA pixels `Gfx` keeps
  an `hd::Cell` per pixel that names the picture or text it came from; `hd::View` draws the window
  from these cells. The screens in `game/` only add which cells their pictures are.
- **Default:** `View::new` starts in HD only if `Ansicht.ini` says `Modern`; the branch `HD`
  started in HD until the player chose otherwise.
- **Title picture:** `View::shows` is true in the original look as well while the shown page holds
  cells of the title picture (`TITLE_SCREEN`).
- **Choice screen:** `game::edition::choose` takes the remembered look and whether HD can be used
  and returns the chosen look; `run_game` writes a changed one to `Ansicht.ini` once the mod's
  data directory exists. The tiles are 16 pixels shorter, and the mod's list has ten lines.
  `Host::offer_hd` switches the display layer and the HD view on for this screen although it runs
  on the original's data, so the screen follows Tab and the buttons; the mod's crests show their
  2x versions there.
- **Inbox:** `messages::hd_panels` puts an `hd::Cell::panel` on each of the three message panels;
  `View` gives the colours 0x18 and 0x19 on a panel of that size (`MESSAGE_PANEL`) light values.
- **Quieter colours:** `hd::calm` mutes strong reds, yellows and greens of the palette. `View`
  applies it to the background and the text of cells only; crests are plain pixels and stay.
- **Wiped panels:** the shaded blue panel (colour 8) stays a panel when a screen wipes part of
  it with that colour (the next page of a list, a cleared line): `hd::Cell::update` keeps the
  panel cell, a block of another colour on it (the cursor of a text field) remembers its place,
  and `Gfx::fill_impl` restores the panel in the whole wiped rectangle when the rectangle touches
  it (below a closed number pad). Until 1.3.0 such an area turned plain and darker.
- **Tactics board:** two players who swap their places show each other's number. The rule
  of `hd::Cell::over` that keeps the number under a ring (the cursor, the mark of the player
  picked up) took a numbered badge from the third on for a ring as well, so the badge drawn
  over the other player kept the old number and its ring; a later move then put the same
  number on the pitch twice. The rule now holds for the ring sprites only (rows 121..135 of
  the board's picture). The data was right all the time, and so was the original look.
  Reported by a player on 2026-12-19, in 1.3.0; `tests/hd/Aufstellung.txt` swaps the forwards.
- **Typeface:** `hd/typeface.rs` outlines `HD/fonts/Tektur.ttf`. `share` is a letter's part of
  its line; `hd::layout` (game text) and `typeface::line` (captions painted into pictures) use
  it. `WIDEST` keeps single letters from being drawn out.
- **Turf:** `hd/pixel2/stadium.rs` `turf` paints the grass once for the whole program;
  `wear` says where it is worn, `chalk` blends the lines into it.
- **Folder:** `assets::folder` takes the `HD` beside the program, else the one of the source tree
  above it (the directory that holds `crates/bmp/hd-files.txt`). Without it, or with a damaged
  file, `typeface::share` counts all letters the same, since text is laid out for HD in the
  original look too.
- The program's own behaviour without a window is unchanged: scripts run in the original look
  unless `BMP_HD_SHOTS` is set.
- Tests: `host::tests::window_host_presents_the_display_layer_with_mod_data_only` (default, title,
  Tab), `assets::tests::the_folder_is_beside_the_program_or_the_source_tree`,
  `game::edition::tests::look_buttons_lie_in_the_strip_between_label_and_hint`, and the tests of
  `hd/`, among them `hd::the_blue_panel_cleared_with_its_own_colour_stays_a_panel`;
  `the_hd_panel_keeps_its_shading_when_a_list_turns_its_page` (`mod2026_playthrough.rs`) turns the
  page of a cup list. A whole season played in both views gives identical save files.

## The newspaper at the end of the season

PRD R51, owner request 2026-12-17. `match_report/outcome.rs` (new) with its texts in
`match_report/texts.rs` (pools `End…`, `QuoteEnd…`, `FansEnd…`, `HeadEnd…`).

- `outcome::of_last_match_day` reads the final table once `competition_rounds` is at the
  league's last round and no match of it is still to be made up for. The European cup comes from
  `cups::euro_cup_qualifiers_build` on a copy of the state, after `euro_coeff::season_rollover`
  as at the season's end; all cup finals are played before the last match day.
- `match_report::write` takes the headline from the outcome's pool, puts its sentence first and
  replaces the manager's comment, the crowd and the table. `news_photos::choose` takes the mood.
- Tests: `match_report::outcome::tests`, `match_report::tests::the_last_match_day_leads_with_the_season`,
  `season::tests::the_last_newspaper_tells_what_the_season_end_does` (for all 56 clubs the
  outcome is what the season's end then does: promotion, relegation, European cups). Looked at
  with the mod's data for every outcome; with the longest club names at least five headlines of
  each kind fit.

## Switch for the charge on a high balance

PRD R50, owner request 2026-12-17. The charge is the original's
(`finance::finance_monthly_expenses`).

- `ModSwitches::wealth_charge` is a fourth bit beside those of the mails, in the same byte of the
  save's block `BMPNEWS1`: the save format is unchanged, and a save from before has it on.
- `finance_monthly_expenses` and `finance_daily_processing` take `wealth_charge`; the season loop
  and the statistics screen (`finance_needed_attendance`, `monthly_finance_text`) hand the switch
  over. The original edition never changes it from on.
- `disk::draw_mod_panels` draws the two panels; the one of the mails is narrower than before and
  its label "Transferliste" is now "Transfers".
- Tests: `finance::tests::monthly_expenses_wealth_charge`,
  `the_month_end_books_the_wealth_charge_only_when_switched_on`,
  `disk::tests::the_settings_switch_the_mails_and_the_charge`,
  `stats_screens::tests::monthly_expenses_follow_the_switch_of_the_wealth_charge`.

## The account book

PRD R52, owner request 2026-12-18. `bmp-game/src/ledger.rs` (new) keeps the books,
`bmp/src/game/finance_screens.rs` (new) shows them.

- **Booking after the fact:** the game changes a balance as before and then tells the book
  (`Runtime::book`, only with mod data). Callees without the runtime are wrapped:
  `Runtime::book_since` books the difference of all balances under one text. The month's
  settlement lists its items (`finance_monthly_income_items`, `finance_monthly_expense_items`);
  the sums the game adds and subtracts are those of before (`total`), a rest of the original's
  clamping at zero is booked as "Ausgleich".
- **Nothing gets lost:** `Ledger::settle` books any difference between a book and its balance
  as `Text::Unexplained` and counts it in `Ledger::unexplained`, which is saved with the
  books. It runs when a game starts, is
  loaded or saved, at the season's turn and when the screens open. The cheat keys change the
  balance without a booking and so show as "Sonstige Buchung".
- **Kinds and texts:** `ledger::Text` (42 values, their numbers are in the saves) with
  `Text::kind`. A booking is 13 bytes: day of the season, text, an argument (club, player,
  lender, stadium part, training camp, cup) and a number (crowd, players paid, boards).
- **Season:** `Ledger::open` notices the new `start_year`, keeps the old season's sums and
  opening balance (`Book::previous`) and drops its bookings.
- **Save:** block `BMPLEDG1` before the block of the switches (`mod_save::trailer`,
  `ledger_block`); the block of the original format and the mod block's version are unchanged.
  A save without it, or with one that cannot be read, starts new books at the load.
- **Original quirk, kept:** a loan's interest is charged in the month's settlement
  ("Kreditzinsen (Monatsabrechnung)") and again when the loan is due ("Kreditzinsen" with the
  lender), as in the original.
- **Screens:** `screen_finance` with the pages `season_draw` (and `chart_draw`), `month_draw`
  and `statement_draw`. Gains and losses use two palette entries of the statistics' gauge
  (0x1f, 0x14) with shades of their own. An amount too wide for its column is shown in
  thousands ("12.346 T"); a text too wide for the statement loses its bracket first.
- **Button:** `mod2026::FINANCE_CELL` (45) in the eighth row of the icon sheet: the picture of
  an account (`FINANCE_PICTURE`) over `FINANZEN`, for which the small font got its `Z`. The
  office shows it as Info entry 9 (`sub_count`, `mod_submenu_icon_code`); mod data from before
  shows the bank's button there until it is rebuilt (`FINANCE_FALLBACK`), which the next start
  of the program does. HD view: `HD/icons/ledger.svg` and the label in `office_art::LABELS`;
  the icon sheet's cells of the mod now number 46.
- **Deviation from the mock-up:** the season's table names the months with three letters, so
  that amounts of tens of millions fit beside the chart; the kind "Sponsoren und Werbung" is
  "Sponsoren und Fernsehen", because the original's eighth contract is the television money and
  the advertising is an expense.
- Tests: `ledger::tests` (seven), `finance_screens::tests` (seven),
  `mod_save::tests` (the block survives, a damaged one is dropped),
  `mod2026::tests::build_writes_mod_captions_into_the_icon_sheet`,
  `office::tests::mod_submenus_have_the_statistics_and_the_ranking`. With the original's data:
  `mod2026_playthrough::endless_game_plays_the_season_to_its_end` (a whole season: no
  unexplained booking, the opening balance plus the bookings is the balance of the save, the
  season before is kept) and `the_account_book_shows_what_the_manager_did`
  (`tests/mod2026/finances.port.txt`: stadium, bank loan, training camp and a transfer by hand,
  play into the winter, the screens against eight golden frames, the save's book entry by
  entry). Both views looked at.

## The needed attendance with the European home games

PRD R53, owner request 2026-12-18. `finance_needed_attendance`
(`bmp/src/game/stats_screens.rs`) divides the year's loss by the league's home games plus
`euro_league::league_home_games`, which counts the days of the league phase's schedule on which
the club is named first; outside a mod game with league phases that is 0. With mod data the
year's loss is taken without the charge on a high balance (`finance_monthly_expenses` with the
charge off), whatever the settings' switch says; the monthly expenses of the screen are
unchanged. The original edition has the original's figure.

## The overall strength on the transfer market, the name of a player with an offer

PRD R54 and R55, two wishes of a player, 2026-12-19. Mod data only.

- **R54:** `transfer_screen::draw_overall_strength` writes "Gesamtstärke: n" into the box below
  the market list for the market row under the pointer (`squad_screen::average_skill`, the
  figure of the squad screen). The hover loop remembers the row it shows; the box is wiped when
  the pointer leaves the list and before a click is handled, because the offer and the bid
  write into the same box without wiping it. Test:
  `the_transfer_market_shows_the_overall_strength_under_the_pointer` (`tests/hd/Transfer.txt`).
- **R55:** `squad_list_draw` fills a bar of colour 0xb behind the name and writes it in colour 8
  where the original only chose colour 0xb for the name (a transfer flag on an own player, in
  the own list and in the market list). The HD view shows the bar as a block that remembers
  its place on the panel. Looked at in both looks with a mark set by hand; no test plays up
  to a real offer.
