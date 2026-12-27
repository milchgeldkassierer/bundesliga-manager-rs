# Translating the game

For translators and testers. You need no programming knowledge to work on a language file;
the check at the end needs Python 3 and a copy of this repository, and can also be run for you
by whoever sent you the file.

**State of the files.** `translations/it.po` (Italian) and `translations/en.po` (English) are
**machine drafts**: written by a language model, measured against the limits, read by no native
speaker. Every draft entry is marked `fuzzy` ("Needs work" in Poedit). Your review is what
turns a draft into a translation. The portable build includes the match reports and picture captions described below.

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
* **A unit after a number** (`forms:` in the entry, for example `" JAHR"`): German joins a
  plural ending in the code. Write the singular and the plural with a bar between them and
  the same blanks on both, `" ANNO| ANNI"`, `" YEAR| YEARS"`; one form without a bar serves
  both.
* **The mark after an ordinal number** (German text `.`, context `...|ordinal-day`,
  `ordinal-place` and so on; the note says what follows the number). Write the mark of your
  language: `th` gives the English `1st 2nd 3rd 4th`, `e` the French `1re 2e`; anything else is
  written as it is, so Italian writes `ª` before a feminine noun, `º` before a masculine one,
  or keeps the `.`. German writes some words directly after its full stop
  (`6.SPIELTAG`); where the note says that a word follows directly, end your mark with a
  blank (`th `, `ª `) if your language wants one.
* **Single letters** that head a column or stand for a word (`S U N` for won, drawn, lost;
  `EFPRV`, the initials of five texts of the training camps; the twelve initials of the
  months): keep the number of letters.
* **The sign between thousands** is a line of the file's header, `X-Thousands-Separator: ,`
  (allowed: `.` `,` `'` and a blank); without the line it is the German full stop.

## Letters

The original fonts have the letters of ASCII and the German `ä ö ü ß Ä Ö Ü`, plus the euro sign
in Mod 2026. The port has drawn the letters Italian needs for all three fonts and for the HD
view: **`à è é ì ò ù À È É Ì Ò Ù`** and the ordinal marks **`ª º`**
(`crates/bmp-formats/data/accent_glyphs.txt`). Write them normally.

* Any other accented letter (`ç ñ â ê ô ü` in capitals ...) has no glyph yet: the game draws
  the letter without its accent (in Italian with an apostrophe after it), and the check
  measures what is really drawn and lists the letter. French and Spanish need their letters
  drawn first.
* The apostrophe of the smallest font is a block of two by two pixels in the original and
  reads like a quotation mark; while a language is selected it is drawn one pixel wide.
* The characters `[ ] { } ~ \` cannot be drawn at all (their places in the fonts hold the
  German letters), and `|` only parts the two forms of a unit.
* The headline font `newbold` has capitals, digits and `- . :` only: no apostrophe, comma,
  `!` or `?`; an accented small letter is drawn as its capital. The check warns when a text
  uses a sign its font does not have.
* In the smallest font the accents are one or two pixels; say so if a word becomes hard to
  read, a synonym without accent may be the better choice there.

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
The first screen also shows the languages as buttons and remembers the one you click
(`Sprache.ini` beside the Mod 2026 data); `--lang` wins over it. The screens of the game, of Mod 2026 and of the team editor use the language
files; what stays German is listed at the end.

**Where a wording comes from.** The game was sold abroad as *The Manager* (English, 1992) and
in an Italian edition (1992). Where their wording could be read from public screenshots,
magazine scans or the English manual, the entry uses it and says so in a line
`# source: ...` above it. Such a wording is the authors' own; change it only if it is wrong
on this screen. In the Italian file most such lines read `# source: TM2027 (TheRuler76)`:
the wording of TM2027, an Italian rework of the game made in 2026 by Italian fans
([`SOURCES.md`](SOURCES.md)); `adapted` marks a text changed for this game, which keeps the
German leagues. Everything without a `# source:` line is a draft.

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
Entries with a `# source:` line carry the wording of an edition or of TM2027
([`SOURCES.md`](SOURCES.md) lists the sources): in Italian 375 from TM2027 and 59 from the
1992 edition (14 read clearly, 45 from blurry prints), in English 179 from the 1992 edition
(92 read clearly, 54 blurry, 33 only from the manual).

**Italian**

