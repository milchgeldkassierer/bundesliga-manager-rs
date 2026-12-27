# Mod 2026 data

## competitions.json

[Bundesliga 26-27](competitions.json) uses three playable leagues. The package ID remains `mod2026`. The loader accepts the original expanded format 1 and the compact format 2.

- Each `teamCount` is 18 or 20. This selects 34 or 38 rounds and the matching fixture calendar. Consecutive slots belong to each tier in order. The remaining clubs form the pool. All 64 national clubs play the cup.
- Each `directRelegation` is 0–4. The same number rise from the next tier. Pool promotion follows reputation.
- With `relegationPlayoff` enabled, the next club on each side of the cut plays a two-legged tie. The third tier has no play-off against the unranked pool.
- The package builder omits redundant league labels from the packed club records. Keep slots aligned across all files and use a separate package ID for changes to existing career rules. See [DATAFORMAT.md](../../../DATAFORMAT.md).

## clubs.json

The 64 German club slots for the 2026/27 season (PRD R1, R3), checked by
`crates/bmp-game/tests/mod2026_clubs.rs`.

- **Fields:** `slot`, `name`, `league` (2026/27), `table_league` (the league the 2025/26 table
  comes from), `table_2025_26` (`wins`, `draws`, `losses`, `goals_for`, `goals_against`, `rank`),
  `crest`, `stadium`, `sources`.
- **Stadium** (PRD R13): `name`, `capacity` (seats and standing places), `source` (the club's
  Transfermarkt stadium page) and `fetched`. The values are those the club's Transfermarkt
  squad page showed on 2026-12-09.
- **Slot order:** inside each 2026/27 league, the clubs are ordered by the tier of their 2025/26
  league, then by their 2025/26 rank, as the original orders its slots by the previous season.
  Regionalliga clubs with the same rank follow the alphabetical order of their league.
- **No reserve teams** (PRD R3): VfB Stuttgart II and TSG Hoffenheim II of the real 3. Liga
  2026/27 are replaced by FC Erzgebirge Aue and SSV Ulm 1846, the clubs relegated from the
  3. Liga 2025/26 with the most points. They keep their 3. Liga rows (ranks 17 and 18), so the
  slot order puts them after TSV Havelse (16th): 1. FC Saarbrücken, Havelse, Aue and Ulm hold
  slots 48..51, and their crests and squads moved with them.
- **Crests:** `crest` = 80 + `slot`. The converted crest pictures are `docs/mod2026/crests/<crest>.png`.
  The foreign clubs' crests are `docs/mod2026/crests/foreign/<slot>.png` (PRD R23).
- **Regionalliga pool (56..63):** the 8 first teams of the Regionalligen 2026/27 with the best
  average rank in fans, followers and relevance (PRD R1), from the ranked candidate list
  `docs/mod2026/research/pool-candidates.json`; BFC Dynamo is ranked there but excluded from the
  pool. Pool clubs keep their real 2025/26 rows (1860 München its 3. Liga row).
- **Ranks:** the official final tables. TSV 1860 München finished 8th on points but was placed
  20th after it was refused a 3. Liga licence for 2026/27; TSV Havelse therefore stayed up as
  16th. Würzburger Kickers were promoted as Regionalliga Bayern runners-up, because the champion
  1. FC Nürnberg II did not apply for a licence.
- **Names:** upper case in the style of `MANA.DAT` (for example `1.FC KÖLN`,
  `B. MÖNCHENGLADBACH`, `EINTR. BRAUNSCHWEIG`), at most 19 characters and in every game font no
  wider than the widest original name (`EINTR. BRAUNSCHWEIG` 79 px in micro4, `EINTRACHT
  FRANKFURT` 130 px in flow and 247 px in newbold). Clubs that the original already has keep the
  original's name (`CARL ZEISS JENA`, `FC RW ERFURT`, `HALLESCHER FC`, `CHEMNITZER FC`), except
  where the owner chose the fuller name (owner decision 2026-10-25: `SG DYNAMO DRESDEN`,
  `FC HANSA ROSTOCK`, `FC ENERGIE COTTBUS`, `B. MÖNCHENGLADBACH`).
- **Sources:** the German Wikipedia pages of the 2025/26 league (table) and of the club's 2026/27
  league (membership), fetched 2026-10-24 (2026-10-25 for the pool clubs added then). Aue and Ulm
  name their real 2026/27 Regionalliga as membership source.

