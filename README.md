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
![Platforms](https://img.shields.io/badge/Windows%20%C2%B7%20Linux%20beta%20%C2%B7%20macOS%20beta-2b2f2b?style=flat-square)

</div>

<br />

<p align="center">
  <img src=".github/media/home.jpg" alt="The Sour Client launcher home page" width="88%" />
</p>

## About

Our launcher handles your sign-ins, downloads the game files and starts Java on your PC. We've put the
source here so you can see how every part of that works.

If you want to check our work, these are good places to start:

| Question | Where to look |
| --- | --- |
| How does sign-in work, and where do my tokens go? | [`msauth.rs`](launcher-rs/src/msauth.rs), [`session.rs`](launcher-rs/src/session.rs), [`dpapi.rs`](launcher-rs/src/dpapi.rs) |
| How do updates reach me, and are they checked? | [`update.rs`](launcher-rs/src/update.rs) and [`update/`](launcher-rs/src/update) |
| What happens when I press Play? | [`play.rs`](launcher-rs/src/play.rs), [`run.rs`](launcher-rs/src/run.rs), [`launch.rs`](launcher-rs/src/launch.rs) |
| Which files does it write, and where? | [`install.rs`](launcher-rs/src/install.rs), [`gamefiles.rs`](launcher-rs/src/gamefiles.rs) |
| What does my public player profile share? | [`privacy.rs`](launcher-rs/src/privacy.rs) |
| What does performance data send? | [`perfshare.rs`](launcher-rs/src/perfshare.rs) |

## Functionality

Everything the launcher does on your PC, with the file for each part.

### Sign In

- **Your Microsoft and Minecraft tokens are encrypted on disk.** On Windows they are locked with Windows'
  own encryption (DPAPI), so only your Windows account on that PC can open them. On macOS and Linux they are
  sealed with AES-256 under a key kept in your system keyring, or in a private key file only you can read.
  See [`dpapi.rs`](launcher-rs/src/dpapi.rs) and [`tokenlock.rs`](launcher-rs/src/tokenlock.rs).
- **Your Minecraft token only goes to Mojang.** To prove you own your account, the launcher does the same
  "join" handshake as connecting to any Minecraft server. When you sign in, Sour Client's server receives
  your username, your UUID and a one-time code. See [`handshake.rs`](launcher-rs/src/handshake.rs).
- **The in-game account switcher gets your accounts, locked.** Switching account without restarting the game
  means the game needs a Minecraft token for each account you are signed in with. They sit in one small file
  in the game folder, and each token in it is encrypted with a key that only the running game is given,
  through its environment. That key is never written to a file or put on the command line, so a copied or
  shared game folder holds nothing usable. The file holds short-lived Minecraft access tokens only. Your
  Microsoft refresh token, the one that keeps you signed in for months, stays in the launcher.
  See [`gamekey.rs`](launcher-rs/src/gamekey.rs) and [`accounts.rs`](launcher-rs/src/accounts.rs).
- **Mods run inside the game.** A mod you install can see what the game can see, including the account it
  is playing on. That is true of every Minecraft launcher, so only install mods you trust.
- **Tokens are kept out of every log file.**
- **It says which build it is, once per start.** About 30 seconds after it opens, the launcher sends
  `api.sourclient.com` one short note: its version, your OS and processor type, the file name and a
  fingerprint of its own exe, the product name, app id and logo fingerprint it was built with, a build id,
  the server address it is set to use, and your Minecraft account id. That is how renamed or modified copies
  of Sour Client are spotted, so it always goes to `api.sourclient.com` and has no off switch. Files, tokens
  and game activity are left out of it. See [`checkin.rs`](launcher-rs/src/checkin.rs).

### What Sour Client's Server Receives

| When | What |
| --- | --- |
| You sign in | Your username, your UUID and a one-time code ([`handshake.rs`](launcher-rs/src/handshake.rs)) |
| Every start | The build check above ([`checkin.rs`](launcher-rs/src/checkin.rs)) |
| While you play, about once a minute | Your friends status, including the server you are on. Your **Show server** setting is applied by the server, which decides whether your friends see it ([`friends.rs`](launcher-rs/src/friends.rs)) |
| While you play, every 5 minutes | Playtime: the minutes played, your total, when your first session was, and a random id for this PC so playtime on more than one PC adds up ([`ingame.rs`](launcher-rs/src/ingame.rs), [`playtime.rs`](launcher-rs/src/playtime.rs)) |
| A mod in your profile that Modrinth does not know | Its CurseForge fingerprint (a hash of the jar, never the file), which the server passes to CurseForge so the mod's name can be shown ([`modlocal.rs`](launcher-rs/src/modlocal.rs)) |
| Once a week, only if you turn on performance data | FPS and stutters, your processor, graphics card, driver, memory and operating system, the game and client version, and your main video settings. Your account and name are left out. It is off until you press **Share**, and you can turn it off in Settings > Privacy ([`perfshare.rs`](launcher-rs/src/perfshare.rs)) |
| You link Discord, or open Settings > Account | The link code you type, and a request for the Discord account linked to yours ([`discordlink.rs`](launcher-rs/src/discordlink.rs)) |
| You use the store, cosmetics, friends or chat | What that feature needs, such as your friend list or the cape you picked |

### Website Connections

| Who | Why |
| --- | --- |
| Microsoft and Xbox (`login.live.com`, `login.microsoftonline.com`, `*.auth.xboxlive.com`) | Signing you in |
| Mojang (`api.minecraftservices.com`, `sessionserver.mojang.com`, `piston-meta.mojang.com`, `libraries.minecraft.net`, `resources.download.minecraft.net`, `textures.minecraft.net`) | Your profile and skin, and the game files |
| Sour Client (`api.sourclient.com`, `updates.sourclient.com`, `downloads.sourclient.com`) | Your plan and cosmetics, friends, playtime, and launcher updates |
| Modrinth and CurseForge (`api.modrinth.com`, `cdn.modrinth.com`, `*.forgecdn.net`) | Mods you choose to install, and naming the mods already in a profile: Modrinth is sent the SHA-1 hash of each mod jar there |
| Adoptium and Azul (`api.adoptium.net`, `api.azul.com`, `cdn.azul.com`) | The Java runtime the game needs |
| Forge and Fabric (`maven.minecraftforge.net`, `maven.fabricmc.net`, `repo1.maven.org`) | The mod loaders |
| OptiFine (`optifine.net`) | OptiFine, when you install it |
| The Minecraft servers in Quick join | Their player count, ping and icon, asked for the same way as the game's own server list ([`serverping.rs`](launcher-rs/src/serverping.rs)) |
| GitHub (`github.com`, `*.githubusercontent.com`) | The Java runtime file Adoptium links to, a pinned mod for Apple chip Macs, and modpack files hosted there |

The launcher's own window is locked down by its content security policy (see
[`tauri.conf.json`](launcher-rs/tauri.conf.json)): the interface can display images from the web and can send
nothing anywhere. Every network call goes through the Rust code listed above. The launcher has no
advertising code, and performance data is sent only if you turn it on. Everything it sends to Sour Client's server is in the table above, and what the server
keeps about you is set out in the [privacy policy](https://sourclient.com/privacy).

**Updates.** The launcher downloads a list of the newest version that is signed with Sour Client's own key
(RSA-3072, checked against the key built into the launcher), then checks the installer against the SHA-256 in
that signed list before running it. The installer itself does not carry a Windows code signature yet, which
is why Windows may call the publisher unknown. See [`update.rs`](launcher-rs/src/update.rs).

### Programs

| Program | When |
| --- | --- |
| Java | When you press Play. It runs Minecraft with your profile's settings ([`run.rs`](launcher-rs/src/run.rs)) |
| The updater | When you accept an update. A small PowerShell window, built into the launcher, waits for the launcher to close and runs the checked installer behind the normal Windows admin prompt ([`update/apply.rs`](launcher-rs/src/update/apply.rs)). Its command line uses `-ExecutionPolicy Bypass -WindowStyle Hidden`, which only applies to that one built-in script |
| `reg` | Only when you switch on "Start with Windows", and again to remove it when you switch it off ([`settings.rs`](launcher-rs/src/settings.rs)) |
| `mklink /J` | To share a folder, such as your worlds, between two profiles ([`shared.rs`](launcher-rs/src/shared.rs)) |
| Explorer or your file manager | To show a screenshot or a folder you asked to open |
| `pkexec` (Linux) | Only when you click Install for an optional extra such as FFmpeg. Your password goes into your desktop's own prompt ([`linuxtools.rs`](launcher-rs/src/linuxtools.rs)) |

When you press Stop, the launcher ends the game it started and anything that game started, and nothing
else ([`play.rs`](launcher-rs/src/play.rs)).

### Files From Other Clients

Only when you use **Import from another client**: it reads the game folder location, your game settings,
OptiFine settings, server list and HUD layout from that client, and copies them into a new profile. It
never opens another client's accounts or tokens ([`imports.rs`](launcher-rs/src/imports.rs)).

<p align="center">
  <img src=".github/media/settings.jpg" alt="Launcher settings, appearance page" width="88%" />
</p>

## Content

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

## Inside the In-Game Mod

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

### Things that might look odd

- **PowerShell.** The Spotify widget starts a small hidden PowerShell helper to read what's playing (title,
  cover, position) and to send play, pause and skip. The script is passed in with `-EncodedCommand`, so it
  is never written to disk. The screenshot popup's Delete button also uses PowerShell, to send the file to
  the Recycle Bin. That's all PowerShell is used for (`SourMediaSession`, `SourScreenshotToast`).
