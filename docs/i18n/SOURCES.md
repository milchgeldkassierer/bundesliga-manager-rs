# The foreign editions and where their wording comes from

Searched on 2026-12-19 for `docs/i18n/PLAN.md`. Only web pages, magazine scans and screenshots
were read; no program was fetched, and none of the pictures is in this repository. The
wording that could be read is in [`glossary-en.tsv`](glossary-en.tsv) and
[`glossary-it.tsv`](glossary-it.tsv) (wording, German counterpart, screen, source, confidence);
the language files name the source of every entry that uses it (`# source:`).

## Editions

| edition | title | platforms proven | leagues, money | publisher, date | status |
|---|---|---|---|---|---|
| German (original) | Bundesliga Manager Professional | Amiga, Atari ST, DOS | Bundesliga, 2. Liga, Amateur-Oberliga; DM | Software 2000, 1991 | certain |
| English | The Manager | Amiga, DOS | English 1st to 3rd Division 1991/92, FA Cup; pounds | Software 2000 / U.S. Gold, spring 1992 | certain |
| Italian | The Manager | Amiga (PC not proven) | Serie A, B, C1, Coppa Italia; lire, two points for a win | Software 2000 / U.S. Gold, distributed by Leader, autumn 1992 | certain: review of the finished edition with Italian screenshots |
| French | - | - | - | - | no evidence found |
| Polish texts on the English edition | The Manager | Amiga | English leagues, pounds | unknown; probably an unofficial patch (a guess) | seen in screenshots only |

The German executable has branches for French ordinals (`1re`, `2e`) and a money factor of
three; nothing else points to a French edition. An Italian review of June 1992 names England
and Germany as the only releases so far. Two databases that record a release's languages
could not be read (bot checks, not bypassed), and French magazines were not searched.

## Sources, by the key used in the glossaries and the `# source:` lines

| key | what | where |
|---|---|---|
| manual | text of the printed English manual, typed up | https://discmaster.textfiles.com/file/942/LSD%20Docs.iso/FILEZ/lsd32.dms/lsd32.adf/Manager.doc.pp/Manager.doc |
| `launchbox-shot-*`, `launchbox-box-*` | DOS screenshots and the UK box | https://gamesdb.launchbox-app.com/games/details/93728-the-manager |
| `dazeland-amiga-manager-*` | Amiga screenshots | https://dazeland.com/en/Amiga/Manager.html |
| `mya-avg-*` | Amiga gallery; most pictures show the Polish texts, used only for the English captions that survive in them | https://www.myabandonware.com/game/the-manager-y3 |
| `rawg-shot-*` | DOS screenshot | https://rawg.io/games/manager |
| `amigapower14-p077` | Amiga Power 14, June 1992, p. 77 | https://everygamegoing.com/larticle/the-manager-000/45655 |
| `en-cvg16-*`, `it-cvg16-*` | Computer+Videogiochi 16, May 1992, p. 30 (review of the English edition) | https://archive.org/details/computer-videogiochi-16/page/n29 |
| `en-tgm43-*`, `it-tgm43-*` | The Games Machine (Italy) 43, June 1992, p. 106-107 (review of the English edition; announces the Italian one) | https://archive.org/details/the-games-machine-italia-43/page/n105 |
| `en-k40-*`, `it-k40-*` | K 40, June 1992, p. 74-75 (English edition, Amiga and PC) | https://archive.org/details/k-kappa-rivista-40/page/n75 |
| `it-ed-*`, `it-tgmaa11-*` | The Games Machine Action Amiga 11, November 1992, p. 16-17: review of the **finished Italian edition** with eight screenshots | https://archive.org/details/TGMActionAmiga11/page/n15 |
| `it-commgaz8-*` | Commodore Gazette 1992 no. 8, p. 16-17 (Italian edition, price and distributor) | https://archive.org/details/Commodore-Gazette-1992-n08/page/n17 |

