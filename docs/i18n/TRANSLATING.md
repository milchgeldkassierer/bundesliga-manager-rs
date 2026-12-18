# Translating the game

For translators and testers. You need no programming knowledge to work on a language file;
the check at the end needs Python 3 and a copy of this repository, and can also be run for you
by whoever sent you the file.

**State of the files.** `translations/it.po` (Italian) and `translations/en.po` (English) are
**machine drafts**: written by a language model, measured against the limits, read by no native
speaker. Every draft entry is marked `fuzzy` ("Needs work" in Poedit). Your review is what
turns a draft into a translation. The newspaper reports of Mod 2026 are not in the language
files yet and stay German (see the end).

## What to edit

One file per language: `translations/<code>.po`, for example `translations/it.po`. It is a
gettext PO file in UTF-8. Edit it with [Poedit](https://poedit.net) (free; it shows the
German text, a field for the translation, and the notes of each entry) or with any text
editor. Do not edit `de.pot`: it is generated from the program.

An entry looks like this:

```
#. id: d2e0802f · original game · Stadium (stands, prices, building)
#. use: const ROW_HELP; centred between x=151 and x=288
#. note: DS:2818: help text of the stadium rows 0..9 (and status line ids 0..9).
#. max: 137 px | about 32 characters | font micro4 | measured: centred between x=151 and x=288
#. German: 80 px, 19 characters
#: crates/bmp/src/game/stadium.rs:24
#, fuzzy
msgctxt "bmp::game::stadium"
msgid "SITZPLÄTZE AUSBAUEN"
msgstr "AMPLIARE I POSTI"
```

* `msgid` is the German text. Never change it, and never change `msgctxt`.
* `msgstr` is the translation: this is the line you edit.
* `#, fuzzy` marks a draft. When the entry is right, delete that line (in Poedit: untick
  "Needs work"). That is how your progress is counted.
* The first `#.` line gives the entry's **id** (quote it when you report something), whether
  the text belongs to the original game or to Mod 2026, and the screen.
* `use:` says what the text is: the constant or function it belongs to, a button, a line of a
  message box, a table head, part of a line.
* `note:` is the programmers' comment on the text. Codes like `DS:2818` are addresses in the
  original program; ignore them.
* The `#:` line is the place in the source code.

An empty `msgstr ""` means "not translated": the game shows the German text.

## How long a translation may be

The game draws at fixed places on a screen of 320x240 pixels, with small fonts in which
letters have different widths (`i` is narrow, `M` wide). The room of a text is therefore a
**width in pixels in one font**. The `max:` line states it:

```
max: 137 px | about 32 characters | font micro4 | measured: centred between x=151 and x=288
```

* **`137 px`** is the limit. **`about 32 characters`** is the same limit as a rule of thumb, for
  a text made of letters like the German one; a text with many `I` and `L` may be longer, one
  with many `M` and `W` shorter. Only the pixels count, and only the check measures them.
* **`font`** is one of `micro4` (tiny, 4 to 6 pixels per letter), `flow` (7 pixels for most
  letters) and `newbold` (the headline font, 5 to 23 pixels per letter, capitals only).
* The last part says where the limit comes from:
  * **`measured`**: the program names the box (a centred text, a line of a message box, a
    button). This limit is hard: a wider text runs over the frame. The check reports an error.
  * **`derived`**: the program does not name a box, so the limit is the width of the German
    text, or of the widest German text of the same list. A wider translation *may* still fit;
    nobody knows without looking at the screen. The check reports a warning. If
    `screen edge at N px` is given, N is the hard limit.
  * **`free`**: running text that the game wraps (the newspaper).
* `German: 80 px, 19 characters` is what the German text takes.
* A limit in characters only (`max: 9 characters | derived ...`) belongs to a label that is
  painted into a picture; there the letters get narrower when the word gets longer.

When a translation does not fit: say it shorter, or use an abbreviation a football reader
knows. The German original abbreviates a lot too (`ABW`, `MIT`, `ANG`, `V.DAUER`).

