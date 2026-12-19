# Mod 2026: Bundesliga Manager Professional with the 2026/27 season

Branch: `mod_2026`, started from tag `v1.0.0` (the complete 1:1 port). Merged
into `main` on 2026-12-11; the branch was dropped on 2026-12-17.

## Goal

The player can start a new game in the 2026/27 season with today's German clubs:
- the 18 clubs of the Bundesliga, the 18 of the 2. Bundesliga and the 20 of the 3. Liga, all as of
  October 2026;
- their current crests, redrawn in the style and size of the original crest pictures;
- their current squads.

Everything else plays like version 1.0.0.

## Ground rules

- **Fidelity:** the 1:1 comparison with the DOS original no longer applies on this branch.
  - The port must still run unchanged with the original, unmodded data. Every existing test and
    visual scenario keeps passing against `~/Apps/bmp-pristine`.
  - Mod behaviour switches on only when the data directory contains the mod data. The detection
    rule: the marker file `MOD2026.DAT` in the data directory (MISSION.md, branch section).
- **Data safety:**
  - Never write into `<repo>/BMP`. It is the owner's play directory.
  - The mod data directory is generated into `~/Apps/bmp-mod2026`, a full copy of
    `~/Apps/bmp-pristine` with the mod files on top.
  - Original game files are never committed.
- **Committed mod assets:** the club and player dataset (JSON) and the converted low-resolution
  crest images (PNG, the original crest size) may be committed. The repository is private.
- **Text format:** names follow the original's format:
  - upper case, CP437 umlauts (`Ä Ö Ü ß` as in `MANA.DAT`);
  - club names at most 22 characters;
  - player names short, in the style of the shipped file: surname only, or an initial plus
    surname when two players of the club share a surname;
  - every name must fit the widths of the screens that show it.
- **Code conventions:** code, comments and docs are in English. Changes to original behaviour are
  marked `// MOD2026:` and listed in `docs/mod2026/CHANGES.md`.

## Facts from the reverse engineering

- **MANA.DAT** (`docs/re/mana.md`) has 64 German club slots and 136 foreign clubs.
  - Each German club has 20 player-name slots.
  - The game uses league groups of 18 / 20 / 20 clubs: indices 0..17, 18..37 and 38..57.
    Slots 58..63 are unused.
  - Blocks 3–5 hold the previous season's table (points, goals, rank).
  - The team editor recomputes the strengths from that table.
- **Crests:** `PIC/<n>.VGA` with n = 80..143, selected by block 1 of MANA.DAT. Format:
  `docs/re/vga.md`.
- **3. Liga:** it has 20 clubs, which fits the third group, the original "Amateur-Oberliga" (20 slots, 38 match days), exactly.
- **2. Bundesliga:** it has 18 clubs today, but the game's second group has 20. This is the only
  league-size mismatch.

## Requirements

### R1 League structure 18 / 18 / 20 (mod data only)

- The 2. Bundesliga has 18 clubs.
- The fixtures, the number of match days, the tables and the season-end rules match the size of
  each league.
- **Promotion and relegation as in 2026:**
  - Bundesliga: 17th and 18th go down; the 16th plays the relegation play-off against the 3rd of
    the 2. Bundesliga.
  - 2. Bundesliga: 17th and 18th go down; the 16th plays the play-off against the 3rd of the
    3. Liga. The 1st and 2nd go up.
  - 3. Liga: 1st and 2nd go up; the 17th to 20th go down into the Regionalliga pool.
- **Club slots** (owner decision 2026-10-24):

  | tier | club slots | clubs | match days | relegated directly | relegation play-off |
  |---|---|---|---|---|---|
  | Bundesliga | 0..17 | 18 | 34 | 2 | 16th vs 3rd of the 2. Bundesliga |
  | 2. Bundesliga | 18..35 | 18 | 34 | 2 | 16th vs 3rd of the 3. Liga |
  | 3. Liga | 36..55 | 20 | 38 | 4 | none |
  | Regionalliga pool | 56..63 | 8 | none | none | none |

  The original keeps these values in tables: team count `DS:225e`, rounds `DS:2262`, relegated
  `DS:2266`, play-off flag `DS:226a`, first rank `DS:226e`, id ranges `DS:2272`. The mod sets them
  to the values above. The original's tier 3, "everything above 58", becomes the pool 56..63.
