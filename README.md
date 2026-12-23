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
- **Your look:** ten themes in dark and light, themes of your own, banners, patterns and fonts

## Download

Get `Pulsar.exe` from [the latest release](https://github.com/xi94/Pulsar/releases/latest). It runs on
Windows 10 and 11, and keeps itself up to date.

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

## Credits

Pulsar isn't made or endorsed by Riot Games. Some icons come from [Tabler Icons](https://tabler.io/icons),
under the MIT license.