## coefficients.json

The 40 countries of the five-year ranking (PRD R21): Germany first, then the 39 countries
of the clubs in `foreign.json`. Checked by `crates/bmp-game/tests/mod2026_foreign.rs`.

- **Fields:** `code` (three letters), `name` (the German name the game shows, upper case,
  at most 15 characters), `uefa_rank` (the rank among all 55 associations), `seasons` (the
  association coefficients of 2021/22 to 2025/26, oldest first), `total`, `source` and
  `fetched`.
- **Source:** Bert Kassies' UEFA coefficient tables, fetched 2026-12-10.
- **Order:** the order of the rows is the country index in the save (`euro_coeff`); do not
  reorder them.

## foreign.json

The 136 foreign club slots 64..199 for the 2026/27 season (PRD R16), checked by
`crates/bmp-game/tests/mod2026_foreign.rs`.

- **Fields:** `slot`, `name` (the name in `MANA.DAT`), `club` (the name on Transfermarkt),
  `country` (the code of the club's association in `coefficients.json`, PRD R21),
  `competition` (`CL`, `EL` or `UCOL`: the cup whose field the club is in), `entry` (`league
  phase` or `qualifying`), `transfermarkt_id`, `squad_value_eur`, `strength`, `source` (the
  Transfermarkt list of the competition's clubs the row comes from) and `fetched`.
- **Clubs:** all foreign clubs of the three league phases 2026/27 (32 of the Champions
  League, 34 of the Europa League, 35 of the Conference League; the German clubs are
  slots of `clubs.json`), and the 35 foreign clubs of the three qualifying lists with the
  highest squad value that reached no league phase.
- **Fields of the cups:** the Champions League holds slots 64..108, the Europa League
  109..153 and the Conference League 154..199 (`cups::MOD_EURO_FIELDS`). The qualifying clubs
  fill them in the order of their squad value: the 13 most valuable join the Champions
  League, the next 11 the Europa League, the last 11 the Conference League. Inside a field
  the clubs are ordered by squad value, then by Transfermarkt id.
- **Strength:** `round(76 + 12 * ln(squad value / 150 million euros))`, at least 30 and at
  most 99. The three strength bytes of a club are alike.
- **Names:** upper case, at most 19 characters (the longest foreign name of the original) and
  at most 79 pixels wide in micro4, like the German clubs. A club the original already has
  keeps the original's name (`PARIS ST.GERMAIN`, `GALA. ISTANBUL`, `OSC LILLE`, `PANAT.
  ATHEN`, `FERENCV. BUDAPEST`, `UNI CRAIOVA`), except misspellings (`BESIKTAS INSANBUL`,
  `SLOVAN BRATISLAWA`) and names that are out of date or only a town (`AZ 67 ALKMAAR` → `AZ
  ALKMAAR`, `SAN SEBASTIAN` → `REAL SOCIEDAD`, `MONACO` → `AS MONACO`, `NIMWEGEN` → `NEC
  NIMWEGEN`, `ST.GALLEN` → `FC ST.GALLEN`, `ARMEEKLUB SOFIA` → `ZSKA SOFIA`, `STEAUA
  BUKARESTT` → `FCSB BUKAREST`). New clubs get the German name in use (`SCHACHTAR DONEZK`,
  `DYNAMO KIEW`, `LUDOGOREZ RASGRAD`); characters the fonts lack are left out (`BODÖ GLIMT`,
  `ARARAT ARMENIA`).

## kits.json

The kit colours of all 200 clubs for the goal scenes (PRD R36), checked by
`crates/bmp-game/tests/mod2026_kits.rs`.

- **Rows:** one per club, the 64 rows of `clubs.json` followed by the 136 of `foreign.json`,
  with `slot` (the row number) and `name` as there.
- **Fields:** `home` and `away`, each with `shirt`, an optional `second` shirt colour and
  `shorts` as six hex digits; `source` (the club's article in the English Wikipedia) and
  `fetched`.
- **Source:** the kit drawing of the article's infobox: the fields `body1`, `shorts1` and the
  pattern pictures `pattern_b1`, `pattern_sh1` for the home kit, the same with `2` for the
  alternative kit. The pattern pictures (`File:Kit body….png`, `File:Kit shorts….png` of
  Wikimedia Commons) are laid over the field's colour; the most frequent colour of the
  shirt's area is `shirt`, another colour that fills at least a quarter of it and is clearly
  different is `second`. Only the colours are kept, no picture.
- **Gaps:** where an article gives neither a colour nor a picture for the shorts, they are
  white, as the infobox draws them.

## research/pool-candidates.json

The ranked candidates for the Regionalliga pool, checked by
`crates/bmp-game/tests/mod2026_clubs.rs`.

- **Candidates:** all first teams of the five Regionalligen 2026/27 except Aue and Ulm (they
  play the 3. Liga in the mod), so it holds the required top 50 and every rank can be
  recomputed. `club` names the slot of the 8 pool clubs; BFC Dynamo has
  `excluded_from_pool: true`.
- **Measures and ranking:** the `measures` and `ranking` fields of the file state the three
  measures (fans, followers, relevance; fetched 2026-10-25), the relevance formula and the
  tie-break; the test recomputes every total, score, rank and the order from the values and
  checks that every candidate is a first team with dated https sources. The pool is the first 8
  candidates that are not excluded.

## squads.json

The first-team squads of the 64 club slots as of December 2026 (PRD R4), checked by
`crates/bmp-game/tests/mod2026_squads.rs`.

- **Fields:** `slot`, `club` (the `name` of the slot in `clubs.json`), `source` (the club's
  Transfermarkt squad page of 2026/27), `fetched`, and `players`: `name`, `position`
  (`TW` goalkeeper, `AB` defender, `MF` midfielder, `ST` forward, as Transfermarkt groups them),
  `market_value_eur` (`null` where Transfermarkt shows no value) and `birth_date`, in
  Transfermarkt's squad order. The squads were first fetched 2026-10-24 (those of the pool
  clubs added then on 2026-10-25) and fetched again on 2026-12-09 (owner request: the market
  values had changed). A player who was already in the first dataset keeps the spelling of his
  name from it; the market values, the squad lists and the cut are those of the second fetch.
- **Research data:** `docs/mod2026/research/squads-uncut.json` holds the full squads with
  full name, Transfermarkt id, position, market value, birth date and a `kept` flag. The test
  checks that the cut of these squads gives exactly `squads.json`. The public copy leaves the
  research directory out (MISSION.md, Publication).
- **Squad cut:** every squad was larger than 20, so each club keeps the 20 players with the highest
  market value; a player without a value counts as 0, and on a tie the younger player is kept.
  If that leaves no goalkeeper, the best-ranked goalkeeper takes the place of the 20th player
  (TSG Hoffenheim, TSV Havelse).
- **Names:** upper case surname in the style of `MANA.DAT`, at most 25 CP437 bytes. Accents are
  dropped except Ä, Ö, Ü and ß (for example `DIAZ`, `MITTELSTÄDT`, `KRAUß`). The surname is
  the last word of the Transfermarkt name, or everything from a particle such as `von`, `van`
  or `de` on (`VAN DEN BOSCH`). When two kept players of a club share a surname, both get their
  first initial (`C.CONTEH`, `S.CONTEH`), or more letters of the first name if the initials are
  the same too (`LE.MAIER`, `LO.MAIER`); of two players with the same full name, the younger
  one gets `JUN.` (`M.SCHULZ`, `M.SCHULZ JUN.`).
- **Width** (owner report 2026-10-25): a name is at most 52 pixels wide in micro4, the limit of
  TEAMED's name input, for which every screen of the game is laid out (the original stores
  `SCHLOTTERBEC`). A wider name keeps the first part of a double name (`AMAIMOUNI`, `ROSSING`),
  else the last word (`BOSCH`, `KIALA`), else it is cut at the end like the original's
  (`SCHLOTTERBEC`, `KÖNIGSDÖRFF`).


## Portables Paketformat

Der POC verwendet zusätzlich die Felder `association`, `startYear`, `shortName`, `icon` und optional `victory` aus competitions.json. Das Werkzeug [build_dataset.py](../../../tools/build_dataset.py) verpackt die sechs JSON-Datentabellen mit der Präsentation und Vereinsgrafik und normalisiert die Vorjahrestabelle zu `previousTable`. Das bisherige Rohdatenformat bleibt für den alten Generator erhalten. Siehe [Datenvertrag und Prüfkommandos](../../../DATAFORMAT.md).
