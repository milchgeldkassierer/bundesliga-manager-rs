# Other languages: inventory, design and plan

Status 2026-12-19: **the game's screens ask the language layer; Italian and English are
unreviewed drafts.** The game is German and stays German by default: `text!` hands back the
German text itself while no language is selected, the checks of `tools/check.sh` and all golden
pictures are unchanged, and a test plays a season in Italian and in English and compares the
saved game with the German one, number for number
(`a_language_changes_no_number_of_the_game`).

What exists on this branch:

| Part | Where | State |
|---|---|---|
| Inventory and extraction tool | `tools/i18n.py`, `tools/i18n/` | works on the whole code; `coverage`, `pseudo` and `drawn` check the conversion |
| German source texts with the room of each | `translations/de.pot`, `translations/de.newspaper.pot` | generated, complete |
| Italian and English | `translations/it.po`, `translations/en.po` | **unreviewed drafts** of the interface; Italian with the wording of TM2027 in 375 entries, both with the wording of the 1992 editions where it is known (8) |
| Language layer | `crates/bmp-i18n` | core, loader, plural forms, ordinal marks, separator, checks, tests |
| Language switch | `bmp --lang <code>`, `BMP_LANG` | works |
| Language choice on the first screen | `crates/bmp/src/lang.rs`, `game/edition.rs` | built, **on** since 2026-12-19 (3.3, decision D9) |
| Conversion | every screen of the game, of Mod 2026, the team editor and the HD labels | 1339 of 1351 texts asked (4) |
| Letters for Italian | `crates/bmp-formats/data/accent_glyphs.txt`, HD typeface slots | drawn for the three fonts and the HD view (3.4) |
| Width check | `crates/bmp-i18n/tests/translations.rs`, `tools/i18n.py check` | every file in `translations/` |
| Guide for translators | [`TRANSLATING.md`](TRANSLATING.md) | |

With `--lang it` or `--lang en` every screen a player normally reaches shows the language's
texts. German remain: the newspaper's reports (3.7), captions that are part of pictures (3.6),
and names. The figures of section 1 were measured before the finance screens were merged and
the conversion began; `tools/i18n.py inventory` prints today's (2319 texts, 1350 without the
newspaper and the tools).

## 1. Inventory

All figures are measured by `tools/i18n.py inventory` (texts) and `tools/i18n.py glyphs`
(fonts) on this branch; run them again after the code has changed. The tool reads every `.rs`
file below `crates/*/src`, leaves out comments and test code, and decides by rules which string
literals are texts the player sees (`tools/i18n.py inventory --rejects` lists the rest with the
reason, `--list` the texts). The rules are heuristics; the lists were read once by hand.

### 1.1 How many texts

**2147 texts** (59 703 characters, about 9 800 words) in **2073 entries**; a text that occurs
several times in one module is one entry.

| crate | original game | Mod 2026 | total | characters |
|---|---:|---:|---:|---:|
| `bmp` (screens, HD view, team editor) | 698 | 331 | 1029 | 13 442 |
| `bmp-game` (logic, newspaper, mails) | 69 | 1049 | 1118 | 46 261 |
| `bmp-formats`, `bmp-sound` | 0 | 0 | 0 | 0 |
| **all** | **767** | **1380** | **2147** | **59 703** |

"Original" and "Mod 2026" follow the `MOD2026` markers of the code (a mod file, or a marker
before the text in its block), so the split is as good as the markers.

