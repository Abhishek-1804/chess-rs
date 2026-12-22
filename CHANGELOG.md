# Changelog

What's new in each version of chess-rs, written for the people who use it. Each section
becomes that version's release notes on GitHub. Versions follow
[Semantic Versioning](https://semver.org).

Add changes under **Unreleased** as you make them; `mise run version -- <version>` turns
that section into the new version's.

## Unreleased

- **Continue unfinished games**: close the app mid-game and pick it up later from Home or the
  Games tab, with the same side, bot strength and time on the clocks.
- **New Games tab**: every game shows its final position, how it ended and when it was played.
- **Easier Game Review**: the explanation of each move and the move list now come first, with the
  totals below.
- **Board colours**: Wood, Green, Blue or Grey, under *Board options*.
- **Show hint** cuts a long hint search short and shows the best move found so far.
- Online games no longer show an evaluation bar (nothing is analysed during them), and Board
  options are there too.

**Fixed:**

- Undo after losing on time gives the time back, instead of losing again at once.
- Finishing a Game Review of a game you were still playing no longer drops the moves played since.
- Captured pieces are right in games that start from your own position.
- Cancelling **Host game** or closing the app while offline no longer hangs for up to 15 seconds.
- PGN files from older programs (Latin-1 letters, byte-order marks) open, and errors in a PGN name
  the right move.
- **Security:** a made-up position with hundreds of possible moves could crash the app, also when
  sent by an online opponent; positions with more than 16 pieces a side are now refused. An online
  opponent also can't fill the memory with an endless message. A library was updated for two
  security advisories.

**For scripts and AI agents:** `chess-cli games list --json` marks `unfinished` games, and those
carry `WhiteClock` and `BlackClock` tags. `games delete` only deletes `.pgn` files. Too large
`--hash`, `--threads` and `--time-left` values, and an empty UCI `setoption`, no longer crash.

## 0.2.0 - 2026-12-06

- **Home screen**: the app opens with one big link each to play the bot, play a friend online,
  play two players, watch the bot, review a game or open your saved games, and a
  **Continue your game** link when one is in progress.
- **Clocks**: one click for Blitz (3 min, 3 | 2, 5 min, 5 | 3) or Rapid (10 min, 10 | 5,
  15 | 10, 30 min), or set your own. Run out of time and you lose (unless the other side can't
  checkmate). The bot plays to its clock too, and online games use the host's clock.
- **Pre-moves**: make your next move while the opponent is thinking; it's played the moment it's
  your turn. Right-click or Esc cancels it.
- **Board options**: hide the evaluation bar while you play, and always promote to a queen
  without the picker. Your choices, and your clock, are remembered next time.
- **Fairer Game Review accuracy**: the moves that decided the game now count for more, so a game
  lost to one blunder no longer scores close to 90%.
- **Uninstall button** (under *About chess-rs*): removes the app, `chess-cli`, the menu entry,
  your saved games (unless you keep them) and settings, after showing exactly what will go.
- A **New game** button next to Undo and Resign.
- **One-line install**: `curl -fsSL https://raw.githubusercontent.com/Abhishek-1804/chess-rs/main/install.sh | sh`
  on Linux and macOS, or `irm https://raw.githubusercontent.com/Abhishek-1804/chess-rs/main/install.ps1 | iex`
  in PowerShell on Windows. Each download is checked against the release's new `SHA256SUMS` file.
  Uninstall also removes what these installers added.
- **Safer downloads**: every release file now has a signed build attestation (check it with
  `gh attestation verify <file> --repo Abhishek-1804/chess-rs`), and each download includes
  `THIRD-PARTY-LICENSES.txt`, the licences of the open-source libraries built into chess-rs.
  Two of those libraries were updated for security fixes. To report a security problem, see
  `SECURITY.md`.

**For scripts and AI agents:** new `chess-cli time-controls` and `chess-cli uninstall` commands,
and `chess-cli bot --clock 3+2 --time-left 40` for the bot's move on a clock. Saved games
record the clock (`TimeControl` tag), and results can now be `timeout`.

## 0.1.0 - 2026-12-06

The first release: chess on your own computer, with no account and no browser.

- **Play the bot** at any strength from about 1300 to 3000 Elo, watch two bots play each
  other, or play a friend on the same computer.
- **Play a friend online** with a short code like `K7QM-X2PA`. There's no account and no
  server of ours, and the connection is encrypted.
- **Game Review**: accuracy for each player, a rating for every move from Brilliant to
  Blunder, an evaluation graph, and the better move for each mistake.
- **Every game is saved** automatically as a standard PGN file you can open in any chess
  program. The Games tab lists, reviews and deletes them; you can also paste in games from
  other sites to review them.
- **A board that feels right**: click or drag, legal-move dots, move sounds, right-click
  arrows and circles, hints, undo, and the opening's name as you play.
- **Updates**: the app tells you when a new version is out.

**For scripts and AI agents:** `chess-cli` comes with every download. It can play moves,
check the rules, ask the bot, review games and manage saved games, with JSON output. It
also speaks UCI, so other chess programs can use the engine.