- **Windows calls through JNA.** Dragging files onto the game window, raw mouse input, the file picker and
  finding the Spotify window all go through Windows' own APIs.
- **Your Minecraft token.** It is only sent to Mojang (`sessionserver.mojang.com/session/minecraft/join`),
  the same check every server join does, so Sour Client can confirm the account is yours
  (`SourReportService`).
- **FFmpeg.** Clips download FFmpeg from its GitHub release the first time you use them, and check it
  against a fixed SHA-256 before running it (`SourFfmpeg`).
- **Cheat names like Reach, Velocity, Scaffold and KillAura.** These belong to the Cheat Detector, which
  watches other players (`SourCheatChecks`).
- **Test and screenshot code.** Classes such as `SourIngameShot` and the `sour.probe.*` switches are how we
  test the client. They do nothing unless they are switched on at launch.

## How To Build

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
| macOS | Beta (Apple silicon, macOS 11 or newer) |

### Check your download

Windows installers 1.2.8 to 1.2.11, and 1.2.16, are built by GitHub straight from this repository, and GitHub
attaches a signed build receipt to each one. Versions 1.2.12 to 1.2.15 were built on our own PC, so they have no
receipt and the check below fails for them.

From 1.2.16, the same installer is also on this repository’s [releases page](https://github.com/souramaa/sourclient-launcher/releases).

To check a file, install the [GitHub CLI](https://cli.github.com), sign in with `gh auth login`, and run:

```
gh attestation verify SourClient-Setup-1.2.16.exe --repo souramaa/sourclient-launcher
```

It passes only for a file GitHub built from this repository, and it prints the exact commit the build came
from. Change a single byte of the file and the check fails.

The installer also carries the in-game mods. Their SHA-256 hashes are listed in
[`bundled-mods.lock.json`](bundled-mods.lock.json), and the build stops if any jar does not match its hash.
The jars are plain Java, so you can read them as described in [Inside the In-Game Mod](#inside-the-in-game-mod).

The Linux AppImage and the Mac app don't have a receipt yet.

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
