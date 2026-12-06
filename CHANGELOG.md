# Changelog

What's new in each version of chess-rs, written for the people who use it. Each section
becomes that version's release notes on GitHub. Versions follow
[Semantic Versioning](https://semver.org).

Add changes under **Unreleased** as you make them; `mise run version -- <version>` turns
that section into the new version's.

## Unreleased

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