## Slots and blanks

* **`$`**, **`#`** and **`^`** in the original's templates stand for a name, a number and a line
  break. Keep them all; a text with `^` is several lines, and each line must fit.
* **`{a}`**, **`{b}`**, **`{e}`** ... in the newspaper texts are replaced by the game. Keep them
  exactly as they are written.
* **Blanks at the start or end** belong to the text (`" Spieltag"` follows a number, `"Tore: "`
  precedes one). Keep exactly as many as the German text has.
* **Table heads** (`use: table head`) place their columns with runs of blanks. Every column
  title must start where the German one starts; shorten the titles and fill up with blanks. The
  check prints the positions.
* **Capitals stay capitals.** Many texts are in capitals because their font has nothing else.

## Letters the classic fonts cannot show yet

The original fonts have the letters of ASCII and the German `ä ö ü ß Ä Ö Ü`, plus the euro sign
in Mod 2026. They have **no accented letters** (`à è é ì ò ù ç ñ` ...).

* Write correct text with accents all the same. Until the fonts get these letters, the game
  draws the letter without its accent; in Italian it adds an apostrophe (`PERCHE'`, `CITTA'`).
  The check measures what is really drawn, so an accented letter costs the width of the
  apostrophe as well.
* The characters `[ ] { } | ~ \` cannot be drawn at all (their places in the fonts hold the
  German letters).
* The headline font `newbold` has capitals, digits and `- . :` only: no apostrophe, comma,
  `!` or `?`. The check warns when a text uses a sign its font does not have.
* The HD view's typeface has every letter of the Latin alphabets.

## What not to translate

Names of clubs, players, people, stadiums, sponsors and brands; `Bundesliga`, `DFB`, `UEFA`,
`Champions League`, `Mod 2026`, `HD`; currency signs. If an entry is only such a name, copy the
German text into `msgstr` (and remove `fuzzy`).

## Checking your file

From the repository's folder:

```
python3 tools/i18n.py check it
```

lists every problem with the entry's id, the German text, your text and the reason, for
example:

```
ERROR   d2e0802f [bmp::game::stadium] 'SITZPLÄTZE AUSBAUEN' -> 'AMPLIARE TUTTI I POSTI A SEDERE DELLO STADIO': 168 px, room is 137 px (measured): 31 px too wide
WARNING dd099274 [bmp_game::stats] 'Wadenzerrung' -> 'Stiramento al polpaccio': 140 px, room is 84 px (derived): 56 px too wide
```

An **error** must be fixed (too wide for a measured box or for the screen, a lost slot or
blank, more lines than the German text, a character that cannot be drawn). A **warning** asks
for a look: wider than the German text, capitals lost, a sign missing in the font, columns of
a table head moved. The last line counts reviewed entries, drafts and untranslated ones.
`python3 tools/i18n.py stats` shows the numbers of all files.

To see your text in the game, start it from the repository's folder with your language:
`bmp --lang it run` (the program reads `translations/it.po` from the folder it is started in).
**Only the first screen, the choice between the original and Mod 2026, uses the language
files so far**; the other screens follow as they are converted (`docs/i18n/PLAN.md`).

## What to look at first

1. The entries with warnings of `tools/i18n.py check <code>`: there the draft is wider than the
   German text and may not fit.
2. Short words without context (`TOR`, `ABW`, `SP`, `S-U-N`): the draft may have guessed the
   wrong meaning. The `use:` and `note:` lines and the screen name help; when in doubt, ask.
3. The screens you see most: office, squad and line-up, transfer market, match day.
4. The game's tone: the original is casual and sometimes cheeky ("OH NEIN !", "Was denn...?
   NOCH besser ???"). The translation should be too.

## Wording the drafts chose, to confirm or change

The drafts had to pick one of several possible words in many places. These choices run
through the whole file; changing one means changing it everywhere (search the file).

**Italian**

* Transfers are `Mercato` everywhere (`Trasferimenti` does not fit the buttons).
* League: `LEGA` in labels and column heads, `campionato` in sentences; match day `Giornata`;
  table `Classifica`; `Ligaphase` is `fase campionato`, or `Girone` where that is too long.
* Matches: `GARE` in tight labels, `PRESENZE` for a player's appearances, `partita` in sentences.
* Cards: `Ammonito` / `Espulso` / `Doppio giallo`, columns `AMM.` / `ESP.`.
* Win, draw, loss: `VINTE` / `PARI` / `PERSE`; home and away `CASA` / `TRASFERTA`, in the
  record lines `IN CASA` / `FUORI`.
* "Deutsche Meisterschaft ... gewinnt die" became `Bundesliga ... vince la`, because the same
  line is used for the Champions League and needs the feminine form.
* Ordinals in mails are `100a gara`, `100o gol`: the fonts have no `ª º`.
* Injuries are full terms (`Stiramento al polpaccio`) and wider than the German compounds:
  look at them in the squad list.
* Cheeky lines: `NADA`, `(PIVELLO)`, `(AL CAPOLINEA)`, `SCALDA LA PANCHINA`, `NON CI PENSO`,
  `E VA BENE.`, `NEANCHE UNO`.
* The manager is addressed with `Lei`.
* Kept German on purpose: the names of the training camps (they are jokes), league and cup
  names (`DFB-Pokal` in lists, `Coppa di Germania` where there is room).

**English**

* `match` for fixtures, `games` for a player's appearances; match day is `Matchday`.
* A second yellow card is `Second yellow` / `2ND YEL.`, not "yellow-red".
* Table heads: `POS`, `P`, `PTS`, `AST.`, `AVG.`; streaks are `STREAKS`.
* `KÜNDBAR` (sponsor contract) is `ROLLING`; `Ablöse` is `Fee`.
* The German school grades of the stadium are `INADEQUATE` ... `VERY GOOD`.
* League names stay German (`2. Bundesliga`, `OBERLIGA`); amounts keep the German separator
  (`1.000.000 DM`) because the program writes the numbers.
* Jokes: `(FRESH AS A DAISY)`, `(ON HIS LAST LEGS)`, `NOT A CHANCE`, `ZILCH`, `NOPE`.

Three things look wrong in both drafts and cannot be fixed in the file: a plural "E" that
the program adds itself (`2 YEARE`, `2 ANNIE`), ordinals with the German full stop
(`12. Matchday`), and cup names cut after 17 letters in the manager's history. They are
listed in `docs/i18n/PLAN.md` and will be solved in the program.

## Sending the file back

Send the whole `.po` file (or, if you work with git, a branch that changes only that file).
Entries you have read and found right: without `fuzzy`. Entries you are unsure about: leave
`fuzzy` and add a line starting with `# ` (hash and blank) above the entry with your question;
such lines are translator comments and are kept.

## Not in the language files yet

* **The newspaper of Mod 2026** (934 sentences and headlines, `translations/de.newspaper.pot`):
  its sentences are filled with German words in German cases, so translating them one by one
  does not give good text. Each language will get sentences of its own
  (`docs/i18n/PLAN.md`, 3.7). Do not translate that file.
* **Words inside pictures** of the original (the captions of the icons, "OK"/"NEIN" buttons,
  the newspaper's masthead ...): they are part of the original's picture files.

---

**In breve (italiano).** Si modifica solo `translations/it.po`, riga `msgstr`. La riga `max:`
indica la larghezza massima in pixel (e, in modo approssimativo, in caratteri): `measured` è un
limite rigido, `derived` è la larghezza del testo tedesco e va verificata sullo schermo. Non
toccare `msgid`, `$`, `#`, `^`, `{a}` e gli spazi iniziali o finali. Togliere `fuzzy` quando una
voce è corretta. Le lettere accentate si scrivono normalmente: per ora il gioco le disegna come
`E'`. Controllo: `python3 tools/i18n.py check it`.