- **Regionalliga pool:**
  - 8 real Regionalliga clubs of 2026/27, with squads and crests: the **clubs with the most fans,
    the most followers and the most relevance** (owner decision 2026-10-24). Candidates are the
    first teams that play in one of the five Regionalligen in 2026/27. **BFC Dynamo is excluded**
    (owner decision); it still appears in the ranked candidate list. Each candidate is ranked in three measures:
    - fans: average home attendance 2025/26;
    - followers: combined followers on Instagram, Facebook, X and TikTok as of October 2026;
    - relevance: league history (seasons in the Bundesliga, 2. Bundesliga, old Oberliga before
      1963 or DDR-Oberliga) and major titles.
    The 8 clubs with the best average rank over the three measures form the pool. Each value
    records its source and fetch date.
  - The 4 clubs relegated from the 3. Liga swap places with 4 pool clubs, so no club leaves the
    game.
  - The pool clubs that go up were first chosen the way the original picks replacement clubs
    (#177): the same rule, applied to the pool. Since R11 the pool clubs with the best
    reputation go up instead; under the original's rule three of the eight pool slots never
    came up.
- **Relegation play-off 2. Bundesliga vs 3. Liga:** the original only has the play-off between
  tiers 0 and 1. The mod plays the second pairing the same way: the same logic, screens and
  newspaper, with the tier numbers changed.
- **Texts:** the third tier is called "3. LIGA" in every text: tables, newspaper, statistics,
  history, manager offers and the start menu. In the original it is "AMATEUR-OBERLIGA" or
  "AMATEURLIGA".
- **Inventory:** #176 lists every place that hard-codes 18/20/20, 38 or 58: league order lists,
  fixture generator, tables, newspaper, cup qualification, statistics and save games. All of them
  must follow the mod values.
- **Original data:** without `MOD2026.DAT` the game keeps 18 / 20 / 20 and every original rule.

### R1b Three-point rule (mod data only)

- A win gives 3 points, a draw 1 and a loss 0. Tables show the points as a single number, as is
  usual today, instead of the original's "plus:minus" pair, if the column fits. Otherwise the
  "plus:minus" layout stays with the 3-point values.
- **Ranking:** points, then goal difference, then goals scored, as the original ranks apart from
  the points.
- **Everywhere:** every place that computes, stores or shows league points follows the rule:
  tables, newspaper, statistics, eternal table, manager history, season-end ceremonies and the AI
  and finance logic that reads points.
- **Saves:** mod saves keep the save format. The points fields hold the 3-point values.

### R1d Euro instead of D-Mark (mod data only, owner decision 2026-10-24)

- **The unit changes, the amounts do not.** Wherever the currency DM appears, the mod shows "€"
  instead. The game keeps computing and storing the same values, so the balance is unchanged.
- **Texts:** every currency mention changes: "DM", "Mio. DM", "TDM", "D-Mark" and the like.
  - The text to replace is in strings in `crates/bmp` and `crates/bmp-game` (about 40 places)
    and in the newspaper and message templates.
  - The same goes for anything else that prints money: finances, loans, stadium, contracts,
    negotiation, transfers, gate receipts, sponsors, bonuses, statistics and season end.
- **Glyph:** none of the original fonts has a € glyph, and CP437 has none either.
  - Each game font gets one, drawn in that font's style and size, in a free code point. Choosing
    the code point is part of the ticket.
  - The 2x fonts (R5b) get it too.
- **Pictures:** if a picture has "DM" painted into it (check every `PIC/*` the money screens
  use), the generator writes a corrected copy into the mod data directory.
- **Layout:** amounts and their columns stay aligned where "€" (1 glyph) replaces "DM"
  (2 glyphs). The usual German form "1.000.000 €" is used where it fits, otherwise the position
  of the original unit.
- **Original data:** without `MOD2026.DAT` every "DM" stays.

### R1c Real names of the European cups (mod data only)

- **Renames:** in every text that names a European cup (statistics, history, newspaper, draws,
  match day, titles, the manager's trophy cabinet, offers):
  - "Pokal der Landesmeister" / "LANDESMEISTER" → "Champions League" / "CHAMPIONS LEAGUE";
  - "Pokal der Pokalsieger" / "POKALSIEGER" → "Conference League" / "CONFERENCE LEAGUE";
  - "UEFA-Pokal" / "UEFA-Cup" → "Europa League" / "EUROPA LEAGUE".
  (Owner decision 2026-10-25: the Cup Winners' Cup becomes the Conference League and the UEFA Cup
  the Europa League, not the other way round.)
  Abbreviated forms, for example "POKAL DER LANDESM.", get matching short forms ("CHAMPIONS L.",
  "EUROPA L.", "CONFERENCE L.") that fit the same widths.
  **Conference League and Europa League** (owner decisions 2026-10-25, #190, #256): they are wider
  than the names they replace, so their width is measured against the field or the screen at each
  place, not against the original text. The full name is shown wherever it fits there, otherwise
  "CONFERENCE L." / "EUROPA L.". The Champions League stays no wider than the original.
- **Format:** the competitions get new foreign clubs (R16), a new qualification, no away
  goals rule and a single final (R19) and a league phase in place of the first round (R20).
- **Text widths:** every renamed text must fit its original field. Where it does not, a shorter
  form is used and recorded in `docs/mod2026/CHANGES.md`.

### R2 Season 2026/27

- A new game with mod data starts in season 2026/27. With "Histor. Start" it starts in the
  original's 1963/64 instead, with the mod's clubs, squads and rules (owner decision 2026-10-25).
- **Calendar and dates:** whatever the start menu, calendar, newspaper, statistics and history
  derive from the start year shows 2026/27 and the following years, and stays correct across the
  year 2027+ (no two-digit or 19xx overflow).
- **DFB-Pokal:** the cup draw uses the clubs that exist in the mod data.

### R3 Club data

- `docs/mod2026/data/clubs.json` lists every club with:
  - name, league, previous-season table (2025/26 final table: points, goals, rank; the rank
    inside its league as of 2025/26, or 0);
  - crest picture number;
  - source URLs.
- Clubs promoted into the 3. Liga for 2026/27 take their Regionalliga rank.
- **No reserve teams** (owner decision 2026-10-24). The game has no concept of a club's second
  team, so no slot may hold one ("II", "U23", "Amateure"). Each reserve team of the real
  3. Liga 2026/27 (VfB Stuttgart II, TSG Hoffenheim II) is replaced by the next first team in
  sporting order: the clubs relegated from the 3. Liga 2025/26 with the most points that are not
  already in the 3. Liga (Erzgebirge Aue, SSV Ulm 1846). The pool is then filled by the pool rule
  of R1 (fans, followers, relevance), which only takes first teams.
- Strengths are recomputed from the table as the team editor does. 3. Liga clubs get table-based
  strengths too instead of the purely random ones.
- **Points:** MANA.DAT block 3 holds a [plus, minus] pair, and the strength recomputation reads
  it as 2-point values. The generator converts the real 2025/26 table into that pair
  (2 x wins + draws, 2 x losses + draws), so the recomputation keeps its meaning. The 3-point
  rule (R1b) applies to the game played in the mod.

### R4 Squads

- `docs/mod2026/data/squads.json` lists, for each club, the first-team squad as of December 2026
  (first fetched in October 2026, fetched again on 2026-12-09 on the owner's request):
  player name, position and market value in euros, with the source and the date fetched. Raw
  research data such as market values goes under `docs/mod2026/research/`, which the public copy
  leaves out (MISSION.md, Publication).
- **Squad cut:** a club has at most 20 player slots. If the squad is larger, the players with the
  lowest market value are left out. On a tie, the younger player is kept.

### R5 Crests

- Each of the 56 clubs gets a crest picture in its current design (several clubs changed their
  logo since 1992).
- Each crest is converted to the size and palette of the original crest pictures and committed as
  PNG under `docs/mod2026/crests/`. It is written as `PIC/<n>.VGA` by the generator.
- A contact sheet of all 56 crests rendered by the port goes to `progress/`.

### R5b 2x display layer with high-resolution crests and fonts (owner's decision)

The port keeps the original 320x200 (320x240) indexed frame as the logical screen. All game logic
uses it:
- hit tests;
- pixel-colour reads (`get_pixel`, the cheat check, the spinners);
- the headless/script host, screenshots and every visual test.

Beside it, when the mod data is active, the SDL host keeps a second indexed **display buffer at
2x (640x400 / 640x480)**:

- **Drawing:**
  - Every drawing primitive of `crate::gfx` also draws into the display buffer: blit (opaque and
    transparent), fill, line, pixel, XOR draws, text, page copy, clear, scrolling and the mouse
    pointer.
  - Content without a high-resolution version is drawn doubled (nearest neighbour), so it looks
    exactly as before.
- **Palette:** the display buffer uses the same 256-colour palette, so fades, palette changes and
  colour cycling keep working unchanged.
- **High-resolution crests:**
  - The generator stores a 2x (or larger, downsampled to 2x for display) version of each crest in
    the crest palette, under `docs/mod2026/crests/hires/`.
  - Wherever a crest picture is blitted, the display buffer gets the high-resolution version.
  - Every place a crest is drawn is covered: start menu carousel, office, tables, match day, cup
    draws, newspaper and team editor. Ticket 1 lists them.
- **High-resolution fonts:**
  - Each game font (`docs/re/font.md`) gets a 2x version with real 2x detail, not doubled pixels.
    It is drawn as a bitmap font with the same metrics: every glyph is exactly twice the original
    advance and height, so layout, centring and text widths in the logical screen do not change.
  - The 2x fonts are committed as data under `docs/mod2026/fonts/`, together with the tool or
    process that made them.
  - Text drawn through the font routines uses them in the display buffer.
- **Fallback:** the display buffer is presented instead of the logical frame. If it is off, the
  game is unchanged.
  - The layer is off with the original data, and in the headless host.
  - A command-line switch `--lowres` turns it off.
  - **Crest colours** (owner decision 2026-10-25): the crests may use 64 colours of their own in
    palette entries 64..127 (no original picture uses an entry above 31); the mod's `PIC/1.PAL`
    holds them and the fade covers them.
  - The 2x fonts are off by default (owner decision 2026-10-25): the display layer shows the
    original glyphs pixel-doubled, and `--hires-fonts` switches the 2x fonts on.
- **Tests:**
  - Unit tests check that a doubled-only frame equals the nearest-neighbour scale of the logical
    frame for a sample of existing scenarios.
  - Port-vs-port golden frames cover the 2x display of crests and text.

### R6 Generator

- The command `bmp mod2026 build --from <pristine dir> --out <dir>` copies the pristine data and
  writes MANA.DAT, the crest pictures and the marker. The output is deterministic.
- `tools/check.sh` gets a test that runs the generator on the pristine copy and checks:
  - MANA.DAT parses and round-trips;
  - every name fits;
  - every crest decodes.

### R8 Advertising contracts (mod data only, owner decision 2026-12-08)

The advertisers react to more than the stadium, and the contracts work like today's. The money
the contracts bring must stay in balance with the salaries and the other costs (stadium,
training camps, loans): an average club earns about what it earns in v1.0.0; success earns
more, failure less. The absolute prices (DM amounts taken over as euros, R1d) stay.

- **Brand value** (0..100, shown on the contract screen while no slot is selected, with its
  parts) takes the place of the stadium attraction in the offers:
  - the stadium attraction, with the original's bonus for clubs with more than 29 fans
    (+20 below 50) smoothed, so that no stadium expansion lowers the offers (the original
    drops from 69 to 50 at attraction 50);
  - the table position, -5 (last) to +5 (first), once four league games are played;
  - the advertising expenses, +1 per 10 000 a month, at most +5.
  The fans keep the original's factor on every offer.
- **Offers** grow smoothly with the brand value (no steps of 5) and pay a fixed share (95 %)
  of the original's formula.
- **Advertising expenses** add one fan per 10 000 a month to every successful monthly fan
  growth draw.
- **Success bonuses** at the season end, in monthly payments of the running contracts: the
  Bundesliga title 2, the title of a lower league 1, a promotion 1, a European cup place 1.
- **Promotion clause:** the running contracts pay 20 % more and are released as in the
  original (R40; until 2026-12-12 they stayed bound). The original's second cut of the free
  slots to a tenth stays out.
- **Relegation clause:** the running contracts pay 25 % less.
- **Extension offers:** when a contract runs out, its partner offers two more years at 10 %
  more. Declined, the partner pays a tenth, as in the original.
- **Haggling:** before signing an offer for a free slot the player may ask for more money,
  in rounds (R29; until 2026-12-11 one question and one draw: 40 % agreed to +10 %, 35 % to
  +5 %, 25 % walked away).
- **Calibration:** the expected income per scenario is simulated against v1.0.0 and recorded
  in `CHANGES.md`.

### R9 DFB-Pokal of 64 clubs (mod data only, owner decisions 2026-12-09)

- **All German clubs play:** the first round holds all 64 German clubs: the 18 / 18 / 20 league
  clubs and the 8 pool clubs as the amateurs. It is one round more than the original's:
  1. Runde (32 ties), 2. Runde (16, the original's first round), Achtelfinale, Viertelfinale,
  Halbfinale, Endspiel.
- **Pairings:** every Bundesliga club meets a 3. Liga or pool club, the remaining lower clubs
  meet 2. Bundesliga clubs, the 2. Bundesliga clubs left over meet each other; the lower club
  plays at home. The later rounds are drawn as in the original.
- **Date:** the first round is played in the free week 4 of the calendar (early August); the
  other rounds keep the original's dates.
- **Save format unchanged:** the first round's field is stored in a byte of the clubs' table
  records that no original code reads; a cup row holds 16 ties, so the 32 ties are played as two
  halves of 16 on the same day.
- **Order:** the 32 ties stand in the cup list's league order (Bundesliga against Bundesliga
  first, the amateurs among themselves last), shuffled within a group, so the two pages of 16
  read as one list (owner request 2026-12-09).
- **Screens:** the draw fills the board twice, the cup list before the first round has two
  pages of 16 ties; the history and the lists name the new rounds. On the match day the
  half-time, full-time and extra-time results show both pages: the half played first runs
  without screens and its standing at the same minute fills its page; the half with a human
  manager's club plays second, so its live match runs with those screens.
- **Random numbers:** the original's draw still runs on the game's generator (its result is
  dropped), the mod's field comes from a copy, so the draw itself leaves the generator where
  v1.0.0 leaves it; the matches that follow differ, as their clubs do.

### R10 League statistics (mod data only, owner decision 2026-12-09)

- **Where:** a 7th entry of the office's Info submenu (with the Tables' league table button;
  since R22 a button of its own with the caption "STATISTIK").
- **What:** per league (Bundesliga, 2. Bundesliga, 3. Liga, switched by buttons) five pages
  of the current season: the cross table of all results, the tables of the first and the
  second half of the season, the form table of the last 6 matches and the season's records
  (matches, goals, home wins / draws / away wins, clean sheets, the biggest home and away win,
  the match and the round with the most goals, the best attack and defence, the most wins
  and draws).
- **Data:** everything is computed from what the save already holds (the results of every
  round, the fixture list, the rounds played); nothing is stored, the save format is
  unchanged and no random number is drawn.
- **Later:** statistics across seasons (champions, cup winners, past tables) need data the
  save does not keep; they are not part of R10.

### R11 Club reputation (mod data only, owner decisions 2026-12-09)

The original moves the strength of every computer club by a random walk and presses it into
its league's bounds at each season end. After a few seasons FC Bayern München is as good as any
promoted club, and the leagues mix at random. Owner request: a club's standing must count, a
big club must have a very small chance of relegation, a relegated big club must come back,
random outliers must stay possible, and the leagues must still look real after ten years.

- **Reputation:** every German club has a reputation on the strength scale (1..=100). It
  starts at a value set from the club's real standing in 2026 (members, crowds, revenue, the
  last ten league seasons): 99 for FC Bayern München, 91 for Borussia Dortmund, about 74..=89
  for the other Bundesliga clubs, 58..=70 for the 2. Bundesliga, 26..=54 below.
- **Strength follows reputation:** the weekly strength drift keeps its random walk and adds a
  pull towards the reputation. The league a club plays in bounds the pull: a small club in a
  higher league is pulled to that league's lower bound, a big club in a lower league to at
  most 10 points above that league's upper bound.
- **New game:** every computer club starts with the strength of its reputation. The human
  managers' clubs keep the weak start of the original (owner decision).
- **Season form (outliers):** each season start draws a form for each club. 76 of 100 seasons
  are ordinary, 10 are weak and 10 are strong (4..=10 points), 2 are a crisis (12..=22 points
  down) and 2 lie far above the club's standing (10..=18 points up). The form lasts one season.
- **Reputation moves slowly, by results only** (owner decision: "only slowly", "no random
  values"): each season end moves the reputation a twelfth of the way to the level of the
  season. The level is the table place (100 for the champion, 95..=86 for the European
  places, down to 68 for the Bundesliga's last; 74..=54 in the 2. Bundesliga; 56..=32 in the
  3. Liga; 38 without a league) plus 4 for the DFB-Pokal and 8 / 5 / 5 for the three European
  cups. No random number is drawn for it.
- **Promotion from the pool:** the pool clubs with the best reputation go up into the 3. Liga
  (with up to 4 points of luck per club), so a relegated club of standing returns.
- **Save format:** unchanged. The reputation (two bytes) and the season form (one byte) use
  three bytes of the club's table record that the original never reads or writes. A save
  from before R11 holds 0 there and reads as the starting reputation without a form.
- **Balance check:** the report test `mod_long_run_report` plays many seasons and lists every
  club's seasons per league, titles and places. Over 600 seasons of 30 games (20 seasons
  each) FC Bayern München won 45 % of the titles, ended 14th at worst and never went down;
  Borussia Dortmund went down once; thirteen clubs won a title; the mean reputation of every
  club moved by at most 4 points.
- **Not part of R11:** a screen that shows the reputation; an effect of the reputation on a
  human manager's club (crowds, sponsors, transfers).

### R12 Player skills from market values (mod data only, owner decision 2026-12-09)

The original gives the 150 pool players of a new game random skills, names them after players
of Bundesliga clubs only, and gives a player listed on the transfer market fresh skills from
his club's strength. A famous name could be a weak player. Owner request: the players' starting
skills follow the market values of `docs/mod2026/data/squads.json`.

- **Skill from value:** a table maps the market value to a skill: 25 000 euros give 30,
  100 000 give 41, 1 million gives 58, 10 million give 75, 50 million give 87 and 200 million
  give 97, evenly in between. The two playing skills of a pool player land within 4 points of
  it; the third skill stays random as in the original.
- **Names of every league:** a mod game takes the pool names from all 64 German clubs, not only
  the Bundesliga's, so the pool spans weak and strong players as the original's random skills
  did (mean playing skill 57) and cheap players stay on the market (economy memory).
- **Clubs:** a pool player of a mod game stays with the club he is named after, also in an
  endless game, where the original leaves him without a club first. A new game does not
  move 5 to 15 pool players to another club as the original does (owner's report
  2026-12-10: Füllkrug scored for FC Bayern München instead of SV Werder Bremen). The
  season ends follow R17.
- **Transfer market:** a listed player of a mod game keeps his own playing skills instead of
  getting new ones from the listing club's strength.
- **Human managers' squads:** their skills are unchanged. They keep the weak start of the
  original.
- **Real ages** (owner request 2026-12-09): every player of a new mod game who is named after
  a player of the dataset, in a human manager's squad too, is as old as that player is on
  1 July 2026, the first day of the season (15 to 40 years; the original draws 18..=33 years
  for the pool and 19..=31 for a human squad). The mean age of the dataset is 24.8 years, the
  original's human squad has 25, so fees and salaries, which fall with the age, stay at their
  level (economy memory). A pool player older than 32 to 34 years is replaced by a young one
  at the season end, as in the original.
- **Not part of R12:** the skills and ages of players created in later seasons.

### R13 Match day counters of the opponent and crowds (mod data only, owner request 2026-12-10)

The live match shows a human manager's club five counters under its crest (yellow cards, red
cards, injured players, players on the pitch, chances) and the spectators of a home match;
the column of a computer club stays empty and an away match shows "(AUSW.)". Owner request:
show the five counters of the opponent too, the spectators of an away match if that is
possible, and a crowd table in the statistics menu.

- **Opponent's counters:** the column under a computer club's crest shows its five counters.
  The match engine gives cards and injuries only to a human manager's players, so a computer
  club shows 0 cards, 0 injured and 11 players; its chances are counted as the match runs.
  Cards and injuries of computer clubs are a change of the match engine: R14, which fills
  these counters.
- **Stadiums:** `docs/mod2026/data/clubs.json` names the real stadium and its capacity of
  each of the 64 German clubs (Transfermarkt, fetched 2026-12-09).
- **Crowd of a computer club's home match:** the capacity of its stadium times a share: 96 %
  in the Bundesliga, 78 % in the 2. Bundesliga, 55 % in the 3. Liga for a club of the
  league's usual reputation (80 / 62 / 45, R11), one percent more or less for each point of
  the home club's reputation above or below it and for each four points of the visitor's,
  and up to 4 % more or less from match to match; at least 20 % and at most the capacity.
  The number follows from the pairing and the round: nothing is stored, no random number is
  drawn and no money moves. FC Bayern München is always sold out; SC Verl fills about half
  of 5 207 places.
- **Away match:** a league match at a computer club's ground shows this crowd instead of
  "(AUSW.)", in the colour of a sold-out ground when it is full. Cup matches are unchanged
  (the DFB-Pokal already shows a crowd; a foreign ground has no data).
- **Crowd table:** a sixth page "Zuschauer" of the league statistics (R10) ranks the clubs
  of a league by the average crowd of their home matches, with the matches, the total, the
  stadium's capacity and the share filled. A human manager's club shows what the game booked
  for its home matches and the manager's own stadium. The buttons are in three rows: the
  six pages in two, the leagues in the third.
- **Save format:** unchanged.

### R14 Cards and injuries of the computer opponent (mod data only, owner decision 2026-12-10)

The original books cards and injuries only for a human manager's players; the computer club
on the other side always keeps eleven. Owner decision: the computer opponent gets them too,
as a real part of the match.

- **Events:** in a manager's live match the computer club draws the manager's three events
  each minute: a red card, a yellow card and an injury, with the manager's bounds for the
  aggression 20 (the middle of a manager's 0..=40): at level 2 about one yellow card a match,
  a red card in one match of 20 (one of 60 since R41) and an injury in one of 16. As for a
  manager's club, cards
  exist in league matches only (six yellow cards at most, the second one of a player is
  yellow-red, one red or yellow-red card a match); injuries happen in every competition.
- **Effect:** a player sent off leaves the club with one player fewer. An injured player is
  replaced while one of three substitutions is left, after that the club plays on without
  him. Each player fewer takes an eleventh of the club's strength (overall, attack and
  defence) for the rest of the match, and the rest of the period is planned again with it,
  as after a manager's own red card. The club's stored strength is not touched.
- **Display:** the event panel of the live match shows the card or the stretcher on the
  computer club's side with the event and the player's name ("Gelbe Karte: ...", "Gelb-Rote
  Karte: ...", "Rote Karte: ...", "Verletzt: ... (Wechsel)" when a substitute comes on). The
  name is one of the club's 20 players of MANA.DAT; "Ein Spieler" when the player of that
  name plays for another club by now. The opponent's column (R13) counts the cards, the
  injured and the players on the pitch.
- **Not part of it:** a computer club's player is not suspended or injured beyond the match
  and gets no newspaper entry; the results of matches between two computer clubs do not
  change (their cards are statistics, R15).
- **Save format:** unchanged. Everything lives for the one match in the program's memory.

### R15 Assists and cards of the season (mod data only, owner request 2026-12-10)

Owner request: record assists and card statistics, also in the leagues the manager does not
play in.

- **Cards:** every German club counts the yellow, yellow-red and red cards of its league
  matches of the season. A manager's club takes them from its live match, the computer club
  it plays from its own events (R14). The two computer clubs of every other league match draw
  the same events for 90 minutes when the round is booked; these cards are statistics and
  do not change the result. A yellow-red card replaces the player's first yellow card, as in
  the original's squad records. Cup matches have no cards.
- **Assists:** every player of the player pool counts the assists of his league goals of the
  season. A manager's player gets one when the ticker names him as the assistant of a
  league goal (the original draws the assistant for the newspaper and the match rating but
  does not count him). A computer club's pool player gets one for two of three goals of a
  team-mate. A player who joins a manager's club starts again at 0, like his goals.
- **Pages:** the league statistics (R10) get three pages: "Torjäger" (the 20 players of a
  league with the most league goals, with their club, assists and games; the goals are the
  ones the original's top scorer list counts), "Vorlagen" (the 20 players with the most
  assists, with their club, league goals and games) and "Karten", the fairness table (the
  clubs with their matches, yellow, yellow-red and red cards and fairness points: 1, 3 and
  5 a card; the fewest points first). Players with the same goals or assists share a rank.
- **Buttons:** the nine pages stand in three rows of three, the three leagues in a fourth
  column beside them.
- **Limits:** a computer club's players in the assist list are its players of the player
  pool (about two a club), as in the original's top scorer list; cards are counted per club,
  not per player.
- **Save format:** unchanged. The three card counters of a club use three bytes of its table
  record that the original never reads or writes (next to the cup slot of R9); a player's
  assists use the last byte of his 26-byte name field, behind the end of every name. All of
  them are cleared at the season end. A save from before R15 holds 0 there.

### R16 Foreign clubs of 2026/27 (mod data only, owner request 2026-12-10)

Owner request: bring the clubs of the European cups up to 2026. The original's 136 foreign
clubs are those of 1992, and each cup draws its first round from all of them.

- **Clubs:** the 136 foreign slots hold the foreign clubs of the league phases of the
  Champions League, the Europa League and the Conference League 2026/27 (101 clubs), and the
  35 clubs with the highest squad value that played only in the qualifying rounds
  (`docs/mod2026/data/foreign.json`).
- **Fields:** every cup draws its first round from its own field: the Champions League from
  45 clubs, the Europa League from 45 and the Conference League from 46. A field is the
  cup's league phase; the qualifying clubs fill the fields in the order of their squad
  value, the Champions League first. No club is in two fields. (Since R21 the fields hold
  only for a knock-out season of an old save: the league phases take their clubs by the
  five-year ranking.)
- **Strength:** a club's three strength values follow its squad value on Transfermarkt: 76
  at 150 million euros and 12 points for every 2.7 times the value, between 30 and 99. That
  is the scale of the German clubs' reputation (R11): a squad worth as much as FC Bayern
  München's gives 99. The strength must show in the results: in the league phase (R20) the
  clubs worth the most finish at the top on average and the cheapest ones at the bottom
  (owner request 2026-12-10).
- **Names:** upper case in the style of `MANA.DAT`, as the German names of the original
  (`INTER MAILAND`, `ROTER STERN BELGRAD`), at most 19 characters.
- **Format:** unchanged here (32 clubs, two legs; R19 changes the final, R20 brings the
  league phase of 36 clubs). The German qualifiers replace foreign clubs of the draw as in
  the original.
- **Save format:** unchanged. A save from before R16 keeps its 1992 clubs; a new game gets
  the new ones.

### R17 Realistic player pool at the season end (mod data only, owner request 2026-12-10)

Owner request: the computer clubs change players, so the player pool has to be realistic.
The original's season end is not: it spreads the pool over the leagues by the leagues of the
human managers, so with one manager in the 3. Liga nearly every pool player of the Bundesliga
and the 2. Bundesliga is moved to a random club of the 3. Liga; its 5 to 15 moves of a
reshuffle look for a club that suits a value read from the wrong record; and a pool player
who retires comes back as a young player under the same name.

- **No spread over the managers' leagues:** a mod game leaves the pool players in their
  leagues.
- **Transfers:** at every season end as many pool players as the original moves in its two
  reshuffles (twice 5 to 15) change between computer clubs. Of three random players the one
  whose level (the mean of his two playing skills) is furthest from his club's reputation
  (R11) moves, to a random computer club whose reputation is within 6 points of his level
  (the next 6 points when there is none). A strong player of a small club moves up, a weak
  one of a big club moves down.
- **Limits:** no club gives its last pool player away and none takes more than four, so
  every club keeps players for the scorer and assist lists (R15). The players and the clubs
  of human managers take no part.
- **New players:** a pool player who retires is replaced by a player of the mod's squads
  (R4): of the club he played for, the youngest player of his position group nobody in the
  pool is named after (of any position when the group has none left). A player of a human
  manager who retires is replaced at a random computer club. When the new player is at most
  25 years old in the squads, he comes with his real age and the skill of his market value
  (R12); an older one gives only his name, with the original's young age and random skill.
- **Not part of R17:** a message or a newspaper line about these transfers; transfers
  abroad; the youth player of a human manager's squad.
- **Save format:** unchanged.

### R18 Manager portraits (mod data only, owner requests 2026-12-10)

Owner requests: the manager faces in high resolution like the club crests; more faces to
choose from, made after real coaches (Klopp, Mourinho, Kompany, Ancelotti, Guardiola, Kovač,
Rehhagel, Hitzfeld, Trapattoni, Sammer, Lattek, Beckenbauer, Löw, Vogts, Nagelsmann, Ribbeck
and every coach who won the Bundesliga since 1990); they have to look good in the game, a
perfect likeness matters less.

- **Portraits:** the mod's portrait sheet holds the original's four portraits and 26 new
  ones, one per coach: the 16 the owner named, the other champions' coaches since 1990
  (Heynckes, Feldkamp, Daum, Schaaf, Magath, Veh, van Gaal, Flick, Tuchel, Alonso). Each is
  made from a freely licensed photo of Wikimedia Commons (`docs/mod2026/portraits/SOURCES.md`
  with licence and author) by `tools/portrait-make.py`: the person cut out and set on the
  blue background of the original portraits, the faces brought to one brightness and skin
  tone, smoothed into flat patches. The sheet names nobody. The repository holds only the
  new portraits; the generator puts them behind the four of the original data.
- **Colours:** 48 portrait colours of their own in palette entries 128..175, after the crest
  colours (R5); they fade with the screen like these.
- **High resolution:** every portrait has a 2x version (80x80) in the 2x display layer
  (R5b), made from the same photo; the original's four show as their Scale2x image.
- **Choice:** in the start menu of a mod game a click on the right half of a slot's portrait
  gives the slot the next face of the sheet, a click on the left half the previous one; a
  face another slot shows is skipped. This replaces the original's swap of two portraits by
  two clicks, which the choice covers. A new game starts with the original's four faces.
- **Save format:** unchanged. The manager's face number is the byte the original stores
  (1..4 there, 1..30 in the mod). A face the sheet of the data does not hold falls back to
  the slot's own number when the game is loaded.
- **Open for a public release:** the portraits show real persons. The photos' licences
  allow the adaptation; whether the persons' likenesses may ship in a public copy is the
  owner's decision before publishing.

### R19 Modern rules of the European cups, first step (mod data only, owner decision 2026-12-10)

Owner request: modernise the European cups. Their league phase (36 clubs, eight match days)
does not fit the save format (a cup row holds 32 clubs); the owner chose the cheap first
step, the rules that fit the original's knock-out format.

- **Qualification** (the rules of 2026/27, at every season end and for a new game):
  - Champions League: the first four of the Bundesliga, and a German holder of the
    Champions League or of the Europa League who is not among them. At most five German
    clubs; with two such holders the Champions League's holder goes first.
  - Europa League: the DFB-Pokal winner, the best Bundesliga club not yet qualified (the
    fifth, as a rule) and a German holder of the Conference League. A DFB-Pokal winner that
    is already qualified passes its place to the league, which then sends two clubs.
  - Conference League: the next Bundesliga club not yet qualified (the sixth, or the seventh
    when the cup winner's place went to the league).
  - The DFB-Pokal's runner-up no longer qualifies.
- **Season 2026/27:** a new game knows the DFB-Pokal final of 2025/26 (FC Bayern München
  beat VfB Stuttgart), so its European cups hold the real German clubs: Bayern, Dortmund,
  Leipzig and Stuttgart in the Champions League, Hoffenheim and Leverkusen in the Europa
  League, Freiburg in the Conference League. (The original starts with the cup winner of
  1992 in slot 6.)
- **No away goals rule:** a tie that is level on aggregate after the return leg goes to
  extra time and penalties, whatever the away goals. After a shoot-out its score alone
  decides. (The original adds the shoot-out's score to the first leg's goals, so the club
  that lost the shoot-out could go through; the mod's relegation play-offs are free of that
  too.)
- **Final as one match:** the finals of the three cups are one match on the day of the
  original's return leg (9 May); the day of the first leg (25 April) is free. A level final
  goes to extra time and penalties. The club drawn first is the home side, as in the
  DFB-Pokal's final of the original; the other finalist's manager books the gate of a final
  in the own stadium, so both finalists earn what the two legs gave them. (Replaced by R48:
  neutral ground and prize money.)
- **Unchanged:** five rounds of 32 clubs, two legs up to the semi-finals, the draws, the
  money, the prestige of the cups.
- **Save format:** unchanged. A save from before R19 gets the free day when it is loaded,
  and a final that was drawn but not played becomes one match; a final whose first leg was
  played keeps its return leg. The qualification applies from the next season end, the
  running season's draws stay.
- **Not part of R19:** the league phase (R20), pots and country protection, a neutral
  ground for the final in the match engine, prize money.

### R20 League phase of the European cups (mod data only, owner decision 2026-12-10)

Owner request: the league phase after all, 36 clubs and eight match days as in reality, six
match days in the Conference League. R19 left it out because a cup row holds 32 clubs; R20
keeps the table in save bytes the game does not use, so the save format stays.

- **League phase:** each European cup starts with one table of 36 clubs: its German
  qualifiers (R19) and foreign clubs drawn at random from the cup's field (R16; since R21
  chosen by the five-year ranking). The Champions League and the Europa League play eight
  match days, the Conference League six. A club meets a different opponent on every match
  day, half of them at home. The opponents are drawn at random (since R21 without clubs of
  the own country, since R22 from pots by strength).
- **Table:** three points for a win, one for a draw; order by points, goal difference and
  wins. The table shows played matches, wins, draws, losses, goal difference and points on
  two pages of 18 clubs, with the places 1–8, 9–24 and 25–36 marked. It follows the cup's
  list in the office's "Pokal/Europa" submenu.
- **Play-offs:** the places 1–8 go to the round of 16, the places 25–36 are out. The places
  9–24 play two legs: 9/10 against 23/24, 11/12 against 21/22, 13/14 against 19/20, 15/16
  against 17/18 (which of the two is drawn); the better placed club plays the return leg at
  home.
- **Round of 16:** 1/2 against the winners of the ties of 15–18, 3/4 against those of
  13/14/19/20, 5/6 against those of 11/12/21/22, 7/8 against those of 9/10/23/24; the club
  of the top eight plays the return leg at home. Quarter-finals and semi-finals are drawn
  freely as before (no fixed bracket), the final is one match (R19).
- **Calendar:** match days on 6 and 20 September (Champions League and Europa League only),
  4 and 11 October, 1, 15, 22 and 29 November; play-offs on 28 February and 7 March, round
  of 16 on 21 March and 4 April, quarter-finals on 11 and 18 April, semi-finals on 25 April
  and 9 May, finals on 23 May. No league match day moves.
- **Lists:** a match day's list holds all 18 pairings, headed "n.Spieltag"; the play-offs
  are headed "Play-offs". The history calls a club's exit after the league phase
  "Ligaphase".
- **Money and prestige:** unchanged per match. A club in a European cup plays more matches
  than before (four or three home matches in the league phase), so it earns more gate
  money; that is how the real format pays, too.
- **Save format:** unchanged. A save from before R20 plays its knock-out season to the end
  and gets the league phase with the next season.
- **Not part of R20:** pots, goals scored as a tie-break, a fixed bracket after the round
  of 16, a neutral ground for the final, prize money. (Country protection came with R21,
  pots with R22.)

### R21 Five-year ranking, country protection and match day arrows (mod data only, owner requests 2026-12-10)

Owner requests: clubs of one country must not meet in the league phase and in the
play-offs; the clubs of the European cups follow the UEFA five-year ranking (at most four
clubs of a country and so on) with some chance, because the qualifying rounds are not
played; the ranking is shown in the game, but only if it moves with the results; a club of
a country like Andorra must practically never reach a league phase; the list of a league
phase gets the arrow icons of the league's fixtures to page through all match days, and so
does the two-page list of the DFB-Pokal's first round.

- **Countries:** the ranking has the 40 countries of the game's clubs: Germany and the 39
  countries of the foreign clubs (`docs/mod2026/data/foreign.json`, field `country`). A new
  game starts with the real coefficients of the seasons 2021/22 to 2025/26
  (`docs/mod2026/data/coefficients.json`): England, Italy, Spain, Germany, France,
  Portugal.
- **Ranking moves:** at every season end each country gets the coefficient of the season
  just played and its oldest season drops out. A season's coefficient is the points of the
  country's clubs divided by the number of clubs it entered. Points: two for a win and one
  for a draw in the league phases and the knock-out rounds (a match decided on penalties
  is a draw), six for a club in the Champions League's league phase, and for every
  knock-out round reached from the round of 16 on 1.5 in the Champions League, 1 in the
  Europa League and 0.5 in the Conference League. A club that reached no league phase
  counts one point, for qualifying rounds the game does not play. A country enters seven
  clubs (ranks 1–5), six (rank 6), five (ranks 7–15) or four.
- **Places by rank** (Champions League – Europa League – Conference League): ranks 1–4
  4–2–1, rank 5 3–2–1, rank 6 2–2–1, ranks 7–10 1–1–1, ranks 11–15 0–1–1. The two
  countries with the best coefficient of the last season get one more place in the
  Champions League. A country's best clubs take these places; "best" is the strength with
  a little luck, so the same clubs do not finish in the same order every season, and the
  top clubs are there as a rule (owner: that is fine).
- **Places left:** the other places stand for the qualifying rounds and are drawn. A
  country gets at most 4–2–1 clubs (ranks 1–5), 3–2–2 (rank 6), 2–3–2 (ranks 7–15) or
  1–2–2 (the rest). A club's chance grows with the sixth power of its strength, so the
  clubs that stay out are the weakest ones nearly always: in 300 simulated seasons the
  eight clubs below strength 45 reached a league phase 60 times between them (one of them
  once the Champions League), the clubs of Andorra and Gibraltar never.
- **German clubs:** Germany's places follow its rank like any country's. With four–two–one
  the rules of R19 hold as they are; a fifth Champions League place goes to the
  Bundesliga's fifth, and with fewer places fewer clubs qualify (the champion always
  does). The holders' places of R19 stay.
- **Country protection:** in the league phase no club meets a club of its own country. In
  the play-offs the draw of each pair of ties takes the pairing with fewer ties inside a
  country. From the round of 16 on clubs of a country may meet.
- **Display:** the table of a league phase has the arrow icons; after its two pages they
  show the ranking on two pages of 20 countries: rank, country, the five seasons, the sum
  and the places in the three cups, Germany highlighted. The OK icon closes the screen.
  (Since R22 the ranking is a screen of its own with a button in the cup submenu.)
  The places are the sure ones only. A country without any, as a rule from rank 16 on, shows
  "QUALI" instead of "0-0-0": its clubs come in by the places left (owner request 2026-12-17).
- **Match days:** in the office (and after the draw) the list of a league phase has the
  arrow icons; they page through all eight (six) match days with their dates. A day
  already played showed its pairings without results; since R27 it shows them. The list of the DFB-Pokal's first round (R9) shows its two pages with the same
  icons instead of one after the other.
- **Save format:** unchanged. The ranking and the clubs of the cups live in the last three
  bytes of the 136 foreign name fields, which the mod's names (at most 19 characters) do
  not use. A game from before R21 gets the real ranking when its next European season is
  drawn; a league phase running in such a save has no club choice stored, so a new game
  is needed to see R21 from the start.
- **Not part of R21:** foreign title holders (the game does not keep a foreign winner, so
  a holder gets no place of its own), pots (R22), the association club coefficient,
  countries without a club in the game.

### R22 Pots of the league phase, buttons for the ranking and the statistics (mod data only, owner requests 2026-12-10)

Owner requests: a club's eight opponents must not all be top clubs, there has to be one of
every group, as in reality; the five-year ranking cannot be found behind the table's
arrows, it needs a menu entry; the button of the league statistics shows the caption
"BUNDESLIGA" of the league table and should say "STATISTIK".

- **Pots:** the 36 clubs of a league phase are ordered by strength and cut into pots: four
  pots of nine clubs in the Champions League and the Europa League, six pots of six in the
  Conference League. With eight match days a club meets two clubs of every pot, its own
  included, one of them at home and one away. With six match days it meets one club of
  every pot and plays three matches at home.
- **Strength:** a foreign club's strength (R16), which does not change. A German club takes
  the strength it has when the league phase is drawn and keeps that pot for the season.
  Real pots follow the clubs' five-year coefficients; the game keeps none per club.
- **Country protection** (R21) holds inside the pots: a club is placed in its pot so that
  it meets no club of its country.
- **Home and away:** no club plays more than three matches in a row at home or away
  (Conference League: two).
- **Table before the first match day:** the clubs stand in their pots, the strongest first.
- **Five-year ranking:** a fifth button "5-JAHRE WERTUNG" in the office's "Pokal/Europa"
  submenu opens the ranking's two pages (R21). The table of a league phase shows its own
  two pages only.
- **League statistics:** the 7th button of the Info submenu (R10) shows the table picture
  with the caption "STATISTIK".
- **Icons:** both buttons are new cells of the mod's icon sheet, built by the generator
  from the league table button (R1 captions). A data directory built before R22 shows the
  old pictures on these buttons until it is built again.
- **Save format:** unchanged. The strengths of the German clubs at the draw use six bytes
  of the cup's block that were free since R21. A league phase running in a save from
  before R22 gets another order of its clubs, so its table no longer fits: a new game is
  needed.
- **Not part of R22:** pots by a club coefficient, the real draw's rule of at most two
  opponents from one country.

### R23 Crests of the foreign clubs (mod data only, owner request 2026-12-10)

Owner request: the European clubs need their logos, too. The original has four pictures
for all foreign clubs and shows them by the place of the match on the live screen, so a
foreign club has no crest of its own.

- **Crests:** each of the 136 foreign clubs (R16) gets a crest picture in its current
  design, in the size and with the colours of the German clubs' crests (R5, R5b: the
  original's crest colours and the mod's 64 crest colours; no new palette entries).