* From TM2027: `GOL` (not the edition's `GOAL`), `MEGASCHERMO` (the scoreboard), `TITOLARE` /
  `PANCHINA` / `ROTTO` in the squad list, `MANAGER` for the human players (`LEGA` / `MANAGER`
  switches a list between the whole league and the managers' clubs), `PRESTITO` / `ACQUISTO`,
  `Occasione per`, `Gol segnato da`, `Ammonizione per`, the training fields `Forma fisica`,
  `Tecnica individuale`, `Finalizzazione`, `Tattiche di squadra`, the records `(C) MIGLIOR
  VITT.` / `(F) PEGGIOR SCONF.` (C = casa, F = fuori, as in the list's head `T C F`; TM2027
  writes them out and says `(T)` for trasferta), the months in small letters,
  and most dialogs of the bank, the transfer market and the negotiations, which TM2027
  rewrote freely and cheekily (`MI PARE OVVIO`, `ANCHE NO`, `GIAMMAI!`).
* From the 1992 edition, where TM2027 has nothing that fits: `LA VOSTRA SQUADRA`, `IL VOSTRO
  SALDO:`, `Saldo:`, `Totale debiti:`, `ATTUALE` / `DOPO I LAVORI`, `POSTI A SEDERE` / `IN
  PIEDI` / `AL COPERTO`, `RIFLETTORI`, `CONDIZIONE`, `POR` / `DIF` / `CEN` / `ATT`, `PARTITE`,
  `SPESE`, `SALARIO`. Doubtful and worth a native look: `FORZA` for the commitment bar,
  `SOMMA MASSIMA`.
* The form of address is mixed: TM2027 says `tu` in some dialogs and `voi` in others, the
  1992 edition says `Voi`, the drafts are impersonal or use `Lei` in about eight entries. One
  form should win.
* Not taken from TM2027 on purpose: its Italian leagues and cups, `$`, the Italian names of
  the training camps, `POSTI DISTINTI` / `POSTI IN CURVA` for seats and terraces, and
  sentences longer than the boxes of this game ([`SOURCES.md`](SOURCES.md) has the rules).
* Transfers are `Mercato` on buttons (`Calciomercato` does not fit); match day `Giornata`;
  table `Classifica`; `Ligaphase` is `fase campionato`, or `Girone` where that is too long.
* Cards: `Ammonito` / `Espulso` / `Doppio giallo`, columns `AMM.` / `ESP.`.
* Ordinal marks: `ª` before `Giornata`, `º` before `posto` and `Minuto`; days of the month
  keep the full stop (`24. Dicembre`), because the mark cannot be empty.
* "Deutsche Meisterschaft ... gewinnt die" became `Bundesliga ... vince la`, because the same
  line is used for the Champions League and needs the feminine form.
* Injuries are full terms (`Stiramento al polpaccio`) and wider than the German compounds:
  look at them in the squad list.
* Cheeky lines: `NADA`, `(PIVELLO)`, `(AL CAPOLINEA)`, `SCALDA LA PANCHINA`, `NON CI PENSO`,
  `E VA BENE.`, `NEANCHE UNO`.
* Kept German on purpose: the names of the training camps (they are jokes), league and cup
  names (`DFB-Pokal` in lists, `Coppa di Germania` where there is room).

**English**

* From the edition: `MAIN MENU`, `PROCEED`, `YOUR TEAM`, the squad head `TYPE NAME PL STRENGTH
  GO YC RC STATUS TD`, `PICKED` / `SUBSTIT.`, `STRUGGLE` (the commitment bar), the table head
  `POS CLUB RESULTS PL W-D-L POINTS GOALS`, `HOME` / `TOTAL` / `AWAY`, `AT THE MOMENT` /
  `AFTER IMPROVEMENTS`, `STANDING PLACES`, `COVERED SEATS`, `STATE`, `FACILITIES`,
  `ADMISSION CHARGE`, `Balance:`, `Debts in total:`, `Interest/month:`, `Ads-costs`,
  `TV-rights`, `PRESS BUTTON`, `NO WAY!`. They are the authors' words, odd or not.
* Loans are `LOAN` / `LOANS` in dialogs and in the account book (the manual's word); the
  edition's screen title `Credits` is part of a picture and appears nowhere.
* `match` for fixtures, `games` for a player's appearances; match day is `MATCHDAY`.
* A second yellow card is `Second yellow` / `2ND YEL.`, not "yellow-red".
* `KÜNDBAR` (sponsor contract) is `ROLLING`; `Ablöse` is `Fee`.
* League names stay German (`2. Bundesliga`, `OBERLIGA`). Numbers are written `1,000,000`
  (`X-Thousands-Separator: ,`), also inside texts.
* Jokes: `(FRESH AS A DAISY)`, `(ON HIS LAST LEGS)`, `NOT A CHANCE`, `ZILCH`, `NOPE`.

What still reads wrong in both languages and cannot be fixed in the file is listed in
`docs/i18n/PLAN.md`, section 5: sentences joined in the German order, one-letter marks that
stay German in the legacy game.

## Sending the file back

Send the whole `.po` file (or, if you work with git, a branch that changes only that file).
Entries you have read and found right: without `fuzzy`. Entries you are unsure about: leave
`fuzzy` and add a line starting with `# ` (hash and blank) above the entry with your question;
such lines are translator comments and are kept.

## Portable 2.0

* The German writer keeps its original wording. English and Italian use the same situations and story priorities. Edit the entries in context `mod2026.report` in the PO files. Keep every placeholder. The source keys are listed in `portable.pot`, which is included when generating `de.pot`. The German archive `de.newspaper.pot` documents the individual German alternatives.
* The portable build repaints imported menu and match captions in memory. Look for `match.image`, `bmp::hd::facilities` and `bmp::hd::office_art`. Keep brand names and club names intact. The UI for importing local data uses `bmp.package`.
* The language buttons in Classic verwalten.cmd write `saves/Sprache.ini`. Restart the game to apply changes. External PO files in data/texts override the built-in entries.

* **Texts kept from before.** Messages in the inbox are stored as written: a saved game keeps
  the language its messages were written in.

---

**In breve (italiano).** Si modifica solo `translations/it.po`, riga `msgstr`. La riga `max:`
indica la larghezza massima in pixel (e, in modo approssimativo, in caratteri): `measured` è un
limite rigido, `derived` è la larghezza del testo tedesco e va verificata sullo schermo. Non
toccare `msgid`, `$`, `#`, `^`, `{a}` e gli spazi iniziali o finali. Togliere `fuzzy` quando una
voce è corretta. Le lettere accentate (`à è é ì ò ù`, anche maiuscole, e `ª º`) si scrivono
normalmente: il gioco le disegna. Una riga `# source:` indica da dove viene il testo: da TM2027
di TheRuler76 (`adapted` = adattato a questo gioco, che resta in Germania) o dall'edizione del
1992. Controllo: `python3 tools/i18n.py check it`.
