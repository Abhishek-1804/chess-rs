# Security

## Reporting a problem

If you find a security problem in chess-rs, please report it privately rather than in a
public issue: open the repository's **Security** tab and click **Report a vulnerability**
([direct link](https://github.com/Abhishek-1804/chess-rs/security/advisories/new)). Only the
maintainer sees the report. Please include what you found, how to reproduce it, and which
version and system you used.

This is a one-person hobby project, so there is no fixed response time, but security reports
come first. Once a fix is released, the report is published as an advisory, crediting you
if you like.

## Supported versions

Fixes go into the next release; only the latest version is supported. The app tells you
when a new version is out.

## What is in scope

The parts that touch the network or your files matter most:

- **Online play**: the connection between two players' apps, and how moves and messages
  from the other side are checked.
- **The update check**: one request to GitHub on start for the latest version number.
- **Saved games and settings**: reading PGN files and `settings.json`.
- **Uninstall**: it must only ever delete files chess-rs put there.
- **The downloads and installers** (`install.sh`, `install.ps1`): every release file has a
  checksum in `SHA256SUMS` and a signed build attestation; check a download with
  `gh attestation verify <file> --repo Abhishek-1804/chess-rs`.

The libraries chess-rs uses are checked for known security problems on every change and
once a week.
