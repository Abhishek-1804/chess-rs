# chess-rs

**Chess on your own computer, with the features you'd expect from a chess website.**
Download one app and you can play bots of any strength, review your games with an engine,
look at positions, and play friends online with a short code. There's no account, browser, server or ads,
and nothing leaves your computer except the moves of an online game.

That's the goal of this project: a local download of chess with all the important features.
See [What's there and what's next](#whats-there-and-whats-next) for how close it is.

> **Note:** this project is entirely vibecoded. It was built end-to-end by an
> AI coding agent (Claude) from a few lines of instructions, with no hand-written
> code. It is backed by a large test suite (below), but read it with that in mind.

## Download

### Quick install

One line installs (or updates) chess-rs and `chess-cli` for you only, without admin rights.

**Linux and macOS**, in a terminal:

```sh
curl -fsSL https://raw.githubusercontent.com/Abhishek-1804/chess-rs/main/install.sh | sh
```

**Windows**, in PowerShell:

```powershell
irm https://raw.githubusercontent.com/Abhishek-1804/chess-rs/main/install.ps1 | iex
```

It downloads the right file from the latest release and checks it against the release's
published checksums before installing anything. Where it goes:

- **Linux**: `chess-rs` and `chess-cli` in `~/.local/bin`, plus an app-launcher entry.
- **macOS**: `chess-rs.app` in Applications, `chess-cli` in `~/.local/bin`.
- **Windows**: `%LOCALAPPDATA%\Programs\chess-rs`, a Start-menu entry, and `chess-cli` on your PATH.

This works from version 0.2.0 on. To read the script first, open the link in a browser.

### Or download it yourself

Get the file for your system from the **[latest release](https://github.com/Abhishek-1804/chess-rs/releases/latest)**:

| System | File | How to start |
|---|---|---|
| **Windows** 10/11 (64-bit) | `chess-rs-<version>-windows-x86_64.zip` | Unzip, double-click `chess-rs.exe` |
| **macOS** 11+ (Apple Silicon and Intel) | `chess-rs-<version>-macos-universal.dmg` | Open, drag **chess-rs** to Applications |
| **Linux** (x86-64 or ARM64) | `chess-rs-<version>-linux-<arch>.tar.gz` | Unpack, run `./chess-rs`, or `./install.sh` to add it to your app launcher |

**The first time you open it**, Windows and macOS warn you because the app isn't signed
by a paid developer certificate:

- **Windows**: "Windows protected your PC". Click **More info**, then **Run anyway**.
- **macOS**: "Apple could not verify chess-rs". Open **System Settings → Privacy & Security**,
  scroll down and click **Open Anyway**.

Each download also includes `chess-cli`, the command-line tool (see [below](#command-line-tool-chess-cli)),
and `THIRD-PARTY-LICENSES.txt`, the open-source libraries built into chess-rs and their licences.

### Checking a download

Every release lists each file's checksum in `SHA256SUMS` (the quick installers check it for you)
and has a signed build attestation, which proves a file was built by this project's release
workflow on GitHub from the published source. With the [GitHub CLI](https://cli.github.com):

```sh
gh attestation verify chess-rs-0.2.0-linux-x86_64.tar.gz --repo Abhishek-1804/chess-rs
```

To report a security problem, see [SECURITY.md](SECURITY.md).

### Updates

When a new version is out, a notice at the top of the window says so, with a **Download**
button that opens its download page. Install it the same way as the first time (your games stay
where they are). The app never downloads or installs anything by itself.

To know, the app asks GitHub for the latest version number once each time it starts. That is the
only internet request it makes apart from online play, and nothing is stored. To turn it off,
start it with `--no-update-check`, or set the environment variable `CHESS_RS_NO_UPDATE_CHECK=1`.

### Where your games are kept

Every game is saved automatically as a small text file (PGN, a few KB each). Apart from those,
chess-rs keeps only your preferences (board options, colours and clock), in a small `settings.json` next to
the games folder:

| System | Saved games |
|---|---|
| Linux | `~/.local/share/chess-rs/games` |
| macOS | `~/Library/Application Support/chess-rs/games` |
| Windows | `%APPDATA%\chess-rs\data\games` |

To keep them somewhere else (for example on a USB stick), set the environment variable
`CHESS_RS_DATA_DIR` to that folder; the app then uses `<folder>/games`.

### Uninstalling

Open **About chess-rs** at the bottom of the Play tab's side panel and click **Uninstall
chess-rs…**. The app lists exactly what it will delete, then removes it: the app itself,
`chess-cli`, the app-menu or Start-menu entry, your saved games and your settings. Tick
*Keep my saved games* to keep them. Only files chess-rs put there are deleted; folders go only
if nothing else is in them. `chess-cli uninstall` does the same from a terminal (it only lists
what would go until you add `--yes`). On Windows, the quick install's PATH entry stays; it does
nothing once the folder is gone.

## What's there and what's next

| | Feature | Status |
|---|---|---|
| ♟ | Play against a bot, about 1300 to 3000 Elo | ✅ |
| 👀 | Watch the bot play itself | ✅ |
| 👥 | Two players on one computer | ✅ |
| 🌐 | Play a friend online with a short code (no account) | ✅ |
| 🔍 | Game Review: accuracy, move ratings (Brilliant … Blunder), eval graph, better moves | ✅ |
| 💾 | Every game saved automatically, in the standard PGN format | ✅ |
| 💡 | Hints, undo, flip board, load a position (FEN), copy FEN/PGN | ✅ |
| 🏹 | Draw arrows and circles on the board (right-click) | ✅ |
| 📖 | Opening names (about 3,800 openings) | ✅ |
| 🔊 | Move, capture, check and game-end sounds | ✅ |
| ⌨️ | Command-line tool for scripts and AI agents: play, check every rule, review, analyse, JSON output | ✅ |
| 🔌 | Standard engine protocol (UCI), so other chess programs can use the engine | ✅ |
| 🔔 | A notice when a new version is out, with a link to download it | ✅ |
| 📦 | Downloads for Windows, macOS and Linux | ✅ |
| ⏱ | Clocks: Blitz and Rapid buttons (3+2, 5 min, 10 min, …) or a custom one, also online | ✅ |
| ⏩ | Pre-moves | ✅ |
| ⚙️ | Remembered board options: hide the evaluation bar, always promote to a queen | ✅ |
| 🗑 | Uninstall button | ✅ |
| 🐣 | Easier bots for beginners (below 1300) | Planned |
| 🔁 | Rematch after an online game | Planned |
| ⏯ | Continue an unfinished game after closing the app | ✅ |
| 🎨 | Board colours: wood, green, blue, grey | ✅ |
| 🧩 | Piece sets | Planned |
| 🧪 | Free analysis board with a live evaluation bar | Planned |

## Playing

The app opens on **Home**: one big link each to play the bot, play a friend online, play two
players on one computer, watch the bot, review a game or open your saved games, plus
**Continue your game** when one is in progress, or when you closed the app before finishing the
last one. Start-up options such as `--mode` open the
board directly.

The board sits between two player bars: each shows who plays that side (with the bot's
estimated rating), the pieces they have captured, their material lead, and whose turn it is.
The side panel holds the move list, the game controls and the setup for the next game; when a
game ends, a card offers **Play again** or **Review game**.

- **Move**: click a piece, then click a destination, or drag and drop. Legal moves show as dots and capture targets as rings.
  Moves slide into place (turn this off with *Animate moves*).
- **Promotion**: a picker lets you choose queen, rook, bishop or knight. Turn on *Always
  promote to a queen* (under *Board options*) to skip it.
- **Pre-moves**: on the opponent's turn, make your next move anyway. It shows in red and is
  played the moment it's your turn, if it's legal then (a pawn reaching the last rank becomes a
  queen). Right-click the board or press Esc to cancel it; turn pre-moves off under *Board options*.
- **Clocks**: under *Set up a game*, pick a time control: Blitz (3 min, 3 | 2, 5 min, 5 | 3),
  Rapid (10 min, 10 | 5, 15 | 10, 30 min), Off, or Custom (up to 180 minutes and 60 seconds per
  move). "3 | 2" means 3 minutes each plus 2 seconds after every move. The clocks start once both
  sides have moved; whoever runs out of time loses, unless the other side has too little
  material to ever checkmate (then it's a draw). The bot thinks within its time too. Online, the
  host's choice applies to both players.
- **Evaluation bar**: the bar beside the board shows who is better according to the bot's
  latest search. Turn it off under *Board options* if you'd rather not know while playing.
  Board options and the clock are remembered for next time.
- **Mark up the board**: right-click a square to circle it, or right-drag to draw an arrow.
  They are green; hold Shift for red, Alt for blue, or both for yellow. Drawing the same one
  again removes it. A left click on the board, or the next move, clears them.
- **Opening name**: the side panel names the opening being played (e.g. *C65 · Ruy Lopez:
  Berlin Defense*). It is matched by position, so transpositions are named too.
- **Modes** (buttons at the top of the side panel): Human vs Bot, Bot vs Bot (watch it play
  itself; each game opens with a random line from a built-in opening book, so games differ),
  Human vs Human, and Online.
- **Bot strength**: the *depth* slider (1–40) sets how far ahead the bot looks. The estimated
  Elo for the chosen depth shows under the slider. Depth 10–14 replies almost instantly; above
  about 20, use **Move now** to cut a long think short. *Engine details* shows the bot's search
  and a *threads* slider (all CPU cores by default).
- **While the bot thinks**, the side panel shows how many positions it has searched, and how fast.
- **Board colours**: Wood, Green, Blue or Grey, under *Board options*.
- **Saved games**: the *Games* tab shows every game with its final position. **Continue** carries on
  with one you left unfinished (same side, strength and time on the clocks); **Review** analyses it.
- **Other controls**: Undo, Hint (shows a blue arrow; **Show hint** cuts a long think short), Flip board, Resign, move list with history review,
  Copy FEN/PGN, Load FEN.

| Shortcut | Action |
|---|---|
| Ctrl+Z | Undo |
| Ctrl+N | New game |
| H | Hint |
| F | Flip board |
| Space | Bot: move now |
| ← / → / Home / End | Review game history |
| Esc | Deselect / cancel promotion / cancel the pre-move |

### How strong is the bot?

Estimated Elo per depth, measured by playing the engine against Stockfish 19 at calibrated
strength levels (`UCI_Elo`, anchored to the CCRL 40/4 rating list). Each depth played 108
games from 27 balanced openings, each with both colours; the standard error is about ±35.
(`elo:calibrate` now draws its openings from the full opening book.)

| Depth | Elo | | Depth | Elo |
|---|---|---|---|---|
| 1 | 1301 | | 7 | 2235 |
| 2 | 1451 | | 8 | 2410 |
| 3 | 1551 | | 9 | 2529 |
| 4 | 1660 | | 10 | 2580 |
| 5 | 1797 | | 11 | 2706 |
| 6 | 1985 | | 12 | 2761 |

Beyond depth 12 (the default) the numbers are extrapolated, with each extra ply worth a little
less than the one before: about 2870 at depth 14, 2940 at 16, 3005 at 19 and 3070 at 40.

CCRL is an engine rating scale, so treat these as a rough guide to human ratings. The
measurements used one search thread; the app's default of all cores is a little stronger at the
same depth. `mise run elo` lists every depth, and `mise run elo:calibrate` repeats the
measurement (it needs a Stockfish binary: `--stockfish <PATH>`).


### Playing online

Play someone on another computer, over the internet, with a short code. No account, server
or port forwarding needed.

1. One player clicks the **Online** mode button, chooses a side, and clicks **Host game**. The app
   shows a code such as `K7QM-X2PA`. Send it to your opponent.
2. The other player clicks **Online** too, types the code under **Join a game** (case and
   dashes don't matter), and clicks **Join**.
3. Both apps connect and the game starts, usually within a few seconds. The host's chosen side
   decides the colours; Black sees the board from their side.

During the game you can **Offer draw** (the opponent accepts or declines), **Resign**, or
**Leave**. There are no take-backs or hints. Online games are saved like any other, so you can
review them afterwards.

You can also play from a terminal, against the app or another terminal:
`chess-rs online host` prints a code (`--color white|black|random`, `--fen <FEN>`), and
`chess-rs online join K7QM-X2PA` joins. Type moves (`e4`, `Nf3`, `O-O`, `e7e8q`) or `draw`,
`decline`, `resign`, `board`, `quit`.

**How it works:** the two apps connect peer to peer with [iroh](https://www.iroh.computer)
(QUIC with hole-punching), falling back to a free public relay when a direct connection isn't
possible. There is no chess-rs server: the host's network identity (an ed25519 key) is derived
from the code, so the code alone is enough for the joiner to look the host up through n0's
public address-lookup service. The traffic is end-to-end encrypted. Anyone who knows a code
can join that game until it starts, so share it only with your opponent; a game that has
started turns away everyone else.

### Saved games

Every game is saved as a standard PGN file (see [Where your games are kept](#where-your-games-are-kept)).
The file is rewritten after every move, so nothing is lost if the app closes mid-game, and it
opens in any chess program. The **Games** tab lists them newest first, with result, length and
review accuracy, plus **Review** and **Delete** buttons. You can also paste any PGN there to review it.

### Game Review (like chess.com)

Open **Game Review** (from the Play tab's *Game review* button, or **Review** in the Games
tab). The engine analyses every position and shows:

- the **opening** the game followed;
- an **accuracy** score per player: each move's accuracy comes from a published formula on how
  much it lowered the player's winning chances, and the game score weighs the moves that decided
  the game more than quiet ones (the average of that weighted mean and the harmonic mean), so a
  game lost to one blunder doesn't score 90%;
- a rating for every move: **Brilliant** (a sound piece sacrifice), **Great** (the only good
  move), **Best**, **Excellent**, **Good**, **Inaccuracy**, **Mistake**, **Miss** (failing to
  punish an opponent's error), **Blunder** and **Forced**. These use chess.com's
  expected-points bands, and each has a symbol (!!, !, ?!, ?, ??) as well as a colour;
- an **evaluation graph**: hover for details, and click or drag to jump to any move;
- for each move, an explanation ("g4 is a blunder"), the change in evaluation, and the better
  move with its line (green arrow). The blue arrow is the engine's best move in the position shown.

Reviews are saved into the game's PGN file as standard `[%eval]` comments and move annotations,
so reopening a reviewed game is instant and other chess tools can read them.

### Start-up options

`chess-rs --help` lists them all. For example:

```sh
chess-rs --depth 18 --color black
chess-rs --fen "8/8/8/4k3/8/8/4P3/4K3 w - - 0 1"
chess-rs --mode bot-vs-bot
chess-rs --clock 5+3            # play with a clock (minutes + seconds per move); --clock off for none
chess-rs --elo                  # estimated Elo of every depth
chess-rs --no-update-check      # don't check for a newer version
chess-rs --version
```



## Command-line tool (`chess-cli`)

The window is for people; `chess-cli` is for scripts and AI agents. Everything the app does can be
driven and checked from the terminal: playing moves, every rule of the game, the bot, hints, Game
Review, analysis, opening names and the saved games. It uses standard chess formats (PGN for
games, FEN for positions), so it works with games from any chess site. `chess-cli` comes with
every download; run `chess-cli help` for the full reference.

Add `--json` to any command for machine-readable output: one JSON document on stdout. On failure
it prints `{"error": "..."}` and exits with status 1.

### Playing and the rules: `state`, `moves`, `bot`, `hint`

A game is a starting position (`--fen`, or `--pgn` for a game file; default: the normal start)
plus the moves played (`--moves "e4 e5 Nf3"`, in SAN or coordinates like `e2e4`).

```sh
chess-cli state --moves "e4 e5 Nf3 Nc6 Bb5 Nf6"     # position, whose turn, check, result, opening, legal moves
chess-cli moves --moves "e4 d5" --json              # legal moves with details (capture, check, mate, castling, ...)
chess-cli bot --moves "e4" --elo 1600               # the bot's reply, as in the app, and the game after it
chess-cli hint --moves "e4 e5" --depth 8            # what the Hint button would suggest
```

`state` reports how the game stands, including every way it can end: checkmate, stalemate,
threefold repetition, the fifty-move rule and insufficient material. An illegal move stops with
an error naming it (`move 3 (Ke3): illegal move`). The bot's strength is `--depth` (1 to 40) or
`--elo`, which picks the matching depth. With `--threads 1` the bot's answer is the same every time.

### Clocks: `time-controls` and `bot --clock`

```sh
chess-cli time-controls --json                           # the app's Blitz and Rapid presets, and the custom limits
chess-cli bot --moves "e4 e5" --clock 3+2 --time-left 40  # the bot's move with 40 s left on a 3+2 clock
```

With `--clock`, the bot keeps to the same share of its time as in the app; `--json` adds
`time_budget_ms`, `time_ms` and `reached_depth`. Saved games record the clock in the standard
`TimeControl` tag, and a game lost on time reports the result `timeout` (or
`timeout_vs_insufficient_material` when it's a draw).

### Uninstalling: `uninstall`

```sh
chess-cli uninstall                  # list what would be deleted (nothing is touched)
chess-cli uninstall --yes            # delete it: chess-rs, chess-cli, menu entry, games, settings
chess-cli uninstall --keep-games --yes
```

### Saved games: `games`

```sh
chess-cli games list                 # every saved game, newest first, numbered (--json marks unfinished ones)
chess-cli games show 1               # game 1 as PGN (--json adds its full state)
chess-cli games delete 1 --yes       # delete it (--yes is required)
```

`--games-dir <DIR>` points at another folder; by default it is the app's own games folder.

### Engine: `version`, `elo` and `uci`

`chess-cli version` shows the version; with `--check` it also asks GitHub whether a newer one is
out (`--json` gives `update_available`, `latest` and `url`). `chess-cli elo` lists the estimated rating of every bot depth. `chess-cli uci` speaks the
Universal Chess Interface, the standard protocol between chess programs and engines, so any
UCI-capable chess program can use the chess-rs engine (options: Hash, Threads).

The examples below use the developer shortcuts (`mise run review -- ...` is `chess-cli review ...`,
`mise run analyze -- ...` is `chess-cli search ...`, `mise run cli -- ...` is `chess-cli ...`).

> With mise, file paths are relative to the project folder (where mise runs tasks); use
> absolute paths for files elsewhere.

### `review`: Game Review for any PGN

```sh
mise run review -- my_game.pgn                      # every game in the file
mise run review -- export.pgn --game 3              # just the 3rd game
mise run review -- game.pgn --depth 18              # deeper (slower, more precise)
mise run review -- game.pgn --format pgn > annotated.pgn
mise run review -- games/*.pgn --depth 10          # every game you've played (from the games folder)
```

This gives the same review as the app: accuracy per player, a rating for every move, and the
better move (with the engine's line) for every inaccuracy, mistake, miss and blunder. Example
(Morphy's Opera Game, abridged):

```
Game 2/2: Paul Morphy vs Duke Karl / Count Isouard (1-0)  Paris FRA 1858.??.??
Opening: C41 Philidor Defense
Reviewed at depth 12, 33 plies

                     White   Black
Accuracy              96.2    85.9
Brilliant (!!)           2       0
Great (!)                5       0
...
Moves (evaluation after the move, from White's side):
    1. e4       Best *           +0.30
  4... Bxf3     Inaccuracy ?!    +1.10   better: Nc6  (Nc6 exd6 Qxd6 Qxd6 Bxd6 Be3)
   10. Nxb5     Brilliant !!     +1.19
 11... Nbd7     Mistake ?        +3.12   better: Kd8  (Kd8 Bxf6 gxf6 Qd5+ Kc8 Ba6+)
   13. Rxd7     Brilliant !!     +5.99
   17. Rd8#     Great !           mate
```

| Option | Meaning | Default |
|---|---|---|
| `<FILE.pgn>...` or `-` | One or more PGN files (each may hold many games), or `-` for stdin | required |
| `--depth <N>` | Analysis depth in plies (higher = slower, more accurate) | 14 |
| `--game <N>` | Only review game N of a multi-game file (counting from 1) | all games |
| `--format text\|pgn` | `text`: the report above. `pgn`: the game with the review embedded | text |
| `--out <FILE>` | Also write the annotated PGN to a file | none |
| `--threads <N>` | Search threads (at most 256). `1` gives exactly reproducible results | all cores |
| `--hash <MB>` | Transposition table size | 256 |

The annotated PGN stores the review in standard form: `[%eval]` comments after every move,
move-quality symbols (`$4` = `??`, `$2` = `?`, `$6` = `?!`, `$1` = `!`, `$3` = `!!`), and
`WhiteAccuracy`/`BlackAccuracy` tags. Most chess programs can import it.

Getting your games:

- **chess.com**: open a game, then *Share*, *PGN*, *Download*.
- **Other sites**: look for *Export* or *Download PGN* on a finished game.
- **chess-rs**: every game is already in your games folder.

The report goes to stdout and progress to stderr, so `> report.txt` saves just the report.
The command exits with code 1 (and a clear message) if a file can't be read or a move in the PGN is
illegal, naming the bad move.

### `search`: analyse a position

```sh
mise run analyze -- --fen "r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3" --depth 20
mise run analyze -- --pgn game.pgn --depth 18      # the position at the end of the game
```

This prints each completed depth: score (`cp` = centipawns, from the side to move's perspective;
`mate N`), nodes, speed, time and the best line in SAN, then `bestmove`. Options: `--fen`,
`--pgn <FILE>` (with `--game N`), `--depth` (default 12), `--threads`, `--hash`. For debugging,
`--no-pruning` (or `--no-nmp`, `--no-rfp`, `--no-futility`, `--no-lmp`, `--no-lmr`) turns off
the corresponding search shortcuts.

### `mate`: forced-mate solver

```sh
mise run cli -- mate 2 --fen "r2qkb1r/pp2nppp/3p4/2pNN1B1/2BnP3/3P4/PPP2PPP/R2bK2R w KQkq - 1 1"
# mate in 2: Nf6+ (0.00s)
```

This is an exhaustive search with no pruning, so the answer is a proof: it finds the shortest
forced mate up to N moves, or reports `no forced mate in N`. It is useful for checking puzzles. The
cost grows quickly; up to about 4 moves is fast.

### `perft` and `bench`: engine checks

```sh
mise run perft -- 6                    # nodes 119060324 (the standard start-position count)
mise run perft -- 4 --fen "<FEN>" --divide
mise run bench -- --depth 14 --threads 8
```

`perft` counts every legal move sequence to a depth and compares against published numbers,
which makes it the standard test of a move generator. `--divide` breaks the count down by first
move, for tracking down a bug. `bench` measures search speed on 8 fixed positions.

---

## For developers

### Build from source

The only thing you need installed is **[mise](https://mise.jdx.dev)**. mise downloads
the pinned Rust toolchain and runs every task for you.

```sh
git clone https://github.com/Abhishek-1804/chess-rs && cd chess-rs
mise trust          # allow this project's mise.toml
mise run setup      # first time only: installs Rust + builds (a few minutes)
mise run play       # play!
```

When run through mise, the app keeps `games/` in the project folder
(`mise.toml` sets `CHESS_RS_DATA_DIR`), so development data stays out of your user folders.

On Intel/AMD, local builds are tuned for your own CPU (`target-cpu=native` in
`.cargo/config.toml`), so `target/release/chess-rs` may not run on another computer. Share the release downloads instead.

### Tasks

| Task | What it does |
|---|---|
| `mise run play` | Launch the game |
| `mise run watch` | Bot vs bot |
| `mise run online -- host` / `mise run online -- join <CODE>` | Play online from the terminal |
| `mise run elo` | Estimated Elo of every depth |
| `mise run elo:calibrate -- --stockfish <PATH>` | Re-measure Elo per depth against Stockfish (about an hour on 16 cores) |
| `mise run test` | Full test suite: engine, published suites, headless GUI end-to-end |
| `mise run test:engine` | Engine tests only |
| `mise run test:gui` | GUI tests; screenshots land in `target/tmp/ui-screenshots/` |
| `mise run test:deep` | Deep perft validation (tens of billions of nodes) |
| `mise run test:online` | A full game between two players over the real internet (needs network access) |
| `mise run ci` | Format check + clippy (warnings are errors) + tests + dependency checks |
| `mise run deny` | Check the libraries for known security problems, licences and sources |
| `mise run licenses` | Rewrite `THIRD-PARTY-LICENSES.txt` after changing dependencies |
| `mise run dist` | Build the portable download for this computer into `dist/` |
| `mise run version -- 0.2.0` | Set the project's version (semver) |
| `mise run changelog` | Preview the release notes for the next release |
| `mise run review -- game.pgn` | Review PGN games in the terminal |
| `mise run cli -- help` | Any `chess-cli` command |
| `mise run perft -- 6` | Count legal move-tree leaves (`--fen`, `--divide`) |
| `mise run bench -- --depth 14` | Search speed benchmark (`--threads N`) |
| `mise run analyze -- --fen "<FEN>" --depth 20` | Analyse a position in the terminal |
| `mise run lint` / `mise run fmt` | Clippy / rustfmt |
| `mise run games:generate` | Bot-vs-bot games into your library (`--games N --depth D`) |
| `mise run games:list` / `mise run games:clear` | List / delete saved games |

### Making a release

GitHub Actions does the building ([`.github/workflows/`](.github/workflows)):

- **CI** runs on every push and pull request: format check, clippy, the full test suite on Linux,
  and a compile check on Windows and macOS.
- **Dependencies** runs on every push and once a week: known security problems in the libraries
  chess-rs uses ([`cargo-deny`](deny.toml)), their licences, and that
  [`THIRD-PARTY-LICENSES.txt`](THIRD-PARTY-LICENSES.txt) is up to date. After changing
  dependencies, `mise run licenses` rewrites it.
- **Release** builds Linux (x86-64, ARM64), Windows and a universal macOS app. Builds use a
  portable CPU baseline (`x86-64-v2`) instead of `native`, about 7% slower but they run on any 64-bit PC.

To ship a version:

1. **Try the packages.** `mise run dist` builds the one for your computer. For all platforms,
   run the *Release* workflow by hand (Actions → Release → Run workflow): it builds everything
   and keeps the packages as downloadable workflow artifacts, without creating a release.
2. **Write the notes.** What's new goes in [`CHANGELOG.md`](CHANGELOG.md) under *Unreleased*,
   written for the people who use the app (add to it as you make changes). `mise run changelog`
   shows what the release notes will say.
3. **Tag.** Run `mise run version -- <new version>` (see [Version numbers](#version-numbers)): it
   sets the version and turns *Unreleased* into that version's section. Commit, then
   `git tag v<version>` and push the tag. The workflow refuses a tag that isn't a semver version,
   doesn't match `Cargo.toml` or has no notes in `CHANGELOG.md`.
4. **Publish.** The workflow creates a **draft** release with the downloads, `SHA256SUMS`, a
   signed build attestation for every file, and the notes from `CHANGELOG.md`.
   Open it on GitHub, read it over, and click *Publish release*.

### Version numbers

chess-rs follows [Semantic Versioning](https://semver.org): versions are `MAJOR.MINOR.PATCH`,
and tags are the version with a `v` in front (`v0.1.0`).

| Change | Bump | Example |
|---|---|---|
| Bug fixes only; nothing anyone relies on changes | PATCH | 0.1.0 → 0.1.1 |
| New features; everything that worked still works the same way | MINOR | 0.1.1 → 0.2.0 |
| Something people or scripts rely on changes or goes away | MAJOR | 0.2.0 → 1.0.0 |

"Something people or scripts rely on" means: `chess-cli` commands, options and their JSON
output, the saved-game files and folders, `chess-rs` start-up options, and the UCI protocol.
Agents depend on `chess-cli`, so removing or renaming a JSON field is a MAJOR change; adding a
field is MINOR.

While the version starts with `0.`, the project is still settling: a change that breaks
something bumps MINOR (0.1.0 → 0.2.0) rather than MAJOR, as semver allows. 1.0.0 marks the point
where the rules above apply strictly.

Test versions get a pre-release suffix: `0.2.0-rc.1`, `0.2.0-rc.2`, then `0.2.0`. Their tags
(`v0.2.0-rc.1`) become GitHub *pre-releases*: available to download, but the app's update
notice ignores them, so only people who go looking get them. `mise run version -- <version>`
sets the version and refuses anything that isn't valid semver or isn't higher than the current one.

### How it works

Two crates in one Cargo workspace:

- **`crates/engine`** (`chess-engine`): the engine itself, with zero dependencies. It also holds
  the opening names (`data/openings.tsv`, public domain).
- **`crates/gui`** (`chess-rs`): the desktop app, built on [egui/eframe](https://github.com/emilk/egui),
  with online play over [iroh](https://www.iroh.computer) (`src/online.rs`). The command-line
  tool lives here too (`src/bin/chess-cli/`), so it can reach everything the app can, such as
  the saved games.

#### Engine

- **Board**: bitboards plus a mailbox. `Position` is a ~160-byte `Copy` struct, and moves are applied
  copy-make, so there is no unmake bookkeeping to get wrong. The Zobrist hash and piece-square scores
  are updated incrementally.
- **Move generation**: fully legal (pin and check masks), so there is no make/test/unmake.
  - Sliding pieces use magic bitboards. `build.rs` finds the magic numbers and emits every attack
    table as a `static`, so there is no start-up initialisation.
  - Quiescence search uses a const-generic `NOISY` variant of the generator, which compiles the
    quiet-move code out entirely.
- **Search**: alpha-beta minimax (negamax with principal variation search).
  - Iterative deepening with aspiration windows and check extensions.
  - Transposition table cutoffs.
  - Null-move pruning, guarded against zugzwang.
  - Reverse futility, futility and late-move pruning, all disabled near mate scores and in sparse endgames.
  - Late move reductions.
  - Move ordering by MVV-LVA plus SEE, killer moves and history heuristic.
  - Quiescence search with SEE and delta pruning.
- **Parallelism**: Lazy SMP over `std::thread::scope`, sharing a lock-free transposition table.
  - Each slot is two `AtomicU64`s using Hyatt's XOR trick, so threads never lock.
  - The table is allocated with `alloc_zeroed`, so even multi-GB tables appear instantly.
- **Evaluation**: tapered PeSTO piece-square tables, plus pawn structure, mobility, rook files,
  bishop pair and mop-up.
- **Endgame knowledge**:
  - An exact **KPK bitbase**: king + pawn vs king, computed at compile time by retrograde analysis
    over 196,608 positions.
  - Wrong-bishop and rook-pawn fortress detection.
  - Draw scaling for material that can't force a win.
- **Rules**: checkmate, stalemate, threefold repetition, the fifty-move rule, insufficient material,
  en passant (including the horizontal-pin edge case), castling rights, and under-promotion.

#### GUI

- The engine runs on its own thread. The UI sends search jobs over a channel, and each job carries
  its own cancellation flag, so the window never blocks.
- Online play runs on a networking thread of its own. The two apps exchange one line of text per
  event (`MOVE 4 g1f3`, `RESIGN`, `DRAW?`, …; at most 512 bytes), and each app checks every incoming move against
  its own board, so a buggy or modified opponent can't put an illegal move on your board.
- Pieces are original vector art (SVG), rasterised by resvg at the exact display size.

#### Performance (16-thread desktop)

| Metric | Result |
|---|---|
| Perft, start position, depth 7 (3.2 billion leaves) | ~1 s (parallel, bulk-counted) |
| Search, single thread | ~3 M nodes/s |
| Search, 16 threads (Lazy SMP) | ~36–50 M nodes/s |
| Benchmark, 8 positions at depth 14 | 3.5 s on 1 thread, 0.8 s on 16 threads |

The release build uses fat LTO, `codegen-units = 1`, `panic = "abort"` and, on Intel/AMD,
`target-cpu=native` (set in `.cargo/config.toml`).


### Testing

More than 100 tests run in about 10 seconds. Many of them use public reference data from the chess
programming community; see `crates/engine/tests/data/SOURCES.md` for where each file comes from.

| Suite | What it checks |
|---|---|
| Perft | Exact move counts for the 6 chessprogramming.org reference positions, Sedlak's edge cases (en passant discovered checks, castling through check, promotions out of check, …) and the 128-position standard EPD suite. `test:deep` goes to billions of nodes. |
| Forced mates | Published mate-in-1, mate-in-2 and mate-in-3 suites. The engine must find the **exact** mate distance with a PV that really mates. A brute-force solver independently verifies the distances. |
| Draws | The sunfish stalemate and draw suites (130 positions). 3 positions that need specialist endgame theory are tracked explicitly; the test fails if any other position stops drawing. |
| Repetition | Trap positions where the engine must avoid (or seek) a repetition. |
| Tactics | Regression gates on Win At Chess (257/300 at depth 9) and Bratko-Kopec. |
| Soundness | Pruned search must agree with plain alpha-beta on forced mates. Each pruning technique can be switched off, and the engine must still work. |
| Invariants | Incremental hash and evaluation equal a from-scratch recomputation; the evaluation is colour-symmetric; FEN and SAN round-trip; magic lookups match slow reference attacks. |
| Opening book & strength | Every book line is legal and distinct, book moves follow the game and stop when it leaves the book, and Elo estimates never drop as depth rises. |
| Rules | Fool's mate, stalemate, threefold repetition, fifty-move rule, insufficient material, draw by agreement, undo, PGN export. |
| Online | Two players in one process over loopback with the real iroh transport: a game to checkmate, either side hosting, resign, draw offers, leaving, a third player turned away, a wrong code cancelled cleanly, and out-of-order or illegal moves rejected. Codes are case- and dash-insensitive and typos are explained. `test:online` plays the same game through the public internet. |
| PGN | Reads real-world PGN (comments, variations, NAGs, `0-0`, custom FEN starts). Anderssen's *Immortal Game* and Morphy's *Opera Game* must parse and end in checkmate, and writing them back out must be byte-identical. |
| Command line | Every `chess-cli` command run as a real process: each way a game ends, en passant, castling, promotion, check and mate flags, the bot and hints (same answer twice with one thread), Elo-to-depth, saved games (list, show, delete only with `--yes`), a scripted UCI session, valid JSON from every command, and clear errors with exit status 1. |
| Openings | Every line in the opening list is legal, well-known openings get their names, transpositions are named, and the name stays after the game leaves the book. |
| Game Review | the win-% and accuracy formulas, every rating band, Forced/Great/Brilliant/Miss detection, the Opera Game review (Morphy's accuracy beats his opponent's), and reviews surviving a round trip through PGN. |
| GUI end-to-end | The real app driven headlessly (egui_kittest): clicking, dragging, en passant, castling, promotion picker, checkmate, undo, hint, keyboard shortcuts, Move now, the live positions counter, games autosaved and updated on undo/resign,
the Games tab (list, review, delete with confirmation), Game Review (rates fool's mate's `2.g4`
as a blunder, accuracy cards, eval-graph clicks), reviewing pasted PGN, two apps playing each other online (hosting, joining by typed code, moves, draw offers, resigning, leaving, the saved PGN), move animations (clicked moves slide, dropped pieces don't, castling slides king and rook), right-click arrows and circles (colours, toggling, clearing), opening names while playing and in Game Review, move sounds, the update notice (shown, Download opens the release page, hidden by ×), Bot vs Bot opening variety, and every mode being a visible button. It also renders screenshots. |

As a sanity check that the suite catches real bugs, these were injected one at a time; each one made
between 3 and 14 tests fail:

- no en passant
- en passant ignores the horizontal pin
- castling through an attacked square
- queen-only promotions
- a rook capture keeps the castling right
- no repetition detection
- mate scores ignore distance
- pinned pieces move freely

## Licence

MIT, see [LICENSE](LICENSE).
