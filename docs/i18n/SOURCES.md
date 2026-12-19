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

## What was not reached

* MobyGames' forty DOS screenshots, Hall of Light, Lemon Amiga: bot checks, not bypassed.
* A long-play video of the Amiga version (it would show nearly every English screen): the
  stream could not be read.
* The English and the Italian program themselves. They would settle every text and its
  length. The German Wikipedia says the edition with the English clubs "is available as
  freeware" and gives no source for it; whether to obtain it is the owner's decision.
