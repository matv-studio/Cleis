<p align="center">
  <img src="docs/images/banner.png" alt="Cleis: passwords, contacts, calendar and pages, end-to-end encrypted" width="100%">
</p>

<p align="center">
  <a href="https://github.com/matv-studio/Cleis/releases/latest"><b>Download</b></a> ·
  <a href="#features">Features</a> ·
  <a href="#sync-and-teams">Sync and teams</a> ·
  <a href="#security">Security</a> ·
  <a href="#build-from-source">Build from source</a>
</p>

---

**Cleis** keeps your passwords, contacts, calendar and notes in one encrypted vault on your
computer. Everything is sealed on the device before it leaves it: the place where your vault is
synced (OneDrive, Google Drive, your NAS, a folder, GitHub, SFTP) and your team's server only
ever see encrypted files. It is a native app, written in Rust and drawn by the GPU, for Windows
and macOS.

## Features

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/vault.png" alt="The Vault">
      <h3>Vault</h3>
      Passwords, 2FA codes, subscriptions and their renewal dates, with your own columns and
      formulas. Folders, favourites, a yearly or monthly total of what you pay, and a history of
      every change.
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/quick-access.png" alt="Quick Access">
      <h3>Autofill everywhere</h3>
      A shortcut fills the app or the website in front: Cleis finds the matching account (several
      per app if you have them), types or pastes it, and can empty the clipboard right after the
      paste.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/calendar.png" alt="The Calendar">
      <h3>Calendar and tasks</h3>
      Day, week, month and team views, tasks with durations, your Outlook, Microsoft 365 and
      Google calendars beside yours, subscriptions to <code>.ics</code> links, and a private link
      to publish your own.
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/library.png" alt="A Library page">
      <h3>Library</h3>
      Pages with rich blocks: tables with views and relations, columns, equations, bookmarks,
      synced blocks, files and media. Every change is merged between your computers, never
      overwritten.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/contacts.png" alt="Contacts">
      <h3>Contacts</h3>
      Contact types with their own fields, labels, birthdays, duplicates merged, and imports
      from Outlook, Google, Thunderbird or LinkedIn.
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/health.png" alt="Health report">
      <h3>Health</h3>
      Leaked, reused, weak and old passwords in one list, a shared password on one line. Leaks
      are checked with Have I Been Pwned: only the start of a fingerprint leaves your computer.
    </td>
  </tr>
</table>

## Sync and teams

<img src="docs/images/sync.png" alt="Sync & backups" align="right" width="46%">

**Your vault, on all your computers.** Choose where it is kept in step: OneDrive, Google Drive,
a NAS (Synology, QNAP, Nextcloud over WebDAV), a server over SFTP, a GitHub repository, or any
folder. Cleis only sends what changed, keeps dated backups on each computer, and lists every
computer that opens the vault.

**An organization for your team.** Shared spaces, roles, a security policy and an activity
log, served by a small Cleis server you run yourself: on a NAS, a Linux server, in Docker, or
on one of your computers. No server at hand? A shared folder (SharePoint, a Google shared
drive, a NAS share) works too.

<br clear="right">

## Security

- **End-to-end encryption by default.** The vault is sealed with keys derived from your master
  password (Argon2id, AES-256-GCM); shared spaces are end-to-end unless an admin chooses
  otherwise. Servers and sync places hold only encrypted data.
- **No home-made cryptography.** Every primitive comes from audited Rust crates, through one
  crate (`cleis-crypto`) tested against official vectors.
- **Opening Cleis** with the master password, a PIN, Windows Hello or Touch ID, with an optional
  authenticator code, and an offline recovery key.
- **Certificates pinned** for your own servers and NAS, so a changed certificate stops the sync.

<p align="center">
  <img src="docs/images/settings.png" alt="Settings" width="80%">
</p>

## Install

Download the latest version from
[Releases](https://github.com/matv-studio/Cleis/releases/latest):

| System | File |
| --- | --- |
| Windows (x64) | `Cleis-…-windows-x64-setup.exe` (no administrator rights needed) |
| macOS 11 or later, Apple silicon | `Cleis-…-macos-apple-silicon.dmg` |
| macOS 10.15 or later, Intel | `Cleis-…-macos-intel.dmg` |
| Cleis server (Linux, NAS, Docker) | `Cleis-Server-….zip`, see [`deploy/`](deploy/README.md) |

Later versions are offered from inside the app.

## Build from source

Cleis needs the stable Rust toolchain (see `rust-toolchain.toml`).

```sh
cargo test --workspace
cargo run -p cleis-app -- --demo --unlocked            # the app, with fictitious data
cargo run -p cleis-server -- init --data /tmp/cleis --org "Example Studio"
cargo run -p cleis-server -- run --data /tmp/cleis --listen 127.0.0.1:8443
```

| Crate | What it does |
| --- | --- |
| `cleis-app` | The desktop app (Windows, macOS; Linux for development) |
| `cleis-server` | The organization server (Linux, Windows, macOS, Docker) |
| `cleis-core` | The model: items, contacts, calendar, pages, formulas, imports |
| `cleis-crypto` | Key derivation, encryption, signatures, fingerprints |
| `cleis-store` | The vault file (SQLite, every record sealed) and its sync |
| `cleis-net` | The HTTPS client with pinned certificates |
| `cleis-autofill` | Global shortcuts, the window in front, typing and the clipboard |

## Project

Design decisions are in [`docs/DECISIONS.md`](docs/DECISIONS.md), the current state in
[`docs/ETAT.md`](docs/ETAT.md), release notes in [`docs/notes/`](docs/notes). Third-party
licences: [`THIRD_PARTY.md`](THIRD_PARTY.md) (releases carry the full texts). The screenshots
show fictitious data.