- **Where:** the live match shows the foreign club's own crest wherever it shows a
  computer club's crest: the four panels and the event panel. Other screens show no crest
  of an opponent, in the original and in the mod.
- **2x display:** every foreign crest has a 2x version, shown by the 2x display layer like
  the German ones (R5b).
- **Sources:** `docs/mod2026/crests/foreign/SOURCES.md` lists the logo of every club; the
  crests are committed as PNG under `docs/mod2026/crests/foreign/` (2x versions under
  `hires/`). The logos themselves are not committed.
- **Data:** the generator writes the crests as new pictures `PIC/300.VGA`..`PIC/435.VGA`
  (club number + 236); the original's pictures are untouched. A data directory built
  before R23 has no such pictures and shows the original's four.
- **Save format:** unchanged; a running game shows the crests once the data is rebuilt.
- **Not part of R23:** crests on other screens (lists, tables, draws), the team editor for
  foreign clubs.

### R24 Start in the club's own league (withdrawn 2026-12-11; owner request 2026-12-10)

**Withdrawn by the owner on 2026-12-11.** The request of 2026-12-10 was a save in which the
manager starts the season with Bayern in the Bundesliga and the Champions League, and
`bmp run --own-league` left every manager's club of a new game in its own league, with that
league's start values. After playing it the owner decided otherwise: "der Verein mit dem
man startet gilt als nobody, alles reale zählt da nicht, man will sich ja weiterentwickeln
von unten her, alle AI Vereine sollten sich wie in real verhalten ... wenn ich mit Bayern
starte dann beginne ich in der 3. Liga und ein anderer spielt dann Euro Pokal", and of the
switch: "fliegt ganz raus".