Confidence in the glossaries: `read` = clean capture, `read-blurry` = printed or small
screenshot with letters partly unclear, `manual` = only in the manual's text. The manual and
the screen differ in places (`T H A` against `P H A`, `Loans` against `Credits`, `Transfer
List` against `Transfer market`); the screen wins. The Italian review says of its edition that
the translation "non e' delle migliori" and has spelling mistakes; plain misspellings were
corrected and marked "spelling corrected".

## TM2027, the Italian rework by TheRuler76

On 2026-12-19 the owner handed in `TM2027_EXE_WIP.rar`: *The Manager - TM2027*, a work in
progress by TheRuler76 with Nitro81, Boanergos74, Robj78, Bud71 and "Nobody" (its change log
names them). It is the German executable of version 2.0 turned into an Italian game: Serie A
to C with the squads of 2026/27, Coppa Italia, euro, and a translation its change log calls
"completamente rivista e corretta", including the newspaper's match reports. Its editor is at
https://github.com/theruler/THE_MANAGER-BUNDESLIGA_MANAGER-EXE-Editor. Neither the archive
nor its executable is in this repository.

**How its wording was read.** `TM2027.exe` keeps the code of the German `BMMAIN.EXE` in
place: the 1772 far pointers into the data segment sit at the same offsets in both files.
`tools/i18n/tm2027.py` reads the text each pointer leads to in the German file and in the
Italian one and prints them as pairs (1192 pairs of texts; the rest point at tables and
buffers). The pairs are exact by construction, not matched by wording. TM2027 draws `à è é ì ò
ù º` in the slots `* { ] [ } | ~`.

**What was taken** (`# source: TM2027 (TheRuler76)` in `translations/it.po`). 749 of the 1250
entries have a German text that is one of the pairs; 375 of them carry TM2027's wording now:
305 as it stands, 56 adapted (`..., adapted`), and 14 drafts only changed `GOAL` to its `GOL`.
The lines of a message that spans several entries were taken together or not at all.

**What was not taken, and why.** TM2027 is an adaptation, not a line-by-line translation:

* It moves the game to Italy. `Bundesliga` is `Serie A`, `DFB-Pokal` is `Coppa Italia`,
  `Meister` is `SCUDETTO`, the scouts work "sul territorio italiano", the training camps are
  named after Italian coaches, amounts are in `$` (its euro glyph). Here the leagues stay
  German: those entries keep the draft, or TM2027's sentence with the German name put back.
* It gives some slots another message (the notice about a broken goal-scene disk now tells of
  sponsor contracts, the sponsors' notice of a fine by the health office) and turns a few
  labels into something else (`ABBRUCH` is `SCHERZAVO`, `GESPERRT.` is `IN PANCHINA`, the
  player's side of the pitch is his foot). Those keep the draft.
* It has pictures and coordinates of its own, so its table heads carry other column gaps and
  many of its sentences are longer than the boxes of this game. A text wider than a measured
  box was not taken; one much wider than the German text only where the box is known to be
  larger.
* Screens that exist only in Mod 2026 (account book, archive, league statistics) share words
  with the original but not their place; they keep the draft.
* Entries whose draft carries plural forms or an ordinal mark keep it.

The 1992 edition's wording stays where TM2027 did not replace it (59 entries); where both
exist, TM2027's was taken (`MEGASCHERMO` for the edition's `TABELLA`, `PRESTITO` / `ACQUISTO`
for `PRESTARE` / `COMPRARE`, `GOL` for `GOAL`).

**Not used yet:** TM2027's Italian match reports. They are sentences of its own with its own
conditions, a source for the Italian newspaper of `docs/i18n/PLAN.md`, 3.7.

**Consent:** the wording is TheRuler76's work. He sent the archive to the owner to have it
built into this game (the owner, 2026-12-19). He is named here and in each entry's `# source:`
line; a line in the game's credits or the README is still to be written when the Italian
version is published.

## What was not reached

* MobyGames' forty DOS screenshots, Hall of Light, Lemon Amiga: bot checks, not bypassed.
* A long-play video of the Amiga version (it would show nearly every English screen): the
  stream could not be read.
* The English and the Italian program themselves. They would settle every text and its
  length. The German Wikipedia says the edition with the English clubs "is available as
  freeware" and gives no source for it; whether to obtain it is the owner's decision.
