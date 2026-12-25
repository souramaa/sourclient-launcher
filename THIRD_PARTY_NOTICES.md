# Third-Party Notices

SourClient (launcher, game-side mod, and backend) interacts with, downloads, or bundles
the third-party components listed below. "Bundled" means the component ships inside the
SourClient installer/app image; "Downloaded on demand" means the launcher fetches it at
install/first-run time from the vendor's official servers and it is never redistributed
by us.

Last audited: 2026-08-24, Java 21 rows 2026-10-29, Linux AppImage rows 2026-11-17 (against `launcher-rs/package-appimage.sh`, `package-windows.ps1`, `bundled-mods/`,
`client-side/packaged-modpack/`, and the launcher download services).

---

## 1. Components bundled in the SourClient distribution

| Component | What it is | License | Obligations | Verdict |
|---|---|---|---|---|
| **OpenJDK runtime (jlink image, Java 25.0.2)** in `runtime/` | Java runtime for the launcher, built with jlink from an Adoptium/Microsoft OpenJDK build | GPLv2 with Classpath Exception ([Adoptium FAQ](https://adoptium.net/docs/faq/): "GNU General Public License, version 2 with the Classpath Exception"; free to "use, modify, and share") | Ship the license and notice files with the runtime. **Already satisfied:** the per-module notices are included at `runtime/legal/` and ship inside the app image. Do not remove that folder. | **OK to bundle** |
| **Bebas Neue** (font, launcher `/fonts/` + `game-side/.../assets/sourclient/fonts/`) | Heading font (launcher + in-game) | SIL Open Font License 1.1 (distributed via [Google Fonts](https://fonts.google.com/specimen/Bebas+Neue)) | Include a copy of the OFL with the font — satisfied 2026-07-15: `LICENSE-BebasNeue.txt` ships in both font folders. | **OK to bundle** |
| **Inter** (font, launcher `/fonts/` + `game-side/.../assets/sourclient/fonts/`) | Body font (launcher + in-game, 2026-07-15 swap) | SIL OFL 1.1 — license included (`LICENSE-Inter.txt`, both folders) | Keep the license file | **OK to bundle** |
| **Geist** (font, `game-side/.../assets/sourclient/fonts/`, [vercel/geist-font](https://github.com/vercel/geist-font) v1.8.2) | In-game body + heading font (2026-10-29 swap) | SIL OFL 1.1 — license included (`LICENSE-Geist.txt`) | Keep the license file | **OK to bundle** |
| **Geist / Geist Mono** (fonts, launcher `/fonts/`; Geist also on the website, `website/assets/fonts/`) | Text and number fonts of the redesigned launcher UI; title font of the website (since 2026-09-25) | SIL OFL 1.1 — © 2023 Vercel, with basement.studio | Keep the license file — `LICENSE-Geist.txt` ships beside the fonts in both places. | **OK to bundle** |
| **Monocraft** (font, `website/assets/fonts/Monocraft-subset.woff2`, cut down to username letters) | The player name under the 3D model on the account page, in a Minecraft-style face (since 2026-09-29) | SIL OFL 1.1 — © 2022 Idrees Hassan | Keep the license file — `LICENSE-Monocraft.txt` ships beside the font. | **OK to bundle** |
| **Montserrat / Figtree** (fonts, `website/assets/fonts/` latin subsets; launcher `/fonts/` variable woff2 + static TTFs; `game-side/.../assets/sourclient/fonts/` static TTFs) | Headline and text fonts of the website (since 2026-11-03), the launcher and the in-game menus (since 2026-11-06) | SIL OFL 1.1 — © 2024 The Montserrat.Git Project Authors; © 2022 The Figtree Project Authors | Keep the license files — `LICENSE-Montserrat.txt` and `LICENSE-Figtree.txt` ship beside the fonts in all three folders. | **OK to bundle** |
| **Mod icons** (45 images, launcher `webui/v2/a/mi/`) | The icon of each bundled or suggested mod, shown next to its name in the mod list. Each belongs to that mod's authors and is the one published on the mod's own Modrinth or CurseForge page | Each mod's own licence or the authors' rights | Used only to name the mod it belongs to; any author can ask for theirs to be removed (contact below) | **Identification only** |
| **Basic** (font, game-side only) | Former body font (retained for revert, unreferenced) | SIL OFL 1.1 — license included (`LICENSE-Basic.txt`) | Keep the license file, or delete the font | **OK to bundle** |
| **Lucide icons** (10 rasterized PNGs, `game-side/.../assets/sourclient/textures/ui/btn/`) | UI button glyphs (heart, reset, pencil, layers, arrow-left, grid, download, plus, save) rasterized to white 64px PNGs from [Lucide](https://lucide.dev) SVGs (2026-07-16) | ISC — license included (`LICENSE-Lucide.txt` in the same folder) | Keep the license file | **OK to bundle** |
| **Twemoji** (the full set, ~1,800 PNGs - the first 141 at 72×72, the rest at 48×48 - `game-side/.../assets/sourclient/textures/emoji/`, fetched by `tools/emoji/fetch-emoji.py` from the jdecked/twemoji 15.1.0 release) | Emoji in friend chat (the in-game Chat page and friend lines in chat). Copyright 2019 Twitter, Inc and other contributors; maintained at [jdecked/twemoji](https://github.com/jdecked/twemoji) | Graphics: CC-BY 4.0 | Attribution - this row plus `LICENSE-Twemoji.txt` in the same folder | **OK to bundle** |
| **gemoji** (emoji names and order only, `game-side/.../tools/emoji/build-set.py` reads `db/emoji.json`) | The :shortcode: names for friend-chat emoji in the game and the launcher (the set's `emoji.txt` and `44-emoji.js`). Copyright (c) 2019 GitHub, Inc. | MIT | Attribution - this row | **OK to bundle** |
| **Material Design Icons** (6 vector paths embedded in `SourUrchinIcons.java`, plus 9 PNGs in `game-side/.../assets/sourclient/textures/urchin/`, generated from upstream SVG by `tools/mdi-icons/regenerate-urchin-icons.ps1`) | Urchin/Cubelify blacklist tag badges. The `MDI_PATHS` map holds the upstream 24×24 SVG paths verbatim (`alert-octagram`, `alert-octagram-outline`, `alert-decagram`, `alert-decagram-outline`, `alert-octagon`, `alert-octagon-outline`), rasterized at runtime — 1.8.9's font cannot render MDI glyphs. The 9 bundled PNGs (8 icons; the solid octagram is rendered in two colours) are rendered from the upstream SVG path data (cached in `tools/mdi-icons/svg/`) rather than captured from any third party's UI; re-running the generator and diffing the folder is the provenance check. **Corrected 02-09-2026:** they were previously hand-captured off a running Cubelify overlay, and two of them (`crosshairs`, `tray-alert`) did not match their MDI namesake at all, so this row did not in fact cover them. Colours are ours; MDI ships monochrome. From [Material Design Icons](https://pictogrammers.com/library/mdi/) by the Pictogrammers icon group ([Templarian/MaterialDesign](https://github.com/Templarian/MaterialDesign)) | Apache 2.0 (upstream `LICENSE`: "Icons: Apache 2.0"; fonts and icons licensed identically). Brand/logo icons are excluded upstream and are **not** used. | Ship a copy of the license (Apache 2.0 §4(a)) and keep attribution notices in source (§4(b)). **Satisfied 2026-08-25:** upstream licence + full Apache 2.0 text at `assets/sourclient/LICENSE-MaterialDesignIcons.txt` inside the jar, plus a header on `SourUrchinIcons.java`. | **OK to bundle** |
| **SourClient-1.8.9.jar** (`bundled-mods/sour-forge-1.8.9/core/`) | Our game-side mod + own art (all `sour-*` textures verified original). Contains two third-party-licensed components, listed in the rows above and below. | Proprietary — © SourClient | — | Own code |
| **sour-modern-boot.jar + sour-modern-java-189.jar** (`bundled-mods/sour-forge-1.8.9/modern-java/`, built by `build.gradle` `modernJava`) | The opt-in "Run on Java 21" path for 1.8.9 profiles (2026-10-29). Our own boot classes (`sourclient.boot.*`, proprietary) plus third-party classes, listed in the five rows below. Used whenever a 1.8.9 profile runs on Java 21 - the default for 1.8.9 since 2026-11-16 (a profile with the player's own mods starts on Java 8). | Mixed - see below | See below | **OK to bundle** |
| ↳ **Minecraft Forge 1.8.9, 5 patched classes** (`ObjectHolderRef`, `EnumHelper`, `FMLTweaker`, `FMLClientHandler`, `ClassPatchManager`) | Forge's own classes, rewritten at build time by `src/modernjava/patcher/BuildModernPatches.java` so they run on Java 21 (no other change in behaviour) | LGPL 2.1 ([Forge LICENSE.txt](https://github.com/MinecraftForge/MinecraftForge/blob/26.1.2/LICENSE.txt)) | **These are MODIFIED copies, so unlike row 2's download, LGPL 2.1 §2 applies:** the changed classes stay LGPL 2.1, carry a notice that they were changed, and their source must be available to anyone who receives them. **Satisfied 2026-10-29:** the jar carries Forge's licence files and the full source of all 5 changed classes, each change marked `SourClient:`, under `META-INF/sourclient-modern-java/` (`forge/`, `forge-source/`, index in `README.txt`). Source is `src/modernjava/forge-source/`, packed in by `build.gradle` `modernJavaJar`. | **OK to bundle** |
| ↳ **Mixin 0.7.11 / shaded ASM 5, 1 patched class** (`org.spongepowered.asm.lib.ClassReader`, its class-file version check raised) | Lets Mixin read Java 21 class files | Mixin: MIT; the shaded ASM: BSD 3-Clause (© INRIA, France Telecom) | Ship both licence texts and keep the copyright notices. **Satisfied:** `mixin/LICENSE.txt` and `LICENSE-ASM.txt` in `META-INF/sourclient-modern-java/`. | **OK to bundle** |
| ↳ **Apache Commons Lang 3.20, Compress 1.28, IO 2.20** (`org.apache.commons.*`) | Newer copies of libraries 1.8.9 ships, which cannot run on Java 21; Compress replaces the Pack200 removed from Java 14+ | Apache 2.0 | Ship the licence and each library's NOTICE file (§4(a), §4(d)). **Satisfied:** each library's own LICENSE + NOTICE in `META-INF/sourclient-modern-java/<library>/`. | **OK to bundle** |
| ↳ **ASM 5.2, `asm-all`** (`org.objectweb.asm.*`, 2026-11-16) | Replaces LaunchWrapper's ASM 5.0.3 on Java 21: 5.0.3 drops the interface flag on lambda method handles when Forge rewrites a class, which Java 9+ refuses (it kept Replay Mod off Java 21) | BSD 3-Clause (© INRIA, France Telecom), unmodified | Ship the licence text and keep the copyright notice. **Satisfied:** `LICENSE-ASM.txt` in `META-INF/sourclient-modern-java/` (the same licence as the shaded copy above). | **OK to bundle** |
| ↳ **JSR-250 API 1.0** (`javax.annotation.security.*`) | Annotations Java 11+ no longer includes | CDDL 1.0 (unmodified) | Tell recipients where the source and licence are (§3.2) - done in the jar's `README.txt` ([Maven Central](https://repo1.maven.org/maven2/javax/annotation/jsr250-api/1.0/)). The full CDDL text is not in the jar yet (no offline copy); add it as `LICENSE-CDDL-1.0.txt` beside the README. | **OK to bundle** |
| **LogisticsCraft OcclusionCulling** (ported into `sourclient.occlusion.*` inside the mod jar) | CPU voxel-raycast entity occlusion engine, ported 1:1 from [LogisticsCraft/OcclusionCulling](https://github.com/LogisticsCraft/OcclusionCulling) | MIT — © 2021 LogisticsCraft | Ship the license + copyright notice. **Satisfied 2026-08-24:** full MIT text at `assets/sourclient/LICENSE-OcclusionCulling.txt` inside the jar, plus a header in each ported source file. | **OK to bundle** |
| **AMD FidelityFX Super Resolution 1** (`ffx_a.glsl` + `ffx_fsr1.glsl`, v1.20210629, in the 1.21.11 mod jar at `assets/sourclient/shaders/include/`) | The "FSR 1" upscaler of the 1.21.11 render scale (Video Settings > Sour Client > Render Scale, `SourRenderScale`, 2026-11-03). Unmodified copies of AMD's GLSL headers, taken from RenderScale's MIT jar; the "Sharp" upscaler follows the idea of AMD's CAS but is our own code | MIT - (c) 2021 Advanced Micro Devices, Inc.; `ffx_a.glsl` also carries (c) 2014 Michal Drobot, MIT | Ship the copyright + permission notice. **Satisfied 2026-11-03:** both notices stay verbatim at the top of each file inside the jar. | **OK to bundle** |
| **MoltenVK 1.4.0** (`natives/libMoltenVK.dylib` in the 1.8.9 mod jar, put there by `game-side/vulkan-189/build-mac.sh`; only Macs load it) | Translates Vulkan to Apple's Metal for the 1.8.9 Vulkan Renderer: macOS has no Vulkan of its own. The Khronos Group's own [release build](https://github.com/KhronosGroup/MoltenVK/releases/tag/v1.4.0), unmodified apart from its code signature; it contains SPIRV-Cross (Apache 2.0) and cereal (BSD 3-Clause) | Apache 2.0 — © The Brenwill Workshop Ltd. | Ship the licences (§4(a)) and keep attribution. **Satisfied 2026-12-20:** `assets/sourclient/LICENSE-MoltenVK.txt` inside the jar. | **OK to bundle** |
| **shaderc** (`natives/shaderc.dll`, `libshaderc.so`, `libshaderc-x64.dylib`, `libshaderc-arm64.dylib` in the 1.8.9 mod jar; each system loads its own) | Compiles shaderpacks for the 1.8.9 Vulkan Renderer. LWJGL 3.4.3's [published builds](https://repo1.maven.org/maven2/org/lwjgl/lwjgl-shaderc/3.4.3/), unmodified; it contains glslang and SPIRV-Tools | Apache 2.0 — © The Shaderc Authors, The Khronos Group; glslang: BSD 3-Clause, MIT, Apache 2.0 and others; LWJGL: BSD 3-Clause | Ship the licences and keep attribution. **Satisfied 2026-12-25:** `assets/sourclient/LICENSE-shaderc.txt` inside the jar. | **OK to bundle** |
| **xrandr + libXrandr, libXrender, libXext** (Linux AppImage only, `usr/lib/SourClient/linux-tools/`, copied from Ubuntu 22.04's `x11-xserver-utils`, `libxrandr2`, `libxrender1`, `libxext6` by `launcher-rs/package-appimage.sh`, 2026-11-16) | Minecraft 1.8.9's LWJGL 2 runs `xrandr` to list the screen modes and cannot start without it; many Linux installs lack it, so the launcher carries its own and puts it at the END of the game's PATH (a system copy still wins). Unmodified. | MIT/X11 - © The XFree86 Project, Keith Packard, The Open Group and other X.Org contributors | Ship the copyright and permission notices. **Satisfied 2026-11-16:** each package's own `copyright` file ships beside them in `linux-tools/licenses/`. | **OK to bundle** |
| **WebKitGTK 2, GTK 3, GLib, GStreamer and their libraries** (Linux AppImage only, `usr/lib/`, pulled in from Ubuntu 22.04 by Tauri's AppImage bundler) | The window and web view the Linux launcher draws its UI in (the Linux twin of WebView2, which Windows provides itself). Unmodified, dynamically linked. | Mostly LGPL 2/2.1+ (WebKitGTK, GTK, GLib, GStreamer), plus BSD/MIT-style licences for the smaller libraries | Ship each library's licence, leave the libraries replaceable, and point to their source. **Satisfied 2026-11-16:** each package's `copyright` file ships in `usr/share/doc/<package>/` inside the AppImage; the libraries are plain shared objects a user can swap after `--appimage-extract`; the source of every one is Ubuntu 22.04's (`apt source <package>`, [launchpad.net/ubuntu](https://launchpad.net/ubuntu)). | **OK to bundle** |

The bundled modpack folder (`client-side/packaged-modpack/1.8.9/mods/`) contains **only**
`SourClient-1.8.9.jar`. No third-party mod jars are redistributed.

## 2. Components downloaded on demand from official sources (never redistributed)

| Component | Source the launcher uses | License / terms | Notes |
|---|---|---|---|
| **Minecraft: Java Edition 1.8.9** (client jar, libraries, assets) | `piston-meta.mojang.com` version manifest → `libraries.minecraft.net`, `resources.download.minecraft.net` (see `MinecraftManifestService.java`, `MinecraftRuntimeService.java`) | [Minecraft EULA](https://www.minecraft.net/en-us/eula): "you must not distribute anything we've made unless we specifically agree to it"; game downloads must "come from a source that we authorize" | **Compliant**: SourClient downloads from Mojang's own CDN and never rehosts game files. |
| **Minecraft Forge 1.8.9** | `maven.minecraftforge.net` (see `ForgeInstallerService.java`) | LGPL 2.1 ([Forge LICENSE.txt](https://github.com/MinecraftForge/MinecraftForge/blob/26.1.2/LICENSE.txt): "licensed under the terms of the LGPL 2.1"; "The LGPL is chosen specifically so that projects may depend on Forge features without being infected with its license") | Even redistribution would be permitted under LGPL 2.1 with source/notice obligations; downloading on demand avoids all of them. SourClient's mod merely depends on Forge (expressly non-infecting). |
| **Eclipse Temurin JRE 8** (game runtime), **JRE 21** (1.8.9 profiles with "Run on Java 21" on), when Azul is unavailable | `api.adoptium.net` (see `JavaRuntimeDownloadService.java`) | GPLv2 + Classpath Exception ([Adoptium FAQ](https://adoptium.net/docs/faq/)) | Downloaded from Adoptium's official API. |
| **Azul Zulu JRE** (game runtime) | `api.azul.com`, `cdn.azul.com` | GPLv2 + Classpath Exception | Downloaded from Azul's official servers. |

### 2a. Fabric 1.21.11 profiles: performance and quality-of-life mods

A 1.21.11 Fabric profile also gets the mods below. The launcher downloads each author's own jar from Modrinth's CDN when the player launches, checks it against a pinned size and SHA-512 (`ModernPerfMods.java`), and refuses a jar that does not match. Nothing is rehosted, modified or bundled into a SourClient download. Players can switch any of them off on the Profiles page, and ModMenu (in-game Mod List) credits each author. Fabric Loader itself comes from `meta.fabricmc.net` / `maven.fabricmc.net` (Apache 2.0).

| Component | Source | License | What it does |
|---|---|---|---|
| **Alternate Current** mc1.21.11-1.9.0 | [modrinth.com/mod/alternate-current](https://modrinth.com/mod/alternate-current) (Modrinth CDN, SHA-512 pinned) | MIT | An efficient and non-locational redstone dust implementation |
| **AppleSkin** 3.0.8+mc1.21.11 | [modrinth.com/mod/appleskin](https://modrinth.com/mod/appleskin) (Modrinth CDN, SHA-512 pinned) | Unlicense | Food/hunger-related HUD improvements |
| **BadOptimizations** 2.4.1 | [modrinth.com/mod/badoptimizations](https://modrinth.com/mod/badoptimizations) (Modrinth CDN, SHA-512 pinned) | MIT | Optimization mod that focuses on things other than rendering |
| **Better Block Entities** 1.3.4+mc1.21.11 | [modrinth.com/mod/better-block-entities](https://modrinth.com/mod/better-block-entities) (Modrinth CDN, SHA-512 pinned) | LGPL-3.0-or-later | A Minecraft optimization mod for Fabric-Sodium that improves framerates by improving block entity rendering via a hybrid renderer |
| **Cloth Config API** 21.11.153+fabric | [modrinth.com/mod/cloth-config](https://modrinth.com/mod/cloth-config) (Modrinth CDN, SHA-512 pinned) | LGPL-3.0-only | Configuration Library for Minecraft Mods |
| **Concurrent Chunk Management Engine (Fabric)** 0.3.6.0.0 | [modrinth.com/mod/c2me-fabric](https://modrinth.com/mod/c2me-fabric) (Modrinth CDN, SHA-512 pinned) | MIT | A Fabric mod designed to improve the chunk performance of Minecraft. |
| **Debugify** 1.21.11+1.2 | [modrinth.com/mod/debugify](https://modrinth.com/mod/debugify) (Modrinth CDN, SHA-512 pinned) | LGPL-3.0-only | Fixes Minecraft bugs found on the bug tracker |
| **Fabric API** 0.141.6+1.21.11 | [modrinth.com/mod/fabric-api](https://modrinth.com/mod/fabric-api) (Modrinth CDN, SHA-512 pinned) | Apache-2.0 | Lightweight and modular API providing common hooks and intercompatibility measures utilized by mods using the Fabric toolchain. |
| **Fabric Language Kotlin** 1.14.1+kotlin.2.4.20 | [modrinth.com/mod/fabric-language-kotlin](https://modrinth.com/mod/fabric-language-kotlin) (Modrinth CDN, SHA-512 pinned) | Apache-2.0 | This is a mod that enables usage of the Kotlin programming language for Fabric mods. |
| **Fast Noise** 1.0.40+1.21.11 | [modrinth.com/mod/zfastnoise](https://modrinth.com/mod/zfastnoise) (Modrinth CDN, SHA-512 pinned) | MPL-2.0 | Vanilla Worldgen optimization mod |
| **FerriteCore** 8.2.0-fabric | [modrinth.com/mod/ferrite-core](https://modrinth.com/mod/ferrite-core) (Modrinth CDN, SHA-512 pinned) | MIT | Memory usage optimizations |
| **Fzzy Config** 0.7.7+1.21.11 | [modrinth.com/mod/fzzy-config](https://modrinth.com/mod/fzzy-config) (Modrinth CDN, SHA-512 pinned) | TDL M | Config API with automatic GUIs, powerful validation options, server-client sync, and more! |
| **ImmediatelyFast** 1.14.3+1.21.11-fabric | [modrinth.com/mod/immediatelyfast](https://modrinth.com/mod/immediatelyfast) (Modrinth CDN, SHA-512 pinned) | LGPL-3.0-or-later | Speed up immediate mode rendering in Minecraft |
| **Iris Shaders** 1.10.8+1.21.11-fabric | [modrinth.com/mod/iris](https://modrinth.com/mod/iris) (Modrinth CDN, SHA-512 pinned) | LGPL-3.0-only | A modern shader pack loader for Minecraft intended to be compatible with existing OptiFine shader packs |
| **Ixeris** 4.6.8+1.21.11-fabric | [modrinth.com/mod/ixeris](https://modrinth.com/mod/ixeris) (Modrinth CDN, SHA-512 pinned) | LGPL-3.0-only | Buffered raw input and threaded event polling |
| **Krypton** 0.2.10 | [modrinth.com/mod/krypton](https://modrinth.com/mod/krypton) (Modrinth CDN, SHA-512 pinned) | LGPL-3.0-only | A mod to optimize the Minecraft networking stack |
| **Language Reload** 1.7.7+1.21.11 | [modrinth.com/mod/language-reload](https://modrinth.com/mod/language-reload) (Modrinth CDN, SHA-512 pinned) | MIT | Reduces load times and adds fallbacks for languages |
| **Lithium** mc1.21.11-0.21.4-fabric | [modrinth.com/mod/lithium](https://modrinth.com/mod/lithium) (Modrinth CDN, SHA-512 pinned) | LGPL-3.0-only | No-compromises game logic optimization mod, useful for both single-player games and multi-player servers. |
| **Mod Menu** 17.0.1 | [modrinth.com/mod/modmenu](https://modrinth.com/mod/modmenu) (Modrinth CDN, SHA-512 pinned) | MIT | Adds a mod menu to view the list of mods you have installed. |
| **ModernFix-mVUS** 5.26.3-build.2 | [modrinth.com/mod/modernfix-mvus](https://modrinth.com/mod/modernfix-mvus) (Modrinth CDN, SHA-512 pinned) | LGPL-3.0-only | A fork of ModernFix that adds minor version update support. |
| **More Culling** 1.6.2 | [modrinth.com/mod/moreculling](https://modrinth.com/mod/moreculling) (Modrinth CDN, SHA-512 pinned) | GPL-3.0-only | A mod that changes how multiple types of culling are handled in order to improve performance |
| **quick pack** fabric-1.5.1+1.21.11 | [modrinth.com/mod/quick-pack](https://modrinth.com/mod/quick-pack) (Modrinth CDN, SHA-512 pinned) | MIT | Optimize datapack / resourcepack zip file loading times |
| **Dynamic FPS** 3.11.6 | [modrinth.com/mod/dynamic-fps](https://modrinth.com/mod/dynamic-fps) (Modrinth CDN, SHA-512 pinned) | MIT | Lowers frame rate and memory use when the game is unfocused or minimised |
| **ScalableLux** 0.1.6+fabric.c25518a | [modrinth.com/mod/scalablelux](https://modrinth.com/mod/scalablelux) (Modrinth CDN, SHA-512 pinned) | LGPL-3.0-only | A Fabric mod based on Starlight that improves the performance of light updates in Minecraft. |
| **Shield Fixes** 2.0.4+1.21.11 | [modrinth.com/mod/complete-shield-fixes](https://modrinth.com/mod/complete-shield-fixes) (Modrinth CDN, SHA-512 pinned) | MIT | Resolves issues with shield sounds and corrects the animation glitch where the player's shield doesn't display blocking properly. |
| **Shulker Box Tooltip** 5.2.16+1.21.11-fabric | [modrinth.com/mod/shulkerboxtooltip](https://modrinth.com/mod/shulkerboxtooltip) (Modrinth CDN, SHA-512 pinned) | MIT | View the contents of shulker boxes from your inventory |
| **Sodium** mc1.21.11-0.8.14-fabric | [modrinth.com/mod/sodium](https://modrinth.com/mod/sodium) (Modrinth CDN, SHA-512 pinned) | Polyform Shield 1.0.0 | A high-performance rendering engine replacement for Minecraft, which greatly improves frame rates and reduces micro-stutter. |
| **Sodium Extra** mc1.21.11-0.9.4+fabric | [modrinth.com/mod/sodium-extra](https://modrinth.com/mod/sodium-extra) (Modrinth CDN, SHA-512 pinned) | LGPL-3.0-only | The extra video settings Sodium leaves out - per-particle, sky, fog, animation and FPS-counter options. |
| **Reese's Sodium Options** mc1.21.11-2.2.4+fabric | [modrinth.com/mod/reeses-sodium-options](https://modrinth.com/mod/reeses-sodium-options) (Modrinth CDN, SHA-512 pinned) | MIT | A cleaner, tabbed, searchable Video Settings screen for Sodium (and Sodium Extra). |
| **Status Effect Timer** 2.0.0+1.21.6 | [modrinth.com/mod/statuseffecttimer](https://modrinth.com/mod/statuseffecttimer) (Modrinth CDN, SHA-512 pinned) | LGPL-3.0-only | Overlay a timer on the Vanilla status effect HUD icons |
| **Text Placeholder API** 2.8.2+1.21.10 | [modrinth.com/mod/placeholder-api](https://modrinth.com/mod/placeholder-api) (Modrinth CDN, SHA-512 pinned) | LGPL-3.0-only | Placeholder and Text manipulation library for your Minecraft mods. |
| **ThreatenGL** 2.0.4-release.10 | [modrinth.com/mod/threatengl](https://modrinth.com/mod/threatengl) (Modrinth CDN, SHA-512 pinned) | LGPL-3.0-only | Threatens Minecraft to use modern versions of OpenGL |
| **WalksyLib** 0.9.992+1.21.11 | [modrinth.com/mod/walksylib](https://modrinth.com/mod/walksylib) (Modrinth CDN, SHA-512 pinned) | MIT | A config / utility library for my mods |
| **YetAnotherConfigLib (YACL)** 3.8.2+1.21.11-fabric | [modrinth.com/mod/yacl](https://modrinth.com/mod/yacl) (Modrinth CDN, SHA-512 pinned) | LGPL-3.0-or-later | A builder-based configuration library for Minecraft! |

Considered and **left out**: EntityCulling (its tr7zw Protective License forbids use for a commercial advantage), Better Resolution, Health Indicator and Xaero's World Map (All Rights Reserved), InputOptimizer (declares itself incompatible with Ixeris).

### 2b. Forge 1.8.9 profiles: Replay Mod and the FFmpeg video encoder

Both are **off until the player turns them on**, and both are downloaded from their authors' own release, checked against a pinned size and hash, and never rehosted, modified or bundled into a SourClient download. Replay Mod is switched on per profile on the Profiles page (`Forge189ExtraMods.java`); FFmpeg is fetched by the game the first time Clips is turned on or Replay Mod is present (`SourFfmpeg.java`), into `<data folder>/tools/ffmpeg-9.0.2/` with its LICENSE beside it, and is only ever started as a separate program.

| Component | Source | License / terms | Notes |
|---|---|---|---|
| **Replay Mod** 1.8.9-2.6.24 by CrushedPixel and johni0702 | [modrinth.com/mod/replaymod](https://modrinth.com/mod/replaymod) (Modrinth CDN, SHA-512 pinned); source [github.com/ReplayMod/ReplayMod](https://github.com/ReplayMod/ReplayMod) | GPL-3.0-or-later | Records games and replays them with a free camera, camera paths and video export. Unmodified; SourClient only adds a Replays button that opens its own replay list. |
| **FFmpeg** 9.0.2 "essentials" Windows build by Gyan Doshi | [github.com/GyanD/codexffmpeg](https://github.com/GyanD/codexffmpeg/releases/tag/9.0.2) (SHA-256 pinned); FFmpeg source [ffmpeg.org](https://ffmpeg.org/download.html) | GPL-3.0 (this build includes libx264) | Encodes Clips and Replay Mod's video export. Run as its own process; nothing in SourClient links against it. |

### 2c. Fabric 26.3 profiles on Apple chip Macs: Ciderlight

On a Mac with an Apple chip, a 26.3 profile also gets Ciderlight, which draws the game with Apple Metal. The launcher downloads the author's own jar from the project's GitHub release when the player launches, checks it against a pinned size and SHA-256 (`launcher-rs/src/registry.rs`, `CIDERLIGHT`), and refuses a jar that does not match. It is unmodified and is never rehosted or bundled into a SourClient download. Windows, Linux and Intel Macs never download it.

| Component | Source | License | What it does |
|---|---|---|---|
| **Ciderlight** 0.1.17 by Richard Qi | [github.com/riccqi/ciderlight](https://github.com/riccqi/ciderlight/releases/tag/v0.1.17) (GitHub release, SHA-256 pinned) | Apache-2.0 (its LICENSE and NOTICE ship inside the jar) | A native Apple Metal rendering backend for Minecraft 26.3 on macOS 14 or newer. On a Mac it cannot run on, it turns itself off and the game uses its normal renderer. |

## 3. Components deliberately NOT distributed

| Component | Status | License basis | Verdict |
|---|---|---|---|
| **OptiFine** | The launcher does **not** ship OptiFine. `BundledModpackService.java` only copies "locally obtained OptiFine jars" that the user has placed in `bundled-mods/<pack>/optifine/` themselves, and the generated `modpack-info.txt` instructs the user to obtain it locally. | [OptiFine Copyright](https://optifine.net/copyright): the mod "may not be placed on any web site or otherwise distributed publicly without advance written permission"; use permitted only "in its unaltered, unedited form". Community guidance confirms modpack inclusion is not permitted ([OptiDocs license page](https://optifine.readthedocs.io/license.html), [sp614x issue #2982](https://github.com/sp614x/optifine/issues/2982)). | **Never bundled.** Users supply their own OptiFine jar (drop-in), or get it from https://optifine.net/downloads. SourClient does not auto-download, scrape, or rehost OptiFine, out of respect for the author's no-redistribution license and ad-supported download. |
## 4. Backend (server-side only, not distributed to users)

| Component | License | Notes |
|---|---|---|
| **Express** (and its transitive deps) | MIT (per [npm express](https://www.npmjs.com/package/express)) | Server-side use only; MIT imposes no obligations for network use. Keep `package-lock.json` for provenance. |
| **Node.js** | MIT-style Node license | Server-side use only. |

## 5. Online services SourClient talks to at runtime

| Service | Purpose | Governing terms |
|---|---|---|
| Microsoft/Xbox/Mojang auth (`login.microsoftonline.com`, Xbox Live, `sessionserver.mojang.com`) | Device-code sign-in; join-server handshake used by the SourClient backend for identity proof | Microsoft Services Agreement; [Minecraft EULA](https://www.minecraft.net/en-us/eula) |
| Hypixel Public API | Optional stats overlays (user supplies their own API key) | [Hypixel API Policy](https://developer.hypixel.net/policies/) — caching required, no de-anonymization of nicked players, no tracking of specific players |
| Urchin (Coral API, `api.urchin.gg`) | Optional cheater-tag overlay (opt-in, user supplies their own API key) | Urchin's own terms; feature is default-off |
| SourClient backend (`sourclient.com`) | Cloak sync + entitlements | [Terms of Use](https://sourclient.com/terms), [Privacy Policy](https://sourclient.com/privacy) |

## 6. Third-party marks referred to on this website

The features page carries a table comparing SourClient with three other Minecraft clients, and
shows each one's name and logo so readers can tell at a glance which products are being compared.
Those marks belong to their owners and are used here for identification only, which is the sole
purpose they serve on that page.

| Mark | Owner | How SourClient uses it |
|---|---|---|
| **Lunar Client** | Moonsworth, LLC | Named and shown in the features comparison table and its heading, to identify the product being compared. No code, assets, or brand files from Lunar Client are bundled, modified, or redistributed. |
| **Badlion Client** | Badlion / Bidon Global Ltd | As above. |
| **Dawn** (successor to Feather Client) | InPvP Inc. | As above. |
| **Minecraft**, **Mojang** | Mojang Synergies AB / Microsoft | Named to describe what SourClient runs. SourClient is not an official Minecraft product and is not approved by or associated with Mojang or Microsoft. |
| **Hypixel** | Hypixel Inc. | Named to describe which server the optional stats features work with. Not affiliated with or endorsed by Hypixel. |

**SourClient is not affiliated with, endorsed by, sponsored by, or in any way officially connected
to any of the above.** Comparison claims describe publicly documented feature sets at the time of
writing and are stated as accurately as we can establish. If you own one of these marks and want
your logo or name removed from the comparison, email `contact@sourclient.com` and we will take it
down; we will not argue about it.

---

*Maintained by SourClient — contact@sourclient.com. If you are a rights holder and believe
something here is mis-stated or infringing, email us and we will respond promptly.*
