# Bundesliga Manager Professional (Rust Port)

> **Disclaimer.** This project is not affiliated with Software 2000, the DFL, the DFB or
> any football club. No original game data is included; you need your own copy of the game.

A faithful port of the DOS classic **Bundesliga Manager Professional** (Software 2000, first
released in 1991) to Linux, written in Rust. The port follows version 2.0 of the game (1992),
which offers the 1992/93 season as a second start. It is not a remake "inspired by" the original: every screen, every rule
and every random draw was reconstructed from the original executables with Ghidra, and it is
checked frame by frame against the DOS game running in DOSBox.

The same program also contains **Mod 2026**: the game with the clubs, squads, leagues and
European cups of the 2026/27 season. At the start you choose which of the two to play (see
[Original or Mod 2026](#original-or-mod-2026)).

<p align="center">
  <img src="docs/screenshots/title.png" width="400" alt="Title screen">
  <img src="docs/screenshots/office.png" width="400" alt="The manager's office">
</p>

> **No original game data is included.** You need your own copy of the DOS game. The port
> reads its pictures, sounds, club database and save games at runtime.

## Original or Mod 2026

<p align="center">
  <img src="docs/screenshots/edition-choice.png" width="640" alt="The choice between the original and Mod 2026">
</p>

When the game starts on your copy of the original data, it first asks which game you want to
play. A click on a tile starts it:

- **Original** is the game of 1991 as it was: the port plays it from your data directory,
  unchanged, and loads and writes the save games of the DOS version.
- **Mod 2026** is the same game moved to today. The first click writes the mod's data into a
  directory of its own next to the original one (`~/games/BMP-MOD2026` for `~/games/BMP`);
  your original data stays untouched. Later starts reuse that directory, and after a program
  update it is written again while saved games and high scores stay.

| | Original | Mod 2026 |
|---|---|---|
| Season | 1992/93 or 1963/64 | 2026/27 |
| Clubs, squads, crests | Those of the time | Those of October 2026, including the foreign clubs of the European cups |
| Leagues | Bundesliga, 2. Bundesliga, Amateur-Oberliga | Bundesliga and 2. Bundesliga with 18 clubs, 3. Liga with 20, relegation play-offs as today |
| Points and money | Two points for a win, D-Mark | Three points for a win, euro, sponsor offers that follow the club's brand value, haggling in rounds |
| DFB-Pokal | As in the original | 64 clubs in the first round |
| European cups | Three cups, knock-out rounds from the start | Champions, Europa and Conference League: league phase with 36 clubs, play-offs, knock-out rounds, and a five-year ranking of the countries |
| Statistics | As in the original | Additional league statistics, assists and cards |
| Display | 320x240 | The same screens; crests, portraits and sponsor logos are sharper, and a local tool makes the stadium and training camp pictures sharper too |
| Save games | Those of the DOS version, in both directions | Its own; the two games refuse each other's saves |

| | |
|---|---|
| ![Mod 2026: start menu](docs/screenshots/mod2026-start-menu.png) | ![Mod 2026: office](docs/screenshots/mod2026-office.png) |
| *Start menu with the clubs of 2026* | *The office at the start of the 2026/27 season* |
| ![Mod 2026: 2. Bundesliga table](docs/screenshots/mod2026-table.png) | ![Mod 2026: Champions League match day](docs/screenshots/mod2026-champions-league.png) |
| *Table of the 2. Bundesliga after nine match days* | *Second match day of the Champions League's league phase* |
| ![Mod 2026: Champions League table](docs/screenshots/mod2026-champions-league-table.png) | ![Mod 2026: five-year ranking](docs/screenshots/mod2026-five-year-ranking.png) |
| *Table of the league phase* | *Five-year ranking of the countries* |
| ![Mod 2026: sponsor negotiation](docs/screenshots/mod2026-sponsor-negotiation.png) | ![Mod 2026: stadium](docs/screenshots/mod2026-stadium.png) |
| *Haggling with a sponsor, round by round* | *Stadium screen with the picture made by `tools/upscale-pictures.py`* |

The mod's pictures are taken from its window: the screens are the original's, doubled, and
only the crests, portraits, sponsor logos and the stadium picture are finer than that.

`bmp run --game original` or `bmp run --game mod2026` skips the question, and `--mod-data
<dir>` names another directory for the mod's data. The mod only changes what its data
directory switches on: with the original data the program plays the original game. Every
change of the mod against the original is listed in
[`docs/mod2026/CHANGES.md`](docs/mod2026/CHANGES.md); the reasons are in
[`docs/mod2026/PRD.md`](docs/mod2026/PRD.md).

## The game

Bundesliga Manager Professional puts you in charge of a German football club. You pick a club,
type in your name and run the club for one, three or an endless number of seasons, starting
either in the historic 1963/64 season or in 1992/93. Up to four managers can play at the same
table in hot-seat mode.

As a manager you are responsible for everything:

- **The team:** set the line-up and tactics on the tactics board, decide on training and book
  training camps, watch fitness, injuries and suspensions.
- **Transfers and contracts:** buy, sell and loan players on the transfer market, answer offers
  from other clubs, and negotiate contract length and salary with your players.
- **Finances:** ticket prices, sponsors and advertising boards, TV money, loans with interest,
  and the expansion of your stadium, stand by stand.
- **Competitions:** Bundesliga, 2. Bundesliga and Oberliga with promotion, relegation and the
  relegation play-off, the DFB-Pokal and the three European cups, each with its own draw.
- **Match days:** follow your match live with a minute ticker, chances, cards and injuries,
  watch animated goal scenes, read the newspaper report the next morning and see how the other
  results changed the table.

The computer clubs play by the same rules: they shift in strength over the weeks, react to
results and compete with you for players and titles. The game keeps statistics, an eternal
table, the history of each manager and a high-score table.

## Screenshots

All screenshots are rendered by the port.

| | |
|---|---|
| ![Start menu with the club carousel](docs/screenshots/start-menu.png) | ![League table with club information](docs/screenshots/tables.png) |
| *Start menu: choose your club and enter your name* | *League tables with club information* |
| ![Transfer market](docs/screenshots/transfer-market.png) | ![Live match view](docs/screenshots/live-match.png) |
| *Squad and transfer market* | *Live match view with goal panel* |
| ![Goal scene](docs/screenshots/goal-scene.png) | ![DFB-Pokal draw](docs/screenshots/cup-draw.png) |
| *Animated goal scene* | *DFB-Pokal draw* |

## How faithful is it?

| Area | Status |
|---|---|
| Game flow | Logo intro → title with music → start menu → new game or saved game → office → season → season end → game end |
| Office | All six areas: info (statistics, eternal table, history, stadium, loans, advertising), tables, team (line-up, contracts, transfer market, training, training camp, top scorers), cups, disk/options, quit |
| Match day | Live view, goal and miss scenes, half-time and full-time results, tables, newspaper, cup draws, title ceremonies, substitutions |
| Game logic | Complete: finances, computer clubs, match simulation, leagues, cups, squad, transfers, new game, newspaper, season loop |
| Random numbers | Bit-exact: the same seed gives the same season as the DOS game |
| Team editor | `TEAMED.EXE` with all its screens; the `MANA.DAT` and crest files it writes are byte-identical to the original's |
| Graphics | About 370 reference frames of the game and the editor; all but 20 match the original pixel for pixel, the rest differ only in the mouse pointer position or a documented bug fix (99.7 % or better) |
| Sound | Title music on an OPL2 (YM3812) emulation; the register stream equals the original driver's write for write; digitised crowd, whistle and goal sounds |
| Save games | Read and written byte for byte compatible with the DOS version, in both directions |

Version 1.0.0 (tag `v1.0.0`) marks the 1:1 port as complete. Obvious bugs of the original
were fixed and are marked as deviations in the specifications; everything else behaves like
the DOS version. The table describes the original game; Mod 2026 departs from it on purpose
and is checked against golden frames of its own instead of the DOS game. Version 1.1.0 is
the first release with Mod 2026 in the same program.
Known gaps are tracked in the [issues](../../issues).

The game was also sold in English as *The Manager*, with the English leagues. The engine still
contains the switches for that edition (English ordinal suffixes and number format). An English
version of the port is planned once the German port is complete.

## Installation and running

The program is built from source with Rust and needs the SDL2 library. **Linux (x86-64) is
where the port is built and tested.** The source also compiles for Windows and macOS, and
the steps below follow the usual way of building an SDL2 program there, but the project has
not tested those builds yet; reports are welcome in the [issues](../../issues).

On every system you also need **your own copy of the DOS game** (see
[The original game data](#the-original-game-data)) and **Rust 1.88 or newer**: the code uses
edition 2024 (Rust 1.85) and language and library features stabilised in Rust 1.88. An
existing installation is brought up to date with `rustup update`; `rustc --version` shows the
version.

### Linux

1. Install a C toolchain, git, curl and the SDL2 development libraries:

   | Distribution | Command |
   |---|---|
   | Debian, Ubuntu, Linux Mint | `sudo apt install build-essential curl git libsdl2-dev` |
   | Fedora | `sudo dnf install gcc curl git SDL2-devel` |
   | Arch Linux | `sudo pacman -S --needed base-devel curl git sdl2` |

   `pkg-config` is not needed: the program links against the system's `libSDL2` directly.
2. Install Rust with [rustup](https://rustup.rs) and load its environment into the current
   shell:

   ```sh
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   . "$HOME/.cargo/env"
   ```

3. Continue with [Getting the source](#getting-the-source).

### macOS

1. Install Apple's command line tools (compiler and git): `xcode-select --install`.
2. Install [Homebrew](https://brew.sh) and with it SDL2: `brew install sdl2`.
3. Install Rust with [rustup](https://rustup.rs):

   ```sh
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   . "$HOME/.cargo/env"
   ```

4. Tell the linker where Homebrew keeps its libraries, in the shell you build in:

   ```sh
   export LIBRARY_PATH="$LIBRARY_PATH:$(brew --prefix)/lib"
   ```

5. Continue with [Getting the source](#getting-the-source). The commands of the following
   sections work unchanged in the macOS terminal.

### Windows

The commands are for PowerShell.

1. Install Rust with [rustup](https://rustup.rs) (`rustup-init.exe`). It offers to install
   the Visual Studio build tools ("Desktop development with C++"), which the build needs;
   accept that. Install [Git for Windows](https://git-scm.com/download/win) too.
2. Download the SDL2 development package for Visual C++ from the
   [SDL releases](https://github.com/libsdl-org/SDL/releases): a file named
   `SDL2-devel-2.x.y-VC.zip` of a 2.x release (not SDL 3). Unpack it, for example to
   `C:\SDL2`, so that `C:\SDL2\lib\x64\SDL2.lib` exists.
3. [Get the source](#getting-the-source), then build with the SDL2 library directory on the
   linker's search path and put `SDL2.dll` next to the program:

   ```powershell
   $env:RUSTFLAGS = "-L C:\SDL2\lib\x64"
   cargo build --release -p bmp
   Copy-Item C:\SDL2\lib\x64\SDL2.dll target\release\
   ```

4. The program is `target\release\bmp.exe`. Where the following sections write
   `./target/release/bmp --data ~/games/BMP run`, use for example:

   ```powershell
   .\target\release\bmp.exe --data C:\Games\BMP run
   ```

Copy the game's directory with the Explorer instead of `cp`, and if it came from a CD, clear
the write protection with `attrib -R C:\Games\BMP\* /S /D`. The renaming to upper case
described below is not needed on Windows (and on macOS with its default file system), where
file names ignore case.

### Getting the source

```sh
git clone https://github.com/milchgeldkassierer/bundesliga-manager-rs.git
cd bundesliga-manager-rs
```

The default branch `main` holds everything: one program plays the original game and Mod
2026. The tag `v1.0.0` is the 1:1 port before the mod, `v1.1.0` the first release with the
mod; the branch `mod_2026` is kept at the state of `main` for older links.

### Building

```sh
cargo build --release -p bmp
```

The first build downloads the dependencies from crates.io and takes a few minutes. The
program ends up as `target/release/bmp` (`target\release\bmp.exe` on Windows); it is
self-contained apart from SDL2 and can be copied anywhere. `./target/release/bmp --help` lists every command and option.

### The original game data

The port expects the data of **version 2.0 (1992)** of Bundesliga Manager Professional,
the version with the 1992/93 season as a second start, from your own copy of the game. The
data directory is the game's installation directory and must contain:

| File or folder | Content |
|---|---|
| `BMINTRO.EXE` | The logo intro (its animation and palette are read from it) |
| `BMMAIN.EXE` | The game (its fonts and palettes are read from it) |
| `MANA.DAT` | The club database |
| `PIC/` | Pictures (`*.VGA`, `*.CP`, `1.PAL`) |
| `SOUND/` | `BM2TITLE.CMF` (title music) and `DIGI.VOC` (crowd, whistle, goal) |
| `TORE/` | The goal scenes |

`TEAMED.EXE`, `BMLOADER.EXE`, `BMP.BAT`, the high-score files `HIGH.*` and the save games
`*.MAN` may be there too; the port never runs the DOS programs.

**File names are case-sensitive on Linux.** The port looks for the upper-case names of the
DOS game (`BMMAIN.EXE`, `PIC/47.CP`). Only save games and high-score files are found in any
case. If your copy came with lower-case names (`bmmain.exe`, `pic/`), rename everything to
upper case once, inside the data directory:

```sh
find . -depth -mindepth 1 -execdir sh -c 'n=$(printf %s "$1" | tr a-z A-Z); [ "$1" = "$n" ] || mv "$1" "$n"' _ {} \;
```

**Work on a copy.** The game writes its save games and high scores into the data directory,
and the team editor rewrites `MANA.DAT` and the crest pictures in `PIC/`. Copy the game to a
directory of its own (files from a CD or another read-only source also need to be made
writable):

```sh
cp -r /path/to/your/BMP ~/games/BMP
chmod -R u+w ~/games/BMP
```

### Running

```sh
./target/release/bmp --data ~/games/BMP run
```

`--data` points to the data directory. Alternatively set the environment variable `BMP_DATA`
once and leave `--data` out:

```sh
export BMP_DATA=~/games/BMP
./target/release/bmp run
```

On the original data the program first asks [which game to play](#original-or-mod-2026).
The game then starts like `BMP.BAT` in DOS: the Software 2000 logo intro, then the title
screen with the music, then the start menu, where you pick a club, enter your name and choose
the start season, or load a saved game. The window shows the original's 320x240 screen at
three times its size, and Mod 2026 in its 640x480 display at 1.5 times.

| Option | Effect |
|---|---|
| `run 0` or `run --nosound` | No sound, like `BMP.BAT 0` in the original |
| `run --skip-intro` | Start directly at the title screen |
| `run --game original`, `run --game mod2026` | Play that game without the question at the start |
| `run --mod-data <dir>` | The directory of the mod's data instead of `<data directory>-MOD2026` |
| `run --lowres`, `teamed --lowres` | With Mod 2026 data: show the original 320x240 frame instead of the 2x display |
| `run --hires-fonts`, `teamed --hires-fonts` | With Mod 2026 data: draw the 2x display's text with the smoothed 2x fonts instead of the original fonts doubled |
| `show-pic <name>` | Show a single picture, e.g. `47.CP` |
| `render-music <out.wav>` | Render the title music to a WAV file |

The game is played with the mouse like the original: left click selects, right click confirms
or leaves a screen. Names are typed on the keyboard. Any key skips the intro. Closing the
window ends the program.

**Save games** are written into the data directory (or a subdirectory picked in the game's file
dialog) as `<NAME>.MAN`, in the DOS game's format: saves of the DOS version load in the port and
the other way round. At every month end the game also writes `AUTOSAVE.MAN`; the high scores
are kept in the `HIGH.*` files.

### Team editor

The team editor `TEAMED.EXE` is ported too:

```sh
./target/release/bmp --data ~/games/BMP teamed
```

It edits `MANA.DAT` in the data directory like the original. You can change club names,
league placement, last season's table (rank, points, goals), player names, the club crests
(paint them or import an IFF/ILBM picture) and the names and strengths of the foreign UEFA
clubs. "PROGRAMM-ENDE" followed by "MACH MAL !" saves, and the next `bmp run` uses the edited
data. The editor writes into the data directory, so keep a backup of `MANA.DAT` and `PIC/`.

### Mod 2026 by hand

The [choice at the start](#original-or-mod-2026) writes the mod's data by itself. The
generator can also be run by hand. It reads the original data directory and writes a new one:

```sh
./target/release/bmp mod2026 build --from ~/games/BMP --out ~/games/BMP-2026
./target/release/bmp --data ~/games/BMP-2026 run
```

`--out` must not exist yet or be an empty directory, and must not lie inside `--from`. The
mod directory is a complete copy of the data with the new clubs in `MANA.DAT`, the new crests
in `PIC/` and the marker file `MOD2026.DAT`, which switches the mod behaviour on; without it
the program plays the original game. The team editor works on the mod data too
(`--data ~/games/BMP-2026 teamed`).

In a window the mod data are shown in the 2x display (640x480, shown at 1.5 times). `--lowres`
shows the original 320x240 frame instead; `--hires-fonts` draws the text with the smoothed 2x
fonts instead of the original fonts doubled.

The stadium and training camp pictures can be shown finer in the 2x display. They are the
original game's artwork, so their 2x versions are not part of this repository; a tool makes
them on your machine from your own data, with a free neural scaler that runs locally (setup
and details at the top of the file):

```sh
python3 tools/upscale-pictures.py --data ~/games/BMP-MOD2026
```

It writes a directory `PIC2X` into the mod data; delete it to get the doubled pictures back.

Save games of the original data and of Mod 2026 have different leagues and do not fit each
other: each is refused by the other's data with the box "Spielstand passt nicht zu diesen
Spieldaten !". This includes the shipped saves that the generator copies into the mod
directory. The mod's clubs and crests are built into the program, so a directory written by
hand must be generated again into a new, empty directory after updating the source; the
directory of the choice at the start is rewritten by itself.

### Troubleshooting

| Message or symptom | Cause and remedy |
|---|---|
| `rust-lld: error: unable to find library -lSDL2` (or `cannot find -lSDL2`) when building | The SDL2 development libraries are missing: install them with the command for your distribution under [Linux](#linux). |
| ``error[E0658]: `let` expressions in this position are unstable`` or ``use of unstable library feature `slice_as_chunks` `` when building | Rust is older than 1.88: run `rustup update`. |
| ``error: linker `cc` not found`` when building | No C toolchain: install `build-essential`, `gcc` or `base-devel` (see [Linux](#linux)). |
| `no game data directory: pass --data <dir> or set BMP_DATA` | Neither `--data` nor `BMP_DATA` was given. |
| `FONT-Error: I/O error: No such file or directory (os error 2)` | The data directory has no `BMMAIN.EXE`: `--data` points to the wrong directory, or the file names are lower case (see [The original game data](#the-original-game-data)). |
| `.../MANA.DAT: No such file or directory (os error 2)` when a game starts | `MANA.DAT` is missing or lower case. |
| The game shows `DISK-Error` and quits | A picture, sound or goal scene is missing: check `PIC/`, `SOUND/` and `TORE/`. The game writes the running game to `ERROR.MAN` first. |
| `no audio output (...); sound runs silently` | SDL found no audio device; the game runs without sound. Check the system's sound output (PulseAudio or PipeWire), or start with `run --nosound`. |
| `GRAFIK-Error: No available video device` | SDL could not open a window: start the game from a graphical session. |
| `LINK : fatal error LNK1181: cannot open input file 'SDL2.lib'` when building on Windows | The linker does not find SDL2: set `RUSTFLAGS` as described under [Windows](#windows). |
| Windows reports that `SDL2.dll` was not found when the game starts | Copy `SDL2.dll` next to `bmp.exe`. |
| `ld: library 'SDL2' not found` when building on macOS | Set `LIBRARY_PATH` as described under [macOS](#macos). |
| A save game is refused with "Spielstand passt nicht zu diesen Spieldaten !" | It belongs to the other data set (original or Mod 2026, see [Original or Mod 2026](#original-or-mod-2026)). |

## How it was made

1. **Reverse engineering.** The original executables (`BMINTRO.EXE`, `BMMAIN.EXE`, unpacked from
   EXEPACK) were analysed in Ghidra. Every subsystem has a written specification in
   [`docs/re/logic/`](docs/re/logic) with pseudo-code, data tables and the order of the random
   draws; file formats are documented in [`docs/re/`](docs/re).
2. **Faithful port.** The Rust code follows the specifications function by function. Every
   ported function names its origin (`Origin: BMMAIN.EXE seg:off`), including the original's
   bugs and quirks where they change what the player sees.
3. **Verification.** `tools/visual-check.sh` replays scripted mouse and keyboard input on the port
   (headless, on a virtual clock) and on the original in DOSBox, and compares every screenshot
   pixel by pixel (`bmp compare`, tolerance in [`docs/re/TOLERANCES.md`](docs/re/TOLERANCES.md)).
   Random content is compared by recovering the original run's random seed. Logic is covered by
   more than 550 unit tests, many of them against the shipped save games.

## Project layout

| Path | Content |
|---|---|
| `crates/bmp-formats` | Parsers for `.VGA`, `.CP`, `.PAL`, `TORE/*`, `MANA.DAT`, `*.MAN`, `.CMF`, `.VOC`, fonts, EXEPACK |
| `crates/bmp-game` | The game logic reconstructed from `BMMAIN.EXE` |
| `crates/bmp-sound` | OPL2 emulation, the Creative FM driver, music and voice playback |
| `crates/bmp` | The executable: VGA/mouse library, host (SDL2 or scripted headless), all screens |
| `docs/re/` | Reverse-engineering notes, function and memory maps, subsystem specifications |
| `docs/mod2026/` | Mod 2026: requirements (`PRD.md`), every change against the original (`CHANGES.md`), its data and crests |
| `tests/visual/` | Scripted scenarios for the visual comparison with the original |
| `tests/mod2026/` | Scripted runs of Mod 2026 and their golden frames |
| `tools/` | `check.sh` (fmt, clippy, tests), `visual-check.sh`, DOSBox capture and Ghidra helpers, `prepare-public.sh` ([public copy](docs/PUBLIC.md)) |

## Legal

This repository contains no code, sounds or data files of the original game; the port loads
them from your own copy at runtime. The screenshots in `docs/screenshots/` show the original
artwork as rendered by the port. Mod 2026 names real clubs, players and competitions and
shows club crests for illustration only; they belong to their owners. Bundesliga Manager Professional is © 1991–1992 Software 2000; all
trademarks belong to their owners. The port's own code is released under the
[MIT licence](LICENSE).
