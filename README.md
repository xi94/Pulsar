<p align="center">
  <img src="assets/app-icon-256.png" width="96" alt="Pulsar icon">
</p>
<h1 align="center">Pulsar</h1>

<p align="center">
  One-click account switching for every Riot game.<br>
  Encrypted, local and fast.
</p>
<p align="center">
  <a href="https://github.com/xi94/Pulsar/releases/latest"><b>Download</b></a>
</p>

## Features

- **One-click login:** signs in to the Riot Client for you, from the window or the tray
- **Every Riot game:** League of Legends, Teamfight Tactics, VALORANT, 2XKO and Legends of Runeterra.
  On a Mac, League of Legends and Teamfight Tactics
- **Encrypted:** your accounts are locked behind a master password and stay on your computer
- **Ranks:** see the rank and win rate of your accounts at a glance
- **Your look:** twelve themes in dark and light, themes of your own, banners, patterns and fonts

## Download

Everything is in [the latest release](https://github.com/xi94/Pulsar/releases/latest):

- **Windows 10 and 11:** `Pulsar.exe`, which keeps itself up to date
- **macOS 13.3 or newer:** `Pulsar-<version>-macos.dmg`, for Apple silicon and Intel

macOS may refuse to open Pulsar the first time, because it isn't notarized. Allow it under **System
Settings > Privacy & Security > Open Anyway**.

## Build from source

You need [Rust](https://rustup.rs) 1.100 or newer. Windows also needs the Visual Studio build tools
with **Desktop development with C++**, and macOS the Xcode command line tools.

```sh
git clone https://github.com/xi94/Pulsar.git
cd Pulsar
cargo build --release
```

The program is then in `target/release`. On macOS 13.3 or newer, `bash packaging/macos/build.sh`
makes a disk image in `target/macos` instead.

To look around without any real accounts:

```sh
cargo run -- --demo
```

## Finding your way around

| Where | What |
|---|---|
| `src/screens` | Everything you see. The settings page has a file for each of its sections |
| `src/command.rs` | Everything a screen can ask for, such as logging in or deleting an account |
| `src/app` | Carries those commands out and keeps track of what is going on |
| `src/accounts`, `src/settings`, `src/storage` | The accounts, the settings, and saving both |
| `src/ranks` | Looking up ranks and levels |
| `src/setup` | The window that installs and removes Pulsar on Windows |
| `crates/pgui` | The UI library with its widgets, themes and patterns. It knows nothing about Pulsar |
| `crates/riot-client` | Signing in to the Riot Client |
| `crates/vault` | The encryption of the accounts, and the master password |
| `crates/updater` | Finding, checking and installing new versions |
| `crates/installer` | Copying Pulsar to its place on Windows, with its shortcuts, and removing it again |
| `crates/crash-report` | What is written down when Pulsar crashes or hangs |
| `crates/http-client` | Web requests, for the ranks and the updates |

Common changes:

- **A setting:** a field with its default in `src/settings/mod.rs`, and a row in its section under
  `src/screens/settings`
- **A theme:** its colors and names in `crates/pgui/src/style/theme/built_in.rs`
- **A pattern:** a line in `BackgroundStyle`, and how it is drawn in each of the three backdrop shaders.
  A test tells you if one is missing

## Credits

Pulsar isn't made or endorsed by Riot Games. Some icons come from [Tabler Icons](https://tabler.io/icons),
under the MIT license.