- **Rule that stays:** the manager's club is a nobody. A new game starts like the
  original's: an endless game moves the chosen club into a random slot of the third tier
  with the third tier's stadium, ticket price, fans and squad level, and the club it changes
  places with takes over its league and its European cup places. Real-world size (stadium,
  crowd, reputation) belongs to the computer clubs (R11, R13).
- **Switch:** removed; `bmp run --own-league` is refused as an unknown argument.
- **Games started with the switch** load and play on as before: nothing in a running game
  depended on it. A save of its first version, in which the first Champions League day read
  "Spielfrei" (owner report 2026-12-11; the manager's cup stage was never set), still gets
  the stage when it is loaded during the league phase.
- **Save format:** unchanged.

### R25 Choice between the original and Mod 2026 at the start (owner request 2026-12-10)

Owner request: a window at the start of the game with two tiles, "Original" and "Mod 2026",
each with a short description of what the game is, drawn in the look of the original.

- **Screen:** `bmp run` on the original's data first shows the choice: the original's title
  banner on the office's marble, below it two panels in the original's look. Each has its
  name in the big heading font, its season, three crests (the original's first three; the
  mod's Bayern, Dortmund and Real Madrid) and a list in the small font of what it is:
  left the game of 1991 unchanged, its clubs, leagues, rules and currency; right the
  clubs and squads of today, 3. Liga, three points and Euro, the DFB-Pokal with 64 clubs, the
  European cups with league phase, haggling with sponsors, the goal scenes in the clubs'
  colours, the newspaper's match reports, the stadiums by day and by night, the league
  statistics and the archive, and the two looks (list renewed on owner request 2026-12-17:
  "passe mal die texte an, da ist ja einiges neues dazu gekommen"). (Until
  2026-12-11 the list said "new sponsors" and "double resolution"; the owner pointed out
  that the sponsors are the original's and that only some pictures are sharper.) The
  line below the tiles ends with the program's version (owner request 2026-12-16). The name
  of the tile under the pointer lights up; a click on a tile starts that game. Closing the
  window ends the program.
- **Mod data:** the mod plays on a data directory of its own: `<original data>-MOD2026`
  next to the original's, or the one of `--mod-data <dir>`. The program builds it when it is
  missing or empty, and builds it again after the program has changed (a stamp file
  `MOD2026.VER` names the program that built it), so the data always fit the program. A
  rebuild keeps the saved games and the high score lists, replaces every generated file and
  keeps a file changed since the last build (the team editor's work) as `<name>.OLD`. A
  directory with files that is no mod data is refused.
- **Without the screen:** `--game original|mod2026` answers the question on the command
  line. A run on a mod data directory (`--data`) plays it as before. A scripted run
  (`--script`) shows the screen only with `--select`, so every existing scenario runs
  unchanged.
- **The original stays the original:** the choice "Original" plays the original's data
  exactly as before; the screen itself writes nothing into it. The branch `main` has no
  such screen and is not touched.
- **Not part of R25:** a way back from a running game to the choice, keyboard control of
  the screen, a choice inside the team editor.

### R26 Processor load of a window run (owner request 2026-12-11)

Owner request after the finding that the game keeps one processor core busy in its window
although it mostly waits for a click. Host code only; the game's logic, screens and sound
are the same, with either data directory.

- **Frames only when the screen changed:** the window composes and presents a frame only
  when the video memory, the palette or the shown page changed since the last one, or the
  window lost its picture (uncovered, resized).
- **No wait for the monitor:** the window no longer synchronises every frame with the
  monitor's refresh, which kept a core busy with some graphics drivers. SDL's environment
  hint `SDL_RENDER_VSYNC=1` switches the wait back on.
- **Title tune:** once the tune has stopped and its output has stayed below level 32 (of
  32768) for a second, the emulated sound chip is dropped instead of running to the end of
  the program. The stopped tune leaves a tone of level 11, which is cut then.
- **Debug build:** built with `opt-level = 1`, since it is the build played during
  development.
- **Measured** on the start menu of the mod in a window: 16 % of a core before the first
  point, 2 % after it (debug build, virtual display); the owner's screen showed about 100 %
  before all of it.

### R27 European match days: results, table and the manager's cup (mod data only, owner requests 2026-12-11)

Owner requests while playing the league phase: a match day that is over should show its
results when the list is turned back to it, the table should follow the results of a
European match day, and that day should show the cup of the manager's club only.

- **Results of the match days played:** the list of a cup's match days (R21) shows the
  results of every day that is over, all 18 pairings. A day played before this change, or
  in a save written before it, shows its pairings without results as before.
- **Table after a match day:** after the results list at the end of a league match day the
  cup's table is shown, with the day in it (two pages, as in the cup menu). It follows the
  option that shows the European lists.
- **The manager's cup only:** on a European match day the lists and tables are those of the
  cups a manager's club is still in. When no manager's club is in one of the day's cups,
  all of them are shown as before. The cup menu of the office still offers every cup.
- **Final table in the play-offs:** the cup menu shows the league phase's table after the
  cup's list until the season ends (R20), so also during the play-offs and the knock-out
  rounds; nothing changed here.
- **Fix, saves from the play-offs on:** the play-off draw and the draw of the round of 16
  leave the cells of the cup's row behind their clubs empty, and the loader refused such a
  save as damaged ("Spielstand ist fehlerhaft"). It now accepts the empty cells in the
  rows of the European cups of a game with a league phase; such saves written before load
  again.
- **Save format:** the original's format is unchanged. A mod save carries 873 more bytes
  after its last byte (a mark, a version and the results of 3 cups x 8 days x 18
  pairings); the original's loader reads nothing there, and a save without them loads as
  before. The game's own state still keeps the tables only.

### R29 Sponsor negotiation in rounds (mod data only, owner requests 2026-12-11)

Owner requests: "eher neue Sponsorenverhandlung, der Text mit der Verhandlung ist nicht
passend zum Rest des Games ... mir ging es auch um die komische Schrift"; of the ways
offered the owner chose rounds: the sponsor names its offer, the player presses MEHR or OK,
up to three rounds, and every round raises the risk that the sponsor walks away.

- **Rounds:** the accept button on an offer for a free slot opens the question with the
  amount that stands. "OK" signs it. "MEHR !" asks for more: the partner gives in by 4 % of
  the first offer, or walks away (the offer is gone until the next offers, as before). The
  chance of walking away is 30 %, 50 % and 70 % in the three rounds (owner decision
  2026-12-16; before 10 %, 25 % and 45 %, with which the first two rounds hardly ever
  failed); after the third the partner says its last word and the contract is signed at
  +12 %.
- **Balance** (R8): asking once keeps the offer in 70 of 100 cases at +4 %, twice in 35 at
  +8 %, three times in 10 to 11 at +12 %. Haggling is a gamble now: it pays only for a
  manager with another good offer on the table.
- **Texts and font:** the question's three lines are drawn in the game's small font, which
  the original uses for capitals only; lower-case letters look broken in it. The mod's
  questions (this one and the extension offer of R8) are therefore written in capitals, in
  the original's tone and spelling ("MEHR VERLANGEN ?", "DER PARTNER SCHAUT SCHON ZUR TÜR...").
  The title is the manager's name, as in the original's questions.
- **Automatic play** signs as offered. The save format is unchanged.

### R30 Stadium and training camp pictures in the 2x display (mod data only, owner requests 2026-12-11)

Owner requests: "Doppelte Auflösung ... kannst du eigentlich auch die Sponsoren und das
Stadion höherauflösend machen? ... und die Bilder der Trainingslager". Of the ways offered
the owner chose to enlarge the original pictures with a free scaler that runs locally; the
look of 1992 stays and gets finer.

- **Not in the repository:** the pictures are the original game's artwork, and so are their
  enlargements. They are made on the player's machine from the player's own data and never
  committed (the crests and portraits of R5b and R18 are the mod's own pictures and stay
  built in).
- **Tool:** `tools/upscale-pictures.py --data <mod data directory>` writes
  `PIC2X/<n>.PNG` into the data directory for the stadium pictures (`PIC/9.VGA` to
  `20.VGA`), their floodlights and scoreboards (`40.VGA`) and the eight training camp
  pictures inside `5.VGA`. Each is enlarged by the Real-ESRGAN network (free, BSD 3-Clause,
  runs on the processor in seconds) and brought back to the picture's own palette colours:
  a 2x pixel takes only a palette index that the picture has within two pixels of its
  place, chosen with error diffusion, so no new colour appears, frames and legends stay as
  they are, and the picture works with every palette and fade as before. The tool needs
  Python with torch, spandrel, Pillow and numpy, and downloads the model once (64 MB,
  checked against its SHA-256 sum).
- **Game:** with the 2x display on, a picture `PIC/<n>.VGA` that has a `PIC2X/<n>.PNG` of
  exactly twice its size is drawn from it in the display buffer. The logical 320x240 frame,
  every hit test and every screenshot stay the original's. Without the file, or with a file
  that does not fit, the picture shows doubled as before. A rebuild of the mod data (R25)
  leaves `PIC2X` alone; deleting the directory brings the doubled pictures back.
- **Sponsor logos:** the ten sponsors of the original stay (owner's choice). Their sheet
  (`PIC/32.VGA`) is shown as its Scale2x image, made from the data when the picture is
  loaded, like the original's four portraits (R18): edges and lettering get rounded, no
  colour is added. The network is not used for them: it melts their lettering. A redrawing
  by hand, which the owner asked for, is still open.
- **Not part of R30:** the camp's cobweb and the other pictures of the game.
- **Save format:** unchanged.

### R31 Start money and start skills by game level (mod data only, owner request 2026-12-11)

The owner asked what the game level does and agreed to a small tweak. The level (shown 0,
the easiest, to 5; 2 is preselected) changes many things in the original, most of them
graded evenly; two things a new manager gets are not:

- **Start money:** the original gives 1.5 million at every level, and 1.9 million at level
  1 only. The mod gives 1.9, 1.7, 1.5, 1.4, 1.3 and 1.2 million at the levels 0 to 5.
- **Start skills of the manager's players** (third tier, endless game): the original draws
  the two playing skills from 29..34 (levels 0, 1), 28..33 (levels 2, 3) or 27..32
  (levels 4, 5). The mod grades them by one point a level, from 30..35 at level 0 to 25..30
  at level 5. The third skill is drawn from 40..60 at every level, as before.
- **Balance:** the preselected level 2 keeps the original's values exactly (1.5 million,
  28..33), so the mod's calibrated economy (sponsors R8, salaries) is the same there; the
  ladder's top is the original's own 1.9 million.
- **Unchanged on purpose:** everything else the level does (line bonus of the manager's
  team, sponsors' offers, crowd, cards, injuries, training threshold, the bank's base
  rate). A first proposal also wanted to turn round the base rate's rule and to level the
  training threshold; a second reading of the code showed that the original already
  favours the easy levels at both places (a base rate that only rises makes the long
  loans the cheapest; the lower threshold lets skills rise sooner), so they stay.
- **Computer clubs:** untouched; the level never changed them.
- **Save format:** unchanged. Only a new game is affected.

### R32 Goal difference column of the European tables (mod data only, owner remark 2026-12-11)

The owner saw that the goal differences of the European cups' tables do not stand in one
column. The number format pads no negative number, so "-3" started at the column's left
edge while "3" was set two places to the right. The difference is now set against the
right edge of its three places, whatever its sign.

### R33 Paging back through the knock-out rounds of the cups (mod data only, owner request 2026-12-11)

The owner asked for the left and right arrows of the European cups' league phase (R21,
R27) in their knock-out rounds and in the DFB-Pokal too.

- In the office the list of a cup's current knock-out round has the two arrow icons. They
  page through what the cup has behind it this season, oldest first, the current list
  last, and around: a European cup's league match days with their results (R27), then its
  play-offs, round of 16, quarter-finals and semi-finals; the DFB-Pokal's first round (two
  pages, 16 ties each), second round, round of 16, quarter-finals and semi-finals.
- A round that is over is shown as it stood when it ended: the ties, the results with the
  marks of extra time and penalties, and for a European tie the return leg with the first
  leg behind it. Its head has no date. A click on a club opens its info as in the current
  list.
- The lists during a match day and the lists of the league phase itself are unchanged.
- The game's state holds a cup's current round only. The rounds played are kept apart and
  a mod save carries them after the original format's last byte, behind the league
  results of R27 (block version 2; a save with version 1 is still read and has no rounds
  to page back to). The original save format is unchanged.
- Local and in the private repository only until the owner says otherwise (his word
  2026-12-11).

### R34 A club outside Europe is not in a European cup (mod data only, owner report 2026-12-11)

The owner's club played its first season in the 3. Liga, and the history of the seasons
named it as a participant of a European cup.

- Cause: the cups of a new game are drawn before its managers exist, so the managers'
  stages of the European cups never got the value "not taking part". The draw after the
  league phase (R20) then took every manager without that value for one whose club went
  out in the league phase. The season's log wrote "Ligaphase" with the last cup's name,
  and the high score counted the stages.
- A new mod game now sets the stages after its draws: a manager whose club is not among a
  cup's clubs does not take part in it.
- A loaded mod game gets the same check, so a running first season is put right, and the
  log of a first season in the 3. Liga loses a league phase that was never played. Later
  seasons were never affected: the season change sets the stages with its own draws.

### R35 An automatic save every game day (mod data only, owner request 2026-12-11)

The owner lost half an hour of play to a question that was asked on a black screen (the
sponsor's extension offer, fixed the same day) and asked for more frequent automatic saves
"in case this happens again". The original asks for `AUTOSAVE.MAN` every fourth month only.

- A mod game is saved to `AUTOSAVE.MAN` at the first office turn of every game day, in
  addition to the original's save.
- Not on the day the game was started or loaded: a game that was loaded to look something
  up does not overwrite the automatic save at once.
- The daily save takes no number from the game's random numbers, so a game runs exactly as
  it would without it.
- The original's game is unchanged.

### R36 The clubs' own colours in the goal scenes (mod data only, owner request 2026-12-11)

The goal scenes show a red side and a blue side, whoever plays. The owner asked for the
right jersey colours, taken from Wikipedia: "the crest does not always tell".

- Every club of the mod's data (the 64 German clubs and the 136 foreign ones) has a home kit
  and an alternative kit in `docs/mod2026/data/kits.json`: the shirt's colour, a second shirt
  colour where the shirt has one (stripes, hoops, halves), and the shorts. The source is the
  kit drawing in the infobox of the club's article in the English Wikipedia.
- In a goal scene of a mod game the home club plays in its home kit. The away club plays in
  its home kit too, unless its shirt is too close to the home club's: then in its
  alternative kit, and where that is too close as well, in plain white or plain black.
- The two goalkeepers wear colours of their own, away from both sides and from each other.
- The colours belong to a club like its name and its crest: the manager's club has them
  too.
- The original's game and its scene files are unchanged; the colours are painted into the
  sprite sheet in memory.

### R38 More goal scenes (mod data only, owner request 2026-12-11)

The original ships 42 scenes of a goal and 42 of a miss; a season shows each of them many
times. The owner asked for more variety.

- A mod game shows nine of ten chances as a scene the port puts together itself (owner order
  2026-12-16; half of them at first); the others are the original's scenes as before.
  Penalties (about 5 of 100 chances) and the rare joke scenes always come from their files,
  so about 85 of 100 scenes shown are made ones.
- The ways to the shot come evenly, and none comes again within the next three made scenes.
- A made scene has a way to the shot (a run with the ball, a through pass, a cross with a
  header, a corner, a free kick over a wall, a long shot, a pass back from the goal line, a
  lob over the keeper, a rebound, a keeper's mistake) and an end (a goal, or a save, a shot
  wide, a shot over, the post). Places, runs and aims are drawn anew every time, so no two
  look alike.
- It is built from the original's figures and measures: the same sprites, run cycles,
  speeds, keeper dives and sounds as the shipped scenes, with all 22 players and the
  referee on the pitch.
- The camera moves as calmly as in the shipped scenes (owner report 2026-12-16: it jerked).
  It does not hang on the ball: it glides to the goal in one even move, never turns back on
  the way, keeps the ball in the picture and stands at the goal when the ball gets there.
- The made scenes take their random numbers from a stream of their own: the game's random
  numbers, and with them every result, are those of a game without made scenes.
- Not done: variants of the shipped scenes themselves (they are lists of frames without
  lasting figures; changing them risks breaking them).

### R39 A mail about new offers for free advertising slots (mod data only, owner request 2026-12-11)

Owner request: "messages ... wenn wir offene sponsoren haben und es neue angebote gibt". A
manager with a free shirt or free boards had to open the contract screen on spec to see
whether new offers had come in.

- **When offers are new:** the game draws every manager's ten shirt offers and ten board
  offers anew every second week of the season and at the season end (as the original does;
  the mod adds no second offer system). That draw is the moment "new offers" come in.
- **The mail:** when a manager has a free slot at that moment and there is an offer for it,
  a mail goes to his inbox, like the original's mail about a finished stadium construction:
  the office opens the inbox at his next turn, and the mail is deleted after three
  half-weeks. It names what is free and the best offer per month:
  "Es gibt neue Werbeangebote: / Trikot frei: bis 124.388 € / 6 Banden frei: bis 30.123 €".
  Only kinds with a free slot and an offer are listed.
- **Free or to be cancelled (owner request 2026-12-16):** a contract the manager may cancel
  after a promotion (R40) counts as free. Whether the best offer pays more than the old
  partner does not matter, "da man ja verhandeln kann". Until then a mail only came for an
  offer that paid more, and after the first one only for clearly better offers; now every
  new round of offers brings one while something is free, and who does not want it switches
  it off (R45).
- **Per manager:** every human manager gets his own mail in his own inbox; computer clubs
  have no advertising contracts.
- **Nothing else changes:** the mail informs. It takes no number from the game's random
  numbers, bears the date of the day and changes no money and no offer.
- The original's game is unchanged.

### R37 Archive of the seasons and all-time lists of the players (mod data only, owner request 2026-12-11)

The owner asked for an overview of the seasons played, in which everything can be looked
up afterwards: tables, European cups, transfers (players only), crowd tables, scorers and
assists; and for an all-time list of the players: most matches, goals, assists and cards.

- The office's Info submenu has an eighth button, ARCHIV. It opens the list of the
  seasons that are over, each with its champion, the winner of the DFB-Pokal and the
  winner of the Champions League. A click on a season opens it.
- A season shows, as they stood at its end: the final tables of the Bundesliga, the
  2. Bundesliga and the 3. Liga; their crowd tables (home matches, average, total, stadium
  and its use in percent); their scorer and assist lists (20 players each); the transfers
  of the players; the rounds of the DFB-Pokal from the first round to the final; and for
  each of the three European cups the final table of the league phase and the knock-out
  rounds from the play-offs to the final. Buttons choose the page and the league, turn
  the pages of a list and go to the season before or after. The clubs of the human
  managers of that season stand out in the usual colour.
- The transfers of a season are the changes of clubs since the season before was closed:
  the summer's changes of the player pool and the purchases, sales and loans of the
  managers. The fee is shown where the game knows it, which is a manager's purchase or
  sale; the pool's own changes have none. The transfers of the running season, which no
  season holds yet, are behind the button TRANSFERS of the overview.
- The all-time lists (button EWIGE LISTE of the overview) rank the manager's own players
  by matches, goals, assists and cards over all seasons including the running one, 100
  places each (owner remark 2026-12-12: "ich wollte nur meine eigenen spieler haben"). A
  player's numbers are those of his time at a manager's club: what he did for a computer
  club before or after is left out, and a player who was sold stays in the lists with what
  he did. A player who is at a manager's club now stands out.
- A season's scorer and assist lists stay league-wide. They hold what the game counts:
  the pool has about two players per computer club, the players the game's own scorer list
  knows, not whole squads. Cards are counted in league matches only.
- A game saved before the archive existed starts its lists with the running season: the
  game clears a player's counters at every season end, so earlier seasons cannot be made
  up.
- A player is the same person as long as his pool record keeps its name: a retired
  player's successor and a youth player start a new career.
- The archive only records. It changes nothing in the game and draws no random number,
  so a mod game runs as before; the original game has no archive.
- A mod save carries the archive after the original format's last byte, behind the
  rounds of R33 (block version 3, about 4 KB per season). The original save format is
  unchanged. Saves with the versions 1 and 2 are still read: their archive starts empty,
  with the running season's counters as the careers' first numbers; the seasons before
  are not made up. The archive keeps 50 seasons like the game's own season log, the
  oldest one goes first; the careers and with them the all-time lists stay whole, up to
  1000 careers, after which a new player takes the place of the retired one with the
  fewest league games whom no kept season names.
- Local and in the private repository only until the owner says otherwise.

### R40 A promoted manager may cancel his advertising contracts (mod data only, owner request 2026-12-12)

Owner request: "du musst dringend wieder reinnehmen, dass wenn ich aufsteige ich die
sponsoren kündigen kann". The original releases the advertising contracts of a promoted
club ("Ihre Werbepartner erlauben es, die Verträge jederzeit zu kündigen. Die Einnahmen
bleiben solange erhalten."); R8 had replaced that by contracts that stay bound.

- After a promotion every running contract of the manager (shirt and boards) is free: he
  may sign a new offer for its slot at any time, and until he does the old partner goes on
  paying. The original's dialog says so in the season's report.
- The 20 % raise of R8 stays: it is what a contract pays until it is replaced.
- A released contract is no running contract any more: it gets no extension offer, no
  success bonus and no relegation cut. A new contract for the slot is an ordinary one.
- The mail about new offers (R39) comes for a released slot as for any free one.
- The original's game is unchanged.

### R41 Cards and injuries hit the players fairly (mod data only, owner request 2026-12-12)

Owner question: "wieso bekommen bestimmte spieler ständig rote karten? gibt es da ein
verstecktes attribut?", then "passe das realistischer an". The original picks the player of a
card or an injury by technique minus condition: a player whose technique is four or more
above his condition is always accepted, one with at least as much condition in one of
eleven tries. One or two players of a squad take nearly every card, and the same players
nearly every injury; a straight red card comes in every fourth match at full aggression and
bans for up to seven games.

- **Who gets a card:** every player on the pitch can, weighted by his line on the tactics
  board: defence 20, midfield 16, attack 8, goalkeeper 4. A player whose technique is four or
  more above his condition comes late into his tackles and has half as much again; no other
  trait of the player counts.
- **Booked players are careful:** a booked player has half the weight for the next yellow
  card (which sends him off with yellow-red), and none once the team's red card of the match
  is used.
- **Who gets injured:** every player on the pitch, weighted by his exhaustion (50..=150); the
  goalkeeper has a third of it. Fresh players are hurt less often: rotation helps.
- **Straight red cards are three times rarer,** for the manager's club and for the computer
  club of his match (R14): at level 2 about one match in twelve at full aggression (one in
  four before) and one in a hundred at aggression 0. Yellow cards, yellow-red cards and
  injuries come as often as before; the aggression slider keeps its meaning.
- **Bans:** a straight red card bans for one to four games (two on average) instead of one to
  seven; yellow-red stays one game.
- The mod's matches run on other random numbers than before; the original's game is
  unchanged, including its random stream.

### R42 Injuries of today (mod data only, owner request 2026-12-12)

Owner request: "passe die verletzungen an, mach neue hinzu und mach die längen passend auf
die aktuelle zeit". The original has 18 injuries, each about equally likely, with the layoffs
of the early nineties: a hernia costs 20 weeks, a torn cruciate ligament 14. An injury heals
by one a week.

- **List:** 38 injuries. The original's 18 keep their place and name, so an injured player of
  an older save keeps his injury; 20 are new: Muskelverhärtung, Adduktorenzerrung,
  Wadenzerrung, Gehirnerschütterung, Muskelbündelriß, Syndesmoseriß, Schambeinentzündung,
  Achillessehnenriß, Mittelfußbruch, Knorpelschaden im Knie, Ausgekugelte Schulter,
  Bandscheibenvorfall, Patellasehnenreizung, Jochbeinbruch, Rippenprellung,
  Achillessehnenreizung, Knöchelbruch, Hüftbeugerzerrung, Zehenbruch, Rückenprobleme. The
  spelling follows the original's names.
- **Layoffs** in weeks, as today's medicine sends a professional back (the original's value
  in brackets where it changed): Oberschenkelzerrung 2 (1), Prellung d. Knöchels 1 (2),
  Platzwunde 1, Stauchung d. Fußgelenkes 1 (2), Sprunggelenkprellung 1 (2), Bänderdehnung 2
  (4), Bauchmuskelzerrung 2, Bluterguss am Knie 1, Nasenbeinbruch 1, Außenbandanriß 4 (6),
  Schienbeinbruch 20 (12), Muskelfaserriß 3 (5), Meniskusverletzung 6 (7), Innenbandabriß 8
  (10), Wadenbeinbruch 10 (11), Kapselriß 4 (9), Leistenbruch 4 (20), Kreuzbandriß 28 (14);
  the new ones between 1 (Muskelverhärtung) and 26 (Achillessehnenriß). As in the original a
  layoff grows by up to a quarter of its weeks and one more: a cruciate ligament costs 28 to
  36 weeks.
- **How often:** each injury has a weight. Four of five injuries are muscle injuries, bruises
  and strains of up to three weeks; one in five costs a month or more; one in fifty costs
  sixteen weeks or more (a cruciate ligament one in 135). The mean layoff is 3.6 weeks, the
  original's is 6.
- How often a player is injured at all is unchanged (R41 decides who).
- The mod's matches run on other random numbers than before; the original's game is
  unchanged.

### R43 A modern stadium picture (mod data only, owner request 2026-12-15)

Owner requests: "ich fände es super wenn du generell mal die vorschau modernisieren könntest,
zeige mir am ende alle ausbaustufen"; then club colours, calm ones; one score board in the
corner, below the roof where there is one; a fine video wall as the dearest board; floodlights
on the roof of the largest stadium; a view by day and one by night with floodlights; stalls;
the ratio of standing places to seats; poor comfort and poor condition, the latter as dirt and
not as decay. The original shows twelve drawn pictures with two light masts and one board. The
owner approved the stages before they went into the game.

- **Own pictures:** rendered by `tools/stadium-render.py` with Blender from a scene the script
  builds alone (no outside models or photos), packed by `tools/stadium-convert.py` into
  `docs/mod2026/stadium/`, for the 320x240 frame and the 2x display.
- **Size and roof:** four sizes by the places (up to 14 000, 34 000, 54 000, more: the
  original's limits); no roof, the main stand covered (in the two large stadiums the far
  side with its two corners), or all stands from three covered places of four on.
- **Standing places:** grey terraces. They cover about the share of the standing places in the
  visible stands, block by block: first behind the goals, then the corners, the near side and
  the far side.
- **Condition** (the original's pairs): run-down stands are dirty and the pitch is worn out, a
  used stadium has pale, thin and bare patches in its pitch, ragged and at other places in
  every size, a new one is clean.
- **Comfort** (in the same pairs): wooden benches, a beer wagon and portable toilets; seats in
  pale colours and some stalls; seats in the club's colours and all stalls. The largest
  stadiums have eight and ten of them, the smallest ground one and the wagon.
- **Floodlights:** three stages of four masts in the four corners of the stadium, their heads
  turned by 45 degrees to the pitch; the largest stadium has them along the edge of its roof
  once all its stands are covered.
- **Score board:** one: an old board, one with LED digits, a video wall with the score and the
  picture of a shot at goal. It stands on a stand without a roof as long as there is one: the
  right one, in the middle behind the goal, straight to the pitch and larger than below a roof,
  for the camera sees it from the side. It hangs below the roof only when all stands are covered.
- **Club colours:** the seats have the colours of the club's home kit (R36), the shirt and the
  shirt's second colour or the shorts, less saturated and darker. A club without a kit has
  blue seats.
- **Day and night:** a stadium without floodlights is shown by day, one with them by night
  (owner decision 2026-12-16; before, a click on the picture changed between the two).
- **Owner corrections 2026-12-16:** the masts stood beside the halves of the pitch, not in the
  corners, and the board hung below the main stand's roof while other stands had none; then
  the board behind the goal was turned towards the camera, and the dearest one showed the score
  alone.
- **Palette:** the pictures use the entries 188 to 251, which no picture of the game uses.
- The original's screen, the building rules, the prices and the saves are unchanged. The 2x
  versions of the original's stadium pictures (R30) are no longer shown in a mod game.

### R44 The newspaper grades everybody who played (mod data only, tester request 2026-12-16)

A tester's request: "suspended and injured players are removed from the player rating list".
The original grades and lists only the players who are on the pitch at the final whistle: a red
card, an injury and a substitution take the lineup position away, and the newspaper reads that.

- **Who is listed:** everybody who was on the pitch, with a grade by the original's formula:
  also who was sent off, injured or substituted, and who came on. Not the unused bench.
- **Room:** the list has three lines above the goals; with a fourth one it begins a line higher.
- The random numbers, the headline and the body text's choice are unchanged; the original's
  newspaper too.

### R45 Mails about news, switched in the settings (mod data only, owner request 2026-12-16)

Owner request: switches in the settings for news about new sponsors, new players on the
transfer list and "so Rekorde, Spieler xy macht 100 Spiele für den Verein, 100 Tore, Vorlagen,
und auch negative Rekorde 100 gelbe Karten, 100 rote, und das alle 100".

- **The settings screen** has a second panel "NACHRICHTEN BEI" below the original's, with
  a switch each for "Sponsoren", "Transfers" (the transfer list) and "Rekorde". All are on until switched off.
  Like the other settings they belong to the game and are saved with it; a save from before
  has them all on.
- **Sponsoren:** the mail of R39.
- **Transferliste:** the game changes the clubs' part of the transfer list at random, with one
  human manager at every fifth office turn on average. When players come onto it who were not
  there before, every human manager gets a mail: "Neu auf der Transferliste: / 3 ABW, 2 ANG /
  Bester: MASCA (61)", the best by the mean of the three strengths the list shows. A player
  another human manager puts on the list is not reported, nor is a change before the first
  match day of a new game.
- **Rekorde:** a player's 100th, 200th, 300th ... game, goal, assist, yellow card and red card
  for the club: "KOVACEVIC / schießt sein 100. Tor / für den Verein." The numbers are those of
  the all-time lists (R37): games and goals in league and cups, cards in the league, over all
  seasons at a manager's club. A yellow-red card is neither a yellow nor a red one there. In a
  game with several human managers a player who moved from one to the other takes his numbers
  along, as in the lists. The mail goes to the manager whose player he is, on the day of the
  match.
- **No message twice (owner report 2026-12-16):** a message stays in the inbox for three
  half-weeks, and the original opens the whole inbox with every new one, so the manager saw
  the older ones again. In a mod game the inbox opens by itself with the new messages only;
  a click on the desk still shows all. The arrows turn whole pages instead of moving by one
  message.
- **Nothing else changes:** the mails only inform; the game's random numbers and every result
  are the same with and without them. When all of the game's thirty message slots are taken,
  a mail is left out.
- **The save:** the switches are a block of nine bytes before that of the archive. A program
  from before this change still reads the save with its archive; it ignores the switches.
- The original's settings screen, game and save are unchanged.

### R46 Match reports that tell the match (mod data only, owner request 2026-12-16)

Owner request: "kannst du noch die Zeitungsartikel erneuern, also mindestens verdreifachen, so in
kicker manier, gehe auf den spielverlauf ein".

- **The report** replaces the original's headline and body text. It opens with the result and
  what it was like (clear, hard-won, a comeback, a lead given away, a debacle), then tells the
  match in its order: each goal with minute, scorer, assistant and score, missed chances, the
  half-time score, sendings-off and injuries. After that come a verdict from the chances of both
  sides, the best or weakest player, the cards, a comment of the manager, the crowd and the
  place in the table.
- **What a goal was** decides its sentence: an early one, the opening, an equaliser, a lead, a
  late winner, a quick second one, an answer at once, a scorer's second or third, a
  substitute's. In a match of many goals a side's successive ones are told in one sentence.
- **The headline** takes one of the stories of the match, the special ones more often than the
  bare result.
- **Texts:** 545 sentences and 214 headlines instead of the original's 110
  and 69. A text only comes back when the others for the same situation have been used (until
  the program is closed).
- **Capitals** like the original's newspaper (owner 2026-12-16: normal spelling "sieht
  schrecklich aus" in the small font), with "SS" for "ß".
- **Scores:** running scores are the stadium board's (home side first); the result and "mit 1:0
  in Führung" name the manager's club or the leader first.
- **The opponent's scorers** are the players to whom the goal statistics credit the goals. The
  computer clubs have few players there, so many of their goals stay without a name.
- **Room:** the report takes the page down to the players' list (up to 17 lines); what matters
  least is left out when it does not fit.
- **Unchanged:** the page, the grades and the list below, the game's random numbers,
  and the original's newspaper. There is still no newspaper after a cup match.

### R47 More newspaper photos (mod data only, owner request 2026-12-16)

Owner request: "kannst du die schwarz weiss zeitungsbilder noch vervielfältigen und von original
kicker bildern ableiten, ich weiss nicht wie viele es aktuell sind". The original has 30 photos
and draws one at random.

- **No kicker photos:** they belong to the photographers and agencies, and the mod is public.
  The mod's 190 photos (90 first, 100 more on 2026-12-17: "wenn du schon so viele hast mach doch
  noch mehr bilder ins game") are made from freely licensed photos of Wikimedia Commons:
  73 press photos of the Dutch agency Anefo, 49 of the German Federal Archives and 68 of
  photographers of Wikimedia Commons at professional matches of 2012 to 2026.
  `docs/mod2026/photos/SOURCES.md` names each photo, its licence and its author; the newspaper
  names nobody.
- **Many clubs** (owner 2026-12-17: "etwas viel dynamo bilder, bedenke das spiel spielen auch
  ander spieler mit oft anderen vereinen"; the first choice had Dynamo Dresden on 28 of 90
  photos): more than 30 German clubs, Bayern on 23 photos, Dynamo Dresden on 4.
- **Look:** like the original's, at most 104x105 pixels in 16 greys, also in the 2x display.
  The tool `tools/newsphoto-make.py` cuts, scales and sharpens them and changes nothing else.
- **Choice:** with the original's 30 there are 220. 178 show a scene of a match and may follow
  every result. The 33 of cheering players only follow a win (40 of 100 newspapers), the 9 of
  dejected players only a defeat (25 of 100). A photo only comes back when the others of its
  kind have been shown (until the program is closed).
- The pictures are in the program; the mod data, the saves, the game's random numbers and the
  original's newspaper are unchanged.

### R48 Finals on neutral ground with prize money (mod data only, owner request 2026-12-17)

Owner request: "bau die Endspiele auf neutralem Platz mit den Prämien ein", and "die teams
bekommen keine Zuschauereinnahmen, sondern nur die Prämien im Finale".

- **Neutral ground:** the finals of the DFB-Pokal and of the three European cups give neither
  club a home advantage. Until now the club drawn first had the home side's odds: of two
  equally strong clubs it won about 80 of 100 finals, now 50. The order of the names stays.
- **No draw for two clubs:** the question whether to watch the draw no longer comes before the
  European finals; their pairing is shown, as before the DFB-Pokal's final.
- **Prize money instead of a gate** in the European finals, paid with the result:

  | Cup | Winner | Loser |
  |---|---|---|
  | Champions League | 900,000 € | 600,000 € |
  | Europa League | 700,000 € | 500,000 € |
  | Conference League | 500,000 € | 300,000 € |

  A final at home brought a Bundesliga club about 685,000 €, the Champions League's average is
  750,000 €. (The losers' prizes of the Champions and the Europa League were 500,000 € and
  400,000 € at first; raised by owner request the same day.) The DFB-Pokal's final keeps the original's fixed 532,000 € for both clubs.
- **Crowd:** 76,000 at every final, like the original's DFB-Pokal final.
- **Hooligans** of a finalist no longer damage its own stadium after a final.
- **Unchanged:** the rounds before, the relegation play-offs, the save format, and the
  original edition. A save that waits for a final plays it by these rules.

### R49 HD view (mod data only, owner request 2026-12-17)

The HD view is the work of Weyoune (public branch `HD`). Owner request: integrate it, "Ich will
den Original look als default haben, nur der ladescreen soll immer hd sein, umgeschalten wird ja
dann per tab", and "im switcher soll man Original oder HD auswählen können und dort muss auch
der hinweis rein, das man mit tab umschalten kann".

- **Two views of one game:** the original look and HD show the same state. Tab switches at any
  moment and changes neither the rules, the random numbers nor the save format.
- **Default:** the original look. The last choice is remembered beside the mod's data
  (`Ansicht.ini`).
- **Title picture:** always in HD, also in the original look.
- **Choice screen (R25):** a strip below the two tiles chooses the look of Mod 2026, "ORIGINAL"
  or "HD", and says that Tab switches at any time. It shows the remembered choice. The screen
  itself is shown in the chosen look, and Tab works on it too (owner requests 2026-12-17: "wenn
  man im switcher auf hd schaltet, so sollte der switcher auch HD sein", "dort soll tab auch
  funktionieren").
- **Inbox in HD:** the messages stand in light text with a golden date on the dark blue of the
  other panels (owner request 2026-12-17: "kannst du im hd mode die news noch besser leserlich
  machen vom kontrast aus"). The original look keeps its colours.
- **Quieter colours in HD:** the strong yellow, red and green of the original palette are muted
  (owner request 2026-12-17: "die so bunten leuchtenden farben im HD Modus ein wenig gediegener
  und dezenter grell"): the bar of a selected line is gold with dark text, the marks of the
  tables, the finance bar and red text are softer. Crests, kits, photos and the original look
  keep their colours.
- **Typeface in HD:** Tektur (OFL), angular like the original's letters, in place of Inconsolata
  (owner request 2026-12-17: closer to the original, then "dann setze B um"). A text keeps the
  width it has in the original, so columns stay; inside it every letter takes the room it needs
  and all digits take the same.
- **Turf in HD goal scenes** (owner request 2026-12-17: "der rasen wirkt wie aus dem labor"):
  natural greens with lush and dry patches, blades, mown bands with soft edges, worn places in
  the goal mouths and at the spots, chalk lines the grass shows through.
- **Goal scenes in HD:** N shows the pitch in the original look, M turns the frames in between
  off and on. Both last until the program ends.
- **Files:** the pictures lie in the folder `HD` beside the program (or of the source tree it was
  built in) and are checked when the game starts. Without them, or with one damaged, the game runs
  in the original look and the strip says that HD cannot be used.
- **Not in HD:** the original edition, `--lowres`, the team editor, and the logo intro in the
  original look.

### R50 The charge on a high balance can be switched off (mod data only, owner request 2026-12-17)

Owner request: "mache den negativzins ab 2mille in den Settings abschaltbar, default ist an".

- **The charge** is the original's: a manager in the 1. or 2. Liga whose balance is above
  2 million at the end of a month pays 20,000 € and 30,000 € more for every full 500,000 € above
  it, from 4 million on one and a half times that. It is part of the monthly expenses.
- **The switch** "NEGATIVZINS / ab 2 Mio." stands beside the mails' switches on the settings
  screen. It is on until switched off, belongs to the game like the other settings, holds for all
  its human managers and is saved with it; a save from before has it on.
- **Switched off,** the charge is neither booked nor part of the monthly expenses. Interest
  on debts and credits is unchanged. (The needed attendance on the statistics screen leaves
  the charge out in either case since R53.)
- The original edition has no switch and always the charge.

### R51 The newspaper at the end of the season (mod data only, owner request 2026-12-17)

Owner request: "wenn man am 34. spieltag meister wird, oder in den Europacup einzieht oder
absteigt, kann nicht die standard Zeitung kommen, sonder da muss richtig eine Schlagzeile her,
auch mit verschiedenen versionen".

- **When:** the newspaper of the league's last match day (the 34th, in the 3. Liga the 38th),
  whatever the match's result, if the final table has brought the club one of these:
  Deutscher Meister; first of a lower league; promotion; Champions, Europa or Conference League
  (also as the DFB-Pokal's winner); a relegation play-off, upwards or downwards; relegation;
  the escape from a relegation place on this very day. The most important one counts.
  Otherwise the newspaper is the usual one (R46).
- **What:** a headline of its own, an opening sentence with what was reached or lost, the
  manager's comment and the fans. The course of the match follows as usual. The photo shows
  cheering players, or dejected ones after a relegation.
- **Versions:** 5 to 14 headlines and 3 to 6 sentences for each of these; a text only comes back
  when the others have been used.
- **The places** are those the season's end gives (R19, R21): Germany's places follow the
  five-year ranking with the season just played.
- The licence is taken only after the last match day, so the newspaper does not know of it.
- Nothing is saved, and the game's random numbers stay the same.

### R52 The account book: finances by month and kind (mod data only, owner request 2026-12-18)

Owner request: "überlege dir mal wie man eine Bilanz (Einnahmen/Ausgaben) monatsweise über die
saison einbauen könnte, auch klassifiziert", then, on a mock-up of the three screens: "ich will
auch kontoauszug haben wo man jede einzelne Position sehen, nur im mod, mach einen neuen
button", "ja vergleich zur Vorsaison ist gut", "gehälter kannst du zusammenfassen, es passt
super baue das so".

- **The book:** every manager has an account book. Each change of his balance is a booking with
  its day, what it was for and its amount. The game's amounts do not change: the book only
  writes down what the game does. A change the game did not name is booked as "Sonstige
  Buchung", so the book always ends at the balance.
- **Kinds:** income is Zuschauer, Sponsoren und Fernsehen, Spenden, Transfererlöse, Prämien and
  Zinsen. Expenses are Gehälter (one line a month for the whole squad), Reisekosten und
  Verwaltung, Stadionbetrieb, Stadionausbau, Training und Trainingslager, Werbung,
  Transferausgaben, Zinsen und Abgaben and Sonstiges. Loans taken, given and paid back are
  Kredite and count as neither income nor expense.
- **Months:** twelve from July to June. The season's first three days (29 to 31 July) are its
  July, the days of the season's end in the next July belong to June.
- **Button:** "FINANZEN", the ninth entry of the Info submenu (the last free place there), with
  a picture of its own in both views. It opens three screens with tabs:
  - **Saisonbilanz:** per month income, expenses and what is left, beside what was left in the
    same month a year before; the sum; a chart of the months and the course of the account. A
    click on a month opens it.
  - **Monat:** the month's income and expenses by kind, beside the same month a year before,
    the season so far and the season before up to that month; the balance at the month's
    beginning and end. A click on a kind opens its bookings.
  - **Kontoauszug:** every booking of a month or of the whole season with day, text (opponent
    and crowd of a home match, the player of a transfer, the lender of a loan, the part of the
    stadium, the training camp), kind, amount and the balance after it; a button shows one kind
    alone with its sum.
- **The season before:** its sums per month and kind stay for the comparison; its single
  bookings go when the new season starts. A game's first season shows "-" there.
- **Saves:** the book is a block of its own in a mod save. A save from before has none: its
  book starts on the day it is loaded, and the statement says so. An older program reads the
  new saves and drops the book when it saves.
- The game's random numbers stay the same; the original edition has neither book nor button.

### R53 The needed attendance: European home games in, the charge out (mod data only, owner request 2026-12-18)

The statistics screen's "BENÖTIGTER SCHNITT" spreads the year's loss (twelve times the monthly
expenses less the monthly income) over the league's home games. Since R22 a club in a European
cup has three or four more home games that are known from the season's start and bring a full
gate, so the figure was too high for it: 39,533 instead of 32,003 in the owner's save.

- **A club in a European league phase** has that phase's home games added to the league's:
  four with eight match days, three with six.
- **The charge on a high balance** (R50) is no part of the figure any more. It ends by
  itself once the balance is below 2 million, but twelve months of it counted as a loss: with
  5 million on the account the figure asked for about 8,500 spectators more, with 30 million
  for more than any ground holds. The monthly expenses on the same screen still show it.
- **Not counted,** as before: home games of the knock-out rounds and of the DFB-Pokal (nobody
  knows them in advance), prize money and bonuses, transfers.
- The original edition keeps the original's figure; a mod club in no European cup has the
  league's home games alone.

### R54 The transfer market shows a player's overall strength (mod data only, a player's wish 2026-12-19)

The market list shows the three skills of a player, and the line below the own squad his club,
age and foot. With the pointer on a market player the box below the list now says
"Gesamtstärke: 61": the third of the three skills' sum, the figure the squad screen calls his
strength. The box is empty again when the pointer leaves the list, and before anything else is
written into it (an offer, a bid).

### R55 A player with an offer stands out (mod data only, a player's wish 2026-12-19)

An offer for one of the manager's players coloured his name in the own squad and in the market
list. In the HD view that colour was hard to tell from the others. The name now stands dark on
a light bar, in both looks. The condition is the original's: one of the two transfer flags of
a player the manager owns. The original edition keeps the coloured name.

### R7 Verification

- **Playthrough:** a scripted headless run of the mod covers new game 2026/27 → office →
  first match day → table, in all three leagues, and a whole season to season end with promotion
  and relegation. It produces screenshots in `progress/` and port-vs-port golden frames, which
  replace the DOSBox references for mod screens.
- **Original data:** all existing visual scenarios against the original data stay unchanged.

## Out of scope for now

- Modern rule changes other than R1, R1b, R1c, R8, R9, R10, R11, R12, R13, R14, R15, R16, R17,
  R18, R19, R20, R21 and R48, unless the owner asks for them.
- The English edition (#118).
