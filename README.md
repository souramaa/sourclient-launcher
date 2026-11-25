<div align="center">

<img src=".github/media/banner.png" alt="Sour Client" width="100%" />

<br />

**The desktop launcher for Sour Client, a Minecraft PvP client for 1.8.9 and 1.21.11.**<br />
Sign in, manage your profiles and mods, pick your cosmetics, and press Play.

<br />

[![Download](https://img.shields.io/badge/Download-sourclient.com-48C350?style=for-the-badge)](https://sourclient.com)
[![Discord](https://img.shields.io/badge/Discord-Join%20us-5865F2?style=for-the-badge&logo=discord&logoColor=white)](https://discord.gg/HNhbhrHRtW)
[![Licence](https://img.shields.io/badge/Licence-PolyForm%20Strict-2b2f2b?style=for-the-badge)](LICENSE)

![Rust](https://img.shields.io/badge/Rust-Tauri%202-B7410E?style=flat-square&logo=rust&logoColor=white)
![Platforms](https://img.shields.io/badge/Windows%20%C2%B7%20macOS%20%C2%B7%20Linux-2b2f2b?style=flat-square)

</div>

<br />

<p align="center">
  <img src=".github/media/home.jpg" alt="The Sour Client launcher home page" width="88%" />
</p>

## Why the code is public

The launcher signs in to your Microsoft account, downloads files and starts Java on your computer.
You should be able to see exactly how it does that, so the whole launcher is here to read.

Some good places to start if you want to check our work:

| What you might wonder | Where to read |
| --- | --- |
| How does sign-in work, and where do my tokens go? | [`msauth.rs`](launcher-rs/src/msauth.rs), [`session.rs`](launcher-rs/src/session.rs), [`dpapi.rs`](launcher-rs/src/dpapi.rs) |
| How do updates reach me, and are they checked? | [`update.rs`](launcher-rs/src/update.rs) and [`update/`](launcher-rs/src/update) |
| What happens when I press Play? | [`play.rs`](launcher-rs/src/play.rs), [`run.rs`](launcher-rs/src/run.rs), [`launch.rs`](launcher-rs/src/launch.rs) |
| Which files does it write, and where? | [`install.rs`](launcher-rs/src/install.rs), [`gamefiles.rs`](launcher-rs/src/gamefiles.rs) |
| What does my public player profile share? | [`privacy.rs`](launcher-rs/src/privacy.rs) |

<p align="center">
  <img src=".github/media/settings.jpg" alt="Launcher settings, appearance page" width="88%" />
</p>

## What's in this repository

```
launcher-rs/            the app itself (Rust + Tauri)
  src/                  sign-in, profiles, mods, updates, launching the game
  icons/                app icons
src/main/resources/     everything the app shows and bundles
  webui/                the launcher's interface (HTML, CSS, JavaScript)
  fonts/, brand/        typefaces and the Sour Client artwork
  backgrounds/          the built-in launcher backgrounds
```

The in-game mod and the Sour Client servers live in a separate private repository.

## Download

Get Sour Client from **[sourclient.com](https://sourclient.com)**. The installers there are the
only official builds.

## Feedback and security

Found a bug or have an idea? Tell us on [Discord](https://discord.gg/HNhbhrHRtW) or email
contact@sourclient.com. We don't accept pull requests on this repository.

Found a security problem? Please follow [SECURITY.md](SECURITY.md) and report it privately.

## Licence

Sour Client is **source-available**. You may read this code, and use it for personal and
noncommercial purposes, under the [PolyForm Strict License 1.0.0](LICENSE).

You may not redistribute it, rebrand it, resell it, or build a client from it.
Copyright SourClient, commercial rights reserved. Third-party components keep their own licences,
listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

<br />

<p align="center">
  <img src="src/main/resources/brand/mark.png" alt="" width="32" />
</p>
