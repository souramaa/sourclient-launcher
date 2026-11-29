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
![Platforms](https://img.shields.io/badge/Windows%20%C2%B7%20Linux%20beta%20%C2%B7%20macOS%20coming%20soon-2b2f2b?style=flat-square)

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

## What the launcher does on your computer

A short, complete list, with the file to read for each part.

### Your sign-in

- **Your Microsoft and Minecraft tokens are encrypted on disk.** On Windows they are locked with Windows'
  own encryption (DPAPI), so only your Windows account on that PC can open them. On macOS and Linux they are
  sealed with AES-256 under a key kept in your system keyring, or in a private key file only you can read.
  See [`dpapi.rs`](launcher-rs/src/dpapi.rs) and [`tokenlock.rs`](launcher-rs/src/tokenlock.rs).
- **Your Minecraft token only goes to Mojang.** To prove you own your account, the launcher does the same
  "join" handshake as connecting to any Minecraft server. Sour Client's server receives your username, your
  UUID and a one-time code. See [`handshake.rs`](launcher-rs/src/handshake.rs).
- **The tokens the game needs are encrypted too.** The in-game account switcher reads a small file in your
  game folder. Its tokens are sealed with a key that only the game the launcher starts is given, through
  its environment, so a copied or shared game folder holds nothing usable.
  See [`gamekey.rs`](launcher-rs/src/gamekey.rs).
- **Tokens are kept out of every log file.**
- **It says which build it is, once per start.** About 30 seconds after it opens, the launcher sends
  `api.sourclient.com` one short note: its version, your OS, a fingerprint of its own exe, a build id and your Minecraft account id, so
  renamed or modified copies of Sour Client can be spotted. It never sends files, tokens or what you play.
  See [`checkin.rs`](launcher-rs/src/checkin.rs).

### Every website it talks to

| Who | Why |
| --- | --- |
| Microsoft and Xbox (`login.live.com`, `login.microsoftonline.com`, `*.auth.xboxlive.com`) | Signing you in |
| Mojang (`api.minecraftservices.com`, `sessionserver.mojang.com`, `piston-meta.mojang.com`, `libraries.minecraft.net`, `resources.download.minecraft.net`, `textures.minecraft.net`) | Your profile and skin, and the game files |
| Sour Client (`api.sourclient.com`, `updates.sourclient.com`, `downloads.sourclient.com`) | Your plan and cosmetics, friends, playtime, and launcher updates |
| Modrinth and CurseForge (`api.modrinth.com`, `cdn.modrinth.com`, `*.forgecdn.net`) | Mods you choose to install |
| Adoptium and Azul (`api.adoptium.net`, `cdn.azul.com`) | The Java runtime the game needs |
| Forge and Fabric (`maven.minecraftforge.net`, `maven.fabricmc.net`, `repo1.maven.org`) | The mod loaders |
| OptiFine (`optifine.net`) | OptiFine, when you install it |

The launcher's own window is locked down by its content security policy (see
[`tauri.conf.json`](launcher-rs/tauri.conf.json)): the interface can display images from the web and can send
nothing anywhere. Every network call goes through the Rust code listed above. There is no analytics or tracking code in the
launcher. What Sour Client's server keeps about you is set out in the
[privacy policy](https://sourclient.com/privacy).

### Every program it starts

| Program | When |
| --- | --- |
| Java | When you press Play. It runs Minecraft with your profile's settings ([`run.rs`](launcher-rs/src/run.rs)) |
| The updater | When you accept an update. A small PowerShell window, built into the launcher, waits for the launcher to close and runs the signed installer behind the normal Windows admin prompt ([`update/apply.rs`](launcher-rs/src/update/apply.rs)). Its command line uses `-ExecutionPolicy Bypass -WindowStyle Hidden`, which only applies to that one built-in script |
| `reg` | Only when you switch on "Start with Windows", and again to remove it when you switch it off ([`settings.rs`](launcher-rs/src/settings.rs)) |
| `mklink /J` | To share a folder, such as your worlds, between two profiles ([`shared.rs`](launcher-rs/src/shared.rs)) |
| Explorer or your file manager | To show a screenshot or a folder you asked to open |
| `pkexec` (Linux) | Only when you click Install for an optional extra such as FFmpeg. Your password goes into your desktop's own prompt ([`linuxtools.rs`](launcher-rs/src/linuxtools.rs)) |

When you press Stop, the launcher ends the game it started and anything that game started, and nothing
else ([`play.rs`](launcher-rs/src/play.rs)).

### Files it reads outside its own folders

Only when you use **Import from another client**: it reads the game folder location, your game settings,
OptiFine settings, server list and HUD layout from that client, and copies them into a new profile. It
never opens another client's accounts or tokens ([`imports.rs`](launcher-rs/src/imports.rs)).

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

## Looking inside the in-game mod

The mod's source is private, but the mod itself is a plain Java file you already have, and you can open it
and read every class.

1. **Find it.** On Windows it is at `%USERPROFILE%\SourClientData\core-mods\SourClient-1.8.9.jar`
   (if you moved your data folder in the launcher's settings, it is in `core-mods` there). Each profile
   also keeps a copy in `instances\<profile>\mods\1.8.9\`.
2. **Copy it somewhere else first**, so the launcher keeps its own copy untouched.
3. **To list the files:** a `.jar` is a zip file. Rename your copy to `.zip` and open it.
4. **To read the code:** open your copy in a free Java decompiler such as
   [Recaf](https://github.com/Col-E/Recaf), [JD-GUI](https://github.com/java-decompiler/jd-gui) or
   [Bytecode Viewer](https://github.com/Konloch/bytecode-viewer). Drag the jar in and each class opens as
   readable Java.

The mod's code is left unscrambled on purpose, so Sour Client's own classes keep their real names
(`SourClientGameMod`, `sourclient/mixins/...`). Calls into Minecraft itself show up with names like
`func_71410_x`. That is how every Forge 1.8.9 mod is built: Forge renames those calls back to Minecraft's
own names when the game loads.

## Build it yourself

You can build the launcher from this code to check it matches what you read.

1. Install [Rust](https://rustup.rs) (stable).
2. On Windows, make sure the [WebView2 runtime](https://developer.microsoft.com/microsoft-edge/webview2/) is
   installed (it ships with Windows 11). On Linux, install the
   [Tauri system packages](https://v2.tauri.app/start/prerequisites/) for your distribution.
3. From the `launcher-rs` folder, run:

   ```
   cargo build --release
   ```

   and start `target/release/sourclient-launcher`.

To run the tests: `cargo test` in the same folder.

A launcher you build yourself keeps its settings and sign-ins in a separate test folder
(`%LOCALAPPDATA%\SourClient-rs-dev` on Windows, `~/.local/share/SourClient-rs-dev` elsewhere), so it never
touches an installed Sour Client. Builds you make are for reading and testing; the licence below does not
allow sharing them.

## Download

Get Sour Client from **[sourclient.com](https://sourclient.com)**. The installers there are the
only official builds.

| Platform | Status |
| --- | --- |
| Windows 10 and 11 | Available |
| Linux | Beta (AppImage) |
| macOS | Coming soon |

You'll find macOS code in this repository already, because the launcher is being built for it. There is no
official Mac release yet, and we'll announce it on [Discord](https://discord.gg/HNhbhrHRtW) when there is.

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