The newspaper of Mod 2026 is three quarters of the volume: 934 sentences and headlines in
`bmp-game::match_report::texts` with 43 338 characters. The interface without it is 1213 texts
with 16 400 characters. The largest modules after the newspaper: `archive_screens` 97,
`tables` 81, `squad_screen` 78, `stats_screens` 76, `stadium` 67, `league_stats` 63, `office`
47, `credits` 43, `scorers` 41, `transfer_screen` 41 (the full table is in the tool's output).

Not counted, because they are not part of the game's screens: the command line and its
messages (English, 118 literals in `main.rs` and the tools), diagnostics on stderr (487), and
the German messages of the Windows start-up (`run_portable` in `main.rs`, found by reading).

### 1.2 Encodings

| how a text is written | original | Mod 2026 | total |
|---|---:|---:|---:|
| byte text, ASCII only | 623 | 322 | 945 |
| byte text, German letters in the font's slots (`b"VERL{NGERN"`) | 114 | 27 | 141 |
| byte text, German letters in CP437 (`b"VERF\x9aGBAR"`) | 9 | 10 | 19 |
| byte text with the euro code `\xd5` | 3 | 1 | 4 |
| byte text stored scrambled (XOR `0xc8`, the authors' panel of the office) | 17 | 0 | 17 |
| UTF-8 text (`"Die Gäste"`) | 5 | 1020 | 1025 |

The two byte spellings draw the same glyphs (`font_map_char_to_glyph`, `docs/re/font.md`), but
code that changes or compares text knows only one of them: `text_to_upper_de` upper-cases the
CP437 umlauts only, and the keyboard filter writes the slot codes. A translation must therefore
be written in the spelling of its German text; the loader does that.

### 1.3 Texts that are built, not stored

| kind | entries | what it means for a translation |
|---|---:|---|
| fragment: starts or ends with a blank, or ends with `:` / `=` | 211 | joined with a name, a number or another fragment by `cat(&mut buf, ...)` (199 calls in `crates/bmp`); the word order is fixed by the code |
| template of the original: `$` name, `#` number, `^` line break | 4 | the news templates of `bmp-game::news::templates`; the order of the slots is fixed |
| template of the match reports: `{a}`, `{gb}`, `{wed}` ... | 882 | 41 slot names; several are German grammar (see 5) |
| table head laid out by runs of blanks | 11 | each column title must start at the pixel the column starts at |

Numbers, dates and money:

* **Ordinals.** `append_ordinal_suffix` (BMMAIN.EXE 1310:1fe7) writes `1.` in German,
  `1st/2nd/3rd/4th` or `1re/2e` in the other editions (see 2). The call sites now go through
  `game::append_ordinal` with a mark that is a text of its own (`.` in German, context
  `ordinal-day`, `ordinal-place`, `ordinal-minute`, `ordinal-date`): German runs the original
  routine, a translation writes its mark (`th` = the English rule, `e` = the French one,
  anything else literally, e.g. `ª`).
* **Thousands separator.** `format_long_thousands` writes `.` or, in the English edition, `,`
  (`NumberFormat::comma_separator`); a language file names its sign in the header line
  `X-Thousands-Separator`.
* **Units after a number.** `" JAHR"` + `"E"`: `game::counted` joins the German ending in
  German and takes `singular|plural` from a translation (`// i18n: forms` at the text).
* **Money.** Amounts are shown as `value * B / A` followed by the currency, where `A` and `B`
  are the edition's two longs (see 2); the currency is `" DM"` or, in the mod, `" €"`
  (`bmp_game::mod2026::currency`).
* **Dates.** Weekday and month names are tables (`office::WEEKDAYS`, `MONTHS`,
  `news::templates::MONTH_NAMES`); the day is written with the ordinal suffix.
* **Plural and case.** The original avoids both by its wording. Mod 2026 does not: the mails
  (`mod_mail`: "macht sein 100. Spiel") and above all the newspaper (see 5).

### 1.4 Texts that are pictures

Texts drawn into bitmaps cannot be translated by a text file.

* **Original pictures** (`PIC/*.VGA`, `*.CP`, the user's own files): of the pictures 0..99, 20
  carry German words. The important ones: `3.VGA` the icon sheet with its captions (BUNDESL.,
  2.LIGA, AM.OBERL., DFB POKAL, UEFA-CUP, LANDESMEISTER, POKALSIEGER, HIGHSCORE, HAUPTMENU,
  WEITER, NEU), `8.VGA` (Foul!, TOR!), `31.VGA` (OK, NEIN), `33.VGA` (L, S, AN, AUS), `37.VGA`
  (EINSATZ, JUGEND), `38.VGA` the match statistics board (Zuschauer, Gelbe Karten, Rote Karten,
  Verletzt, Spieler, Chancen), `44.VGA` the newspaper's masthead (Sportnachrichten), `45.CP` the
  high-score frame, `46.CP` the finance sheet (EINNAHMEN, Trikotwerbung, Bandenwerbung,
  TV-Übertragung, AUSGABEN, Werbeausgaben), `7.VGA` (BANK), `49.CP`/`51.CP` the intro (eine
  KRON Produktion, Software 2000 präsentiert), and the team editor's `60`, `61`, `63`, `64.VGA`.
  The title (`4.VGA`, `47.CP`, `48.CP`) carries the game's name. Seen on contact sheets of the
  pictures 0..99; the pictures 100..147 (crests) and 200..229 (newspaper photos) were not looked
  at one by one.
* **The mod's icon sheet.** `bmp_game::mod2026` draws the captions of the new icons itself
  (`SMALL_FONT`, `caption_line`): 11 captions (CHAMP. LEAGUE, SIEGER, ARCHIV, STATISTIK,
  5-JAHRE WERTUNG ...). They are in the template; the sheet is written once into the mod's data
  directory.
* **HD view.** The code paints 58 labels into its artwork with Tektur
  (`office_art::LABELS`, `facilities::label`, `typeface::labels`, `start_menu::MODE_ROWS`). They
  are in the template. The artwork itself (33 SVG and 35 WebP files in `HD/`) has no `<text>`
  elements: whatever words it shows are outlines or pixels and were not counted.

### 1.5 Texts that come from data

Not translated, and not in the template: club and player names (`MANA.DAT`; in the mod from
`docs/mod2026/data`: 64 German clubs with their squads, 136 foreign clubs), stadium and sponsor
names, the names managers type in, the names in save games, high scores and the mod's archive.
One exception to decide later: the countries of the five-year ranking and of the foreign clubs
come from the mod's data in German.

Messages of the inbox are **stored as finished text** (`news::PostedMessage::text`, in the
save): a message written in one language stays in that language when the language changes.

### 1.6 Glyphs

The three bitmap fonts come from the user's `BMMAIN.EXE` and have 95 slots each (codes
`0x20..0x7e`). Seven slots hold German letters in place of `[ \ ] { | } ~`, which therefore
cannot be drawn at all; the mod adds a euro glyph for the code `0xd5`.

| font | height | used for | slots that are blank |
|---|---:|---|---|
| micro4 (game font 2) | 6 | most of the interface: lists, tables, small labels | `^ _` |
| flow (game font 1) | 8 | message boxes, titles in mixed case | `# & @ ^ _` and the backquote |
| newbold (game font 3) | 16 | headlines; **capitals only** | `! " # $ % & ' ( ) * + , / ; < = > ? @ ^ _` and the backquote |

Capitals fill the whole cell in all three fonts (no free row above them); lower-case letters
leave two rows free in flow and in most of micro4.

| language | letters it needs beyond ASCII | missing in the three bitmap fonts | missing in Tektur (HD) |
|---|---|---|---|
| English | `£` (only if the currency becomes the pound) | `£` | none |
| French | `à â æ ç é è ê ë î ï ô œ ù û ü ÿ`, their capitals, `« »` | all but `ü Ü` | none |
| Italian | `à è é ì ò ù` and their capitals | all | none |
| Spanish | `á é í ó ú ü ñ`, their capitals, `¿ ¡` | all but `ü Ü` | none |

Tektur maps 962 code points: all of Latin-1, Latin Extended-A but one, Greek and Cyrillic. The
HD view draws the slots of the classic view (`typeface::character` reverses `map_char`); it
now has 112 slots per size instead of 96, the added ones being the fourteen letters drawn for
Italian (3.4). French and Spanish need more slots and more drawn letters.

## 2. What the original already has

`BMMAIN.EXE` is built for three editions. Two longs in its data segment, `DS:224e/2250` and
`DS:2252/2254`, are both 1 in the German game:

* They scale every amount of money on screen: `shown = value * B / A`, and back when a number
  is typed (`docs/re/logic/finance.md`: `cur_div`, `cur_mul`). `A = 4` divides by four (marks
  to pounds), `B = 3` multiplies by three (marks to francs).
* `A == 4` is the **English** edition: ordinals `st/nd/rd/th`, `,` as thousands separator,
  decimals in the value spinner, a bench of 13 instead of 15 (`office.rs`).
* `B == 3` is a **French** edition: ordinals `re/e`, another line split of the cup-draw
  question, shifted columns in two statistics screens.
* `A == B` switches a few things of the German game on (the live match's backdrop, the
  save-name dialog, a statistics branch).

The port has all of these branches, behind the constants `game::GAME_OPTION_A` and
`GAME_OPTION_B` (both 1), named 123 times in 17 files. The texts themselves are not switched:
the German executable holds German texts only. The English edition was sold as *The Manager*
with the English leagues (issue #118, milestone M6: "after the German port", which v1.0.0
completed). Inferred from the port's sources and `docs/re/logic/*.md`; the executable was not
opened again for this document.

What public sources say about the editions (searched on 2026-12-19; web pages, magazine scans
and screenshots only, no program was fetched):

| edition | proven by | leagues, money |
|---|---|---|
| English, *The Manager*, Amiga and DOS, spring 1992, Software 2000 / U.S. Gold | the printed manual's text, Amiga Power 14 (June 1992), database entries, screenshots | English 1st to 3rd Division, FA Cup, pounds |
| Italian, *The Manager*, Amiga (a PC version is not proven), autumn 1992, distributed by Leader | review of the finished edition with eight Italian screenshots in The Games Machine Action Amiga 11 (November 1992), p. 16-17; Commodore Gazette 1992/8 | Serie A, B, C1, Coppa Italia, lire, two points for a win |
| French | **nothing found**: no title, review, box or screenshot; an Italian review of June 1992 names England and Germany as the only releases so far | the `re/e` ordinals stay the only trace |
| Polish texts on the English edition | screenshots only; no publisher or review, probably an unofficial patch (a guess) | English leagues |

The Italian review calls its translation "not of the best, with several spelling mistakes".
The wording that could be read from these sources is in the two language files, marked with
its source (8). It covers well under a third of the texts; the English program itself is not
on this machine. One page (the German Wikipedia) calls *The Manager* freeware without naming
a source; whether the owner wants to obtain it is his decision (D3).

Consequence: a translated game should set the format switches (ordinals, separator) from the
language, and must **not** set the money scaling from it: the scaling belongs to the edition
and its balance, not to the words.

## 3. Design

### 3.1 A text is its module and its German wording

The German text stays where it is, as the constant it is. The place that draws it asks the
language layer:

```rust
use bmp_i18n::text;
const LOOK_HINT: &[u8] = b"TAB WECHSELT JEDERZEIT";
text_at(host, text!(LOOK_HINT), LOOK_HINT_X, LOOK_TEXT_Y, 0xb);
```

`text!(t)` is `bmp_i18n::tr(module_path!(), t)`. While no language is selected, which is the
state every thread starts in, it returns **the slice it was given**, not a copy of it: the
German game cannot change by going through the layer, and the tests assert pointer equality.
With a language selected it returns the translation of the entry (`bmp::game::edition`,
"TAB WECHSELT JEDERZEIT"), or the German text when the language has none.

Why the German text is the key, as in gettext, and not a number or a name:

* The code keeps reading as it reads now, and the German constants keep their place, their
  bytes and their Ghidra references. A conversion is a wrapper at the drawing call, small
  enough to review.
* A new or changed German text can never show another text's translation. With numbered ids a
  line inserted in the middle of a list shifts every translation below it silently.
* The template can be made from the code as it is today, before any call site is converted.
  That is how `translations/de.pot` exists for the whole game already.

The price: when a German text changes, its translations are orphaned (`tools/i18n.py update`
keeps them as obsolete entries to copy from). The original's texts never change; the mod's do.

When one module uses the same German wording for two things, a name keeps them apart: the note
`// i18n: ctx=look` at the text and `text!("look", LOOK_NAMES[k])` where it is drawn make the
entry `bmp::game::edition|look`. The pilot needs it once ("ORIGINAL" is a tile's title in the
big font and a button in the small one). `tools/i18n.py inventory` finds 5 more texts that are drawn in two fonts.

For UTF-8 texts (`&'static str`: the match reports, the HD labels) there is `text_str!`, and
for a German text that is not a literal (the unscrambled authors' panel) `tr_dyn`.

The selected language belongs to the thread (`thread_local`), like `league_layout::set_layout`:
the game runs on one thread, and tests that select a language do not disturb their neighbours.

### 3.2 One file per language, in a format with tools

`translations/<code>.po` is a gettext PO file in UTF-8: one block per text with the module
(`msgctxt`), the German text (`msgid`) in readable Unicode, the translation (`msgstr`), and
comments that say where the text appears, what its slots mean and how much room it has. PO was
chosen because translators' tools read it (Poedit, Weblate, OmegaT, any text editor), it has a
standard mark for "draft, needs review" (`fuzzy`), and a reader for it is 150 lines without a
dependency (`crates/bmp-i18n/src/po.rs`).

* `translations/de.pot` and `de.newspaper.pot` are the German source, **generated** by
  `tools/i18n.py extract` from the code; nobody edits them. After the code has changed:
  `tools/i18n.py extract`, then `tools/i18n.py update <code>` for each language, which keeps
  every translation whose German text still exists and adds the new texts empty.
* The loader turns Unicode into the game's bytes (`bmp_i18n::encode`), with the German letters
  in the spelling of the German text.
* The program embeds the language files (`crates/bmp/src/lang.rs`); a file
  `translations/<code>.po` in the working directory or beside the program is read instead, so a
  translator sees an edited file at the next start without building anything, and a language
  the program does not know can be tried.

### 3.3 Choosing the language

`bmp --lang it` or `BMP_LANG=it`; default and fallback is German.

The first screen (the choice between the original and Mod 2026) shows the languages as
three buttons, DEUTSCH, ITALIANO, ENGLISH, right of "ORIGINAL / HD". A click switches at once
and is remembered in `Sprache.ini` beside the Mod 2026 data, like the view in `Ansicht.ini`;
`--lang` and `BMP_LANG` win over the remembered choice, and a run from a script that does not
show the first screen (`run --script` without `--select`) does not read it.

**The buttons are on (the owner, 2026-12-19, changing decision D9)**: `lang::CHOICE_BY_DEFAULT`
in `crates/bmp/src/lang.rs` is `true`, although no native speaker has reviewed a language yet.
With `false` the first screen is pixel for pixel what it was before the languages, nothing is
remembered, no `Sprache.ini` is read or written, and `bmp --lang-choice` or
`BMP_LANG_CHOICE=1` shows the buttons for one run (a compile-time assertion in the module's
test has to change with the constant, on purpose). A language that should not be offered is
taken out of `lang::CHOICES`.

The language is chosen at the start. Texts are looked up when drawn, so a switch in the
middle of a game would work for most of them, but stored messages keep their language (1.5)
and the HD view keeps painted labels until its atlas is dropped (`View::forget_labels`, done
by the first screen's switch).

### 3.4 Glyphs the fonts do not have

1. **Fallback (built).** A letter without a glyph is drawn without its accent; Italian adds an
   apostrophe. It is used only for letters that have no drawn glyph. The width check measures
   what is drawn.
2. **Drawn glyphs for the classic fonts (built for Italian).** `à è é ì ò ù`, their capitals
   and the ordinal marks `ª º` are drawn for micro4, flow and newbold in
   `crates/bmp-formats/data/accent_glyphs.txt` (one block per font and letter, readable as
   text) and stand at their CP850 codes (`font::ACCENT_CODES`). `Gfx` installs them, with a
   Scale2x version for the 2x display, when a language is selected; German never loads them.
   micro4 has six rows and its capitals fill them, so the accented capitals there are four
   rows high under a one-pixel mark, as the original did with `Ä Ö Ü`; newbold is capitals
   only, a small accented letter is drawn as its capital. French needs about 25 more letters,
   Spanish 14: the same file takes them.
3. **HD (built for the same letters).** The typeface atlas has slots for the same fourteen
   codes and fills them with Tektur's own outlines.

The German letters' slots stay: `[ ] { | } ~` cannot be drawn in any language.

### 3.5 Checking the fixed widths automatically

Each entry of the template states its room, and where the figure comes from:

| source | entries (interface) | meaning | a wider translation is |
|---|---:|---|---|
| **measured** | 316 | the code names the box: a text centred between two x positions, a line of a message box, a button, or a `// i18n: box=` note | an error |
| **derived**, pixels | 728 | no box in the code: the room is the width of the German text, or of the widest German text of its list; where the left edge is known, the screen edge is the hard limit | a warning ("look at the screen"); beyond the screen edge an error |
| **derived**, characters | 64 | texts painted into pictures (HD labels, icon captions): the length of the longest German text of the place | a warning |
| **free** | 934 (newspaper) | running text the game wraps | - |

How the tool measures: it follows `host.set_font(n)` through a function, the helpers it
calls that leave a font selected, and its callers to know the font (known for 922 of 1050
entries; the other 128 are assumed to be flow and say so), evaluates the integer constants of the drawing call (`centered(host, TEXT, 0x97, 0x120, ...)`
is a box of 137 px), knows the boxes of the dialog helpers (`ui_dialog_box` 118 px, `dialog_okay`
185 px, `dialog_two_choice` 151 px, text buttons 56 px) and of the functions that hand a
parameter on to them (`frame(host, title)`, `okay(host, auto, lines)`), and measures the German text with the
real glyph widths (the 2x fonts of `docs/mod2026/fonts` are exactly twice the original's; a
test compares them with `BMMAIN.EXE`). Where it cannot see the box, a note in the code states
it: `// i18n: font=micro4 box=131 note="..."`. The pilot has such notes, and two other places
(`stats_screens::STAT_ITEMS`, `season_events::renewal_head`) got one while the drafts were
written. No German text is
wider than a box measured this way, which is the check that the boxes are read correctly; the
font tracking is lexical and was wrong for whole screens twice while this was written (found
by texts "wider than the screen"), so a derived room in a font that looks wrong is to be
doubted, not obeyed.

The same rules run in two places:

* `tools/i18n.py check <code>` for the translator: every problem with the entry's id, the two
  texts and the pixels.
* `cargo test -p bmp-i18n` (`tests/translations.rs`), part of `tools/check.sh`: every file in
  `translations/` must be free of errors: no text wider than a measured box or the screen, no
  lost blank at the ends, no lost `$ # ^` slot, no unknown `{slot}`, no extra line, no character
  that cannot be drawn. Warnings are printed, not failed.

What the check cannot know: whether a derived room is really the room, whether two texts
collide, whether a table still lines up. The next step for that is a **draw log**: run the
scripted playthroughs (`tests/mod2026/*.port.txt`, `tests/visual`) in each language with a
recorder in `Gfx::draw_text` that notes font, position and width of every text drawn, and
compare each line's right edge with the German run. That turns derived limits into measured
ones and finds overlaps. Not built.

### 3.6 Captions that are pictures

* **HD labels painted by code** (48, built): asked like any text. A translated label keeps
  its place and gets a box as wide as its letters need, at most 1.4 times the German one
  (`facilities::label_tr`); rows that start at a left edge keep the edge.
* **The mod's icon captions** (11, open): they are painted into the icon sheet when the mod
  data is built, with a 24-letter font of their own. One sheet per language
  (`PIC/3.<code>.VGA`) and a loader that prefers the selected language's would translate
  them; until then they are German in the original look. The HD view writes its own captions
  and translates them.
* **The original's pictures** (20 of the first 100, open, decision D6): the user's files
  cannot be changed. Two ways: a table per picture of rectangles to repaint (fill the
  caption's box, draw the translation with the small caption font), which works for the icon
  sheet, the buttons and the statistics board; or leave them German. The title, the logos and
  the brand pictures stay as they are in any case.
* **HD artwork with words in it**: a language's own file wins (`HD/<code>/...`), else the
  common one. Not built; the HD pictures hold no words today.

### 3.7 Texts with grammar: the newspaper

The 934 report sentences are filled with words in German cases: `{gb}` is "gegen B" or "bei B",
`{wed}` "den Gastgebern", `{k}` "dritten", `{heim}` joins into "Heimsieg"
(`bmp_game::match_report::values`). A sentence-by-sentence translation of German sentences with
German slots does not give good text in any other language. Recommended:

* each language has **its own pools**: its own sentences for the same situations (`WinBig`,
  `WinNarrow` ...), as many as its author writes, with the slots that language needs;
* the words that fill the slots come from a small **module per language** (the prepositions,
  the forms of "the hosts / the visitors", number words), behind one trait;
* the report draws from its own random generator, seeded from the game's
  (`match_report.rs`: "it only seeds the report's own"), so pools of another size do not change
  the game's random numbers, results or saves;
* limits: a headline line has 46 letters, the body about 700 (`match_report.rs`), checked
  when the report is built: a sentence that does not fit is not drawn.

Until then the newspaper of Mod 2026 stays German in every language; its texts are listed in
`translations/de.newspaper.pot` so that their size is known, and not in the language files.
The original's newspaper (110 fixed sentences, 30 photos; in `bmp-game::news`) has no grammar
slots and is part of the interface file.

The fragments of the interface (211) are a smaller form of the same problem: "macht sein" +
number + ". Spiel" fixes the word order. Most can be translated as they are; where a language
needs another order, the joining code gets a template (`"{n}. Spiel"`), one place at a time.

### 3.8 Saves and high scores

Unchanged, and no migration: a save holds numbers and names, and the names (clubs, players,
managers) are not translated. A game saved in one language loads in another. The exceptions
are cosmetic: inbox messages already written keep their language. High-score files hold names
and numbers. The original edition's saves stay byte-compatible with the DOS game because the
language layer never touches what is written.

## 4. Migration order and state

German stays identical at every step: `text!` returns the same slice. Each step was one
commit that passes `tools/check.sh`; "texts" are the texts of the step's files that
`tools/i18n.py coverage` counts as asked.

| step | what | texts | state |
|---|---|---:|---|
| 0 | layer, files, checker, pilot (`edition`) | 30 | done |
| 1 | shared widgets and dialogs (`widgets`, `fatal`, `messages`, `game::season`) | 16 | done |
| 2 | start: `start_menu`, `load_game`, `disk`; the language choice on the first screen, remembered (3.3) | 74 | done; the choice is switched off |
| 3 | the office and what hangs on it: `office`, `season_events`, `season_end` | 109 | done |
| 4 | team: `squad_screen`, `training`, `contract`, `negotiation`, `transfer_screen` | 192 | done |
| 5 | money and stadium: `stadium`, `credits`, `stats_screens`, `finance_screens`, `bmp_game::finance`, `sponsors` | 365 | done |
| 6 | competitions: `tables`, `cup_screens`, `scorers`, `live_match`, `goal_scene`, `bmp_game::season`, the newspaper's frame and the mails of `bmp_game::news` | 227 | done |
| 7 | Mod 2026 screens: `league_stats`, `archive_screens`, `mod_mail`, `bmp_game::stats` | 238 | done |
| 8 | team editor (`teamed`) | 38 | done |
| 9 | HD labels (`hd`) | 49 | done; the mod's icon captions (11) are open (3.6) |
| 10 | glyphs: accented letters for the three fonts, 1x and 2x, and the HD slots (3.4) | 14 letters | done for Italian |
| 11 | original pictures: caption patches (3.6) | ~12 pictures | open, decision D6 |
| 12 | newspaper: per-language pools and slot words (3.7) | 934 sentences per language | open, an author per language |
| 13 | draw log (`BMP_TEXT_LOG`, `tools/i18n.py drawn`) and a pseudo language (`pseudo`) | tooling | done; per-language golden pictures are open |

Not asked, on purpose (12 texts): the currency `" DM"` and the eleven icon captions of
`bmp_game::mod2026`.

How the conversion was checked: `tools/i18n.py pseudo` writes a test language (every text
in ROT13), the port scripts of `tests/mod2026` and `tests/visual` are played in it with
`BMP_TEXT_LOG`, and `tools/i18n.py drawn` lists every drawn line that still holds a German
text of the template. The remaining hits are the newspaper's reports and names.

## 5. Risks

* **Layout.** Most rooms are "as wide as the German text", not measured. A translation that
  passes the check can still collide on screen, above all where a value is drawn at a fixed
  x after a label (`load_game`, the settings of `disk`, the status lines of the finance
  screens, `negotiation`, the stadium's table, the statistics). Mitigation: the draw log, the
  pictures in `progress/i18n/`, and a tester who plays it.
* **Word order.** Many sentences are joined from fragments, names and numbers in the German
  order. A translation can only reword the fragments. Where that reads badly the code needs a
  template with slots; none was added yet.
* **The same text in two fonts or two places.** One entry, one translation, the tightest
  room; a `ctx=` name parts two uses of the same German word with different meanings (the
  column heads `S U N`, the ordinal marks).
* **Text that is compared, cut or joined by code**, and what was done about it:
  * `'!'` marks a header in `stats_screens::STAT_ITEMS`, a leading blank a continuation line
    in the pilot's lists, a first line starting with `"Auto-"` the short message box: the
    notes of the entries say so and the check keeps blanks; the prefix is kept by the drafts.
  * `training`: the five letters `EFPRV` are drawn one by one; a translation is used only if
    it has five letters. The same holds for the twelve month initials of the account book.
  * `" JAHR"` + `"E"`: solved by plural forms (1.3). Other units have one form only
    (`" JAHRE"` of the youth player, `" SPIELER)"`).
  * ordinals: solved (1.3). Rank numbers in lists (`1.`, `2.` before a name) stay full stops.
  * `history_cup_texts` cuts a cup's name to a fixed length and adds a full stop: a
    translation is cut only if it is longer than the cut.
  * a mail template whose `$`/`#` slots a translation moved is filled in German; the check
    reports the order as an error.
  * amounts written inside a text (`"800.000 DM"`) keep the German separator unless the
    translation rewrites them.
  * one-letter marks stay German: foot `L/R`, the tendency signs, the letters `K T E` of the
    training effects, `H`/`A`/`N` for home, away and neutral, `n.V.`, `n.E.`, `G-R`, and the
    form letters `S U N` that `bmp_game::league_stats` hands out as data.
* **Random numbers.** The newspaper's report draws random numbers until its page is full, so
  its length decides what the game draws next. It is written in German, with German number
  format, in every language (`newspaper_generate`). A test compares a season played in
  Italian and English with the German one.
* **Saves.** Mails are stored as written: a game saved in Italian shows its old mails in
  Italian when it is loaded in German. Nothing else in a save depends on the language.
* **`&'static` lifetime.** Translations are leaked once per text and language (some 100 kB);
  fine for a game, wrong for a long-running tool that reloads catalogues.
* **Drafts taken for translations.** The Italian and English files are machine drafts. They are
  marked in the files (`fuzzy`), in the usage text and here. Since 2026-12-19 the first
  screen offers them all the same (3.3): a player can take a draft for a finished translation.
* **Heuristic extraction.** The extractor decides by rules what is a text; `coverage` now
  compares it with what the code asks. A text built with `format!` or a single letter is not
  seen by either.

## 6. Decisions for the owner

Each has a recommendation. **Decided by the owner on 2026-12-19, as recommended: D1, D2 and
D9** (Italian and English first; the original edition and Mod 2026 both get the switch; the
machine drafts ship behind `--lang` only, without a button, until a native speaker has reviewed
them). **Later the same day the owner changed D9: the language buttons on the first screen
are on by default** (3.3), reviewed or not. The owner's order of the same day to translate the game carried out D5 (ordinals and
separator follow the language) and D7 (drawn accents, for Italian), and answered D3 as far as
public sources reach (section 2 and 8). D10 can be added now that the finance branch is
merged. The others are open.

| # | question | recommendation |
|---|---|---|
| D1 | Which languages first? | Italian (a tester exists) and English (needs no glyphs). French and Spanish after the glyph work of step 10. |
| D2 | Does the original edition get the language switch, or only Mod 2026? | Both: the layer is the same code, and the original has fewer texts (767). But the original's pictures stay German until D6, so call it "texts translated, some captions German". |
| D3 | English source: the texts of *The Manager*, or a new translation? | Use *The Manager*'s own wording where the owner can provide that edition (issue #118): it is the authentic text and its lengths were fitted by the authors. The draft in `en.po` is a stand-in until then. |
| D4 | The English edition as an edition (English leagues, pounds, bench of 13), or only English words on the German game? | Keep them apart: language = words and number format; edition = data and money scaling (2). #118 stays its own milestone. |
| D5 | Do ordinals and the thousands separator follow the language (`1st`, `1,000`)? | Yes, the engine has the branches. Make `GAME_OPTION_*` reads at the 12 ordinal and the separator sites ask the language; leave the money scaling at 1. |
| D6 | Translate captions inside the original's pictures by repainting them? | Yes for the icon sheet, the OK/NEIN buttons and the statistics board (they are interface); no for title, logos and brands. |
| D7 | Classic view with real accents (drawn glyphs), or accents in HD only and the fallback in the classic view? | Draw them: Italian and French in capitals without accents look wrong to natives, and the mod already ships its own glyphs. HD-only is acceptable as a first release. |
| D8 | The newspaper of Mod 2026 in other languages: own pools per language (3.7), or German only? | Own pools, later, one language at a time, written by a native author; until then German. |
| D9 | Ship the machine drafts in the program? | Yes, behind `--lang` only and named drafts, so the tester can play them; no language button on the first screen before a review. |
| D10 | Add "the template is current" to `tools/check.sh`? | Yes, after the finance branch is merged (`tools/i18n.py extract` followed by `git diff --exit-code translations/`): otherwise new texts are forgotten. Not added now, because it would fail the other branch's check. |
| D11 | Translate country names of the mod's data and stored inbox messages? | Countries yes (a small table), stored messages no. |

## 7. What was rejected

* **Numbered or named text ids with all German texts moved into a table.** Clean, but it
  rewrites every text constant of the port, loses the Ghidra reference beside each text, and
  makes "German is byte-identical" something to prove instead of something that holds by
  construction.
* **A crate from crates.io (gettext, fluent).** The game's texts are byte strings in its own
  code page with fixed pixel widths; none of that is what those crates solve, and the project
  keeps its dependencies few. Fluent's grammar features would help the newspaper only, which
  needs its own pools anyway.
* **Translations compiled in as Rust tables.** A translator would need Rust and a build.
* **TOML / JSON / CSV.** No translator tooling, no standard draft mark; CSV breaks in
  spreadsheet programs on quotes and encodings.
* **Translating by patching the data segment of `BMMAIN.EXE`** (as an English edition of the
  time would have): the port does not run the executable.
* **One switch for language and edition** (reusing `GAME_OPTION_A/B`): it would change money
  and the bench size with the language.

## 8. State of the two drafts

`translations/it.po` and `translations/en.po` hold a draft for each of the 1251 entries of the
interface: the original game, Mod 2026 without its newspaper reports, the team editor and the
HD labels. They were written by a language model in parts, each part against the limits of
the template; nobody who speaks the language has read them. Every entry is marked `fuzzy`.

Where the wording of the 1992 editions could be read from public sources (section 2,
[`SOURCES.md`](SOURCES.md), the two glossaries beside it), the entry uses it and names the
source in a `# source:` line. Only the interface words were taken, not the editions' leagues,
cups and currencies; a term that does not fit its room here was left out.

| | Italian | English |
|---|---:|---:|
| entries with a draft | 1251 | 1251 |
| reviewed | 0 | 0 |
| wording of TM2027 (305 as it stands, 56 adapted, 14 only `GOL`) | 375 | - |
| wording of the 1992 edition, read from a clean screenshot | 14 | 91 |
| the same, read from a blurry print | 45 | 53 |
| the same, from the English manual only | 0 | 35 |
| kept as in German (names, leagues, abbreviations) | 77 | 116 |
| errors of `tools/i18n.py check` (wider than a measured box, lost slot or blank) | 0 | 0 |
| warnings (mostly: wider than the German text in a derived room) | 198 | 133 |

On 2026-12-19 the owner handed in TM2027, the Italian rework of the game by TheRuler76
([`SOURCES.md`](SOURCES.md)). Its executable pairs every German text of the original with an
Italian one, so 375 Italian entries carry its wording instead of the machine draft; what was
left out and why is in `SOURCES.md`. The pictures named below were taken before that: the
Italian screens have not been looked at again, only measured.

What was looked at in the game: the pictures in `progress/i18n/` of the working copy (first
screen, office, squad, account book, league table, stadium, bank, transfer market, training
camps, cup, live match; original look and HD), taken headless from the test scripts in both
languages. Everything else was only measured. The warnings are the places to look at first,
above all the squad head in English (the edition's `TYPE` and `STRENGTH` push the later
column titles up to seven pixels to the right) and the account book in Italian.

Open in the wording: the Italian form of address (TM2027 says `tu` and `voi`, the edition
`Voi`, the drafts are impersonal with a few `Lei`), a few edition terms a native speaker may
find odd (`STRUGGLE` for commitment), and everything section 5 lists as joined in the German
order. TheRuler76 sent his texts to the owner to be built in (`SOURCES.md`); naming him in the
credits is open.
