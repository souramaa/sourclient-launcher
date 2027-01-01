//! The core-mod registry (`state.coreMods`): its default rows and seeding, the editor's JSON in and out, and
//! validation, with the pin tables it owns (the 1.21.11 perf mods, the 1.8.9 extras, the Mac rows). The
//! launch seeds its registry from here.
//!
//! A row is read with its defaults filled in (`Row::from`): a blank source type reads as `artifact_url`, a
//! blank loader as `forge`, a blank display name as the id, and so on. `Row::to_value` writes the keys in the
//! same order state.json already uses.

use crate::jjson::{self, J};
use serde_json::{json, Value};

pub const PERF_PREFIX: &str = "perf12111-";
/// `ModernPerfMods.ID_PREFIX_263`: the same mods on 26.3, each pinned to its own 26.3 file.
pub const PERF_PREFIX_263: &str = "perf263-";
const PERF_MC_263: &str = "26.3";
pub const EXTRA_PREFIX: &str = "extra189-";
const PERF_MC: &str = "1.21.11";
const EXTRA_MC: &str = "1.8.9";
const EXTRA_DEFAULT_ON_MARK: &str = "on by default since 30-10";

pub struct PerfPin {
    pub slug: &'static str,
    pub title: &'static str,
    pub licence: &'static str,
    pub library: bool,
    pub enabled_by_default: bool,
    pub version: &'static str,
    pub size: i64,
    pub url: &'static str,
    pub sha512: &'static str,
    pub description: &'static str,
    pub dependencies: &'static [&'static str],
}

macro_rules! pin {
    ($slug:expr, $title:expr, $lic:expr, $lib:expr, $on:expr, $ver:expr, $size:expr, $url:expr, $sha:expr, $desc:expr, [$($dep:expr),*]) => {
        PerfPin { slug: $slug, title: $title, licence: $lic, library: $lib, enabled_by_default: $on, version: $ver, size: $size,
                  url: $url, sha512: $sha, description: $desc, dependencies: &[$($dep),*] }
    };
}

/// The 1.21.11 perf mods, libraries first.
pub static PERF_PINS: &[PerfPin] = &[
    pin!("fabric-api", "Fabric API", "Apache-2.0", true, true, "0.141.7+1.21.11", 2426111,
        "https://cdn.modrinth.com/data/P7dR8mSH/versions/aBAd8A8F/fabric-api-0.141.7%2B1.21.11.jar",
        "23758d496268e905b228311dd61fe1c5409323f5ae703d618bce47f50553d1bd882aec218a831079ebf98702646a5f1e12a2c50746a6a1e04c0ddccd8f267487",
        "Lightweight and modular API providing common hooks and intercompatibility measures utilized by mods using the Fabric toolchain.", []),
    pin!("fabric-language-kotlin", "Fabric Language Kotlin", "Apache-2.0", true, true, "1.14.4+kotlin.2.5.0", 8344584,
        "https://cdn.modrinth.com/data/Ha28R6CL/versions/5gm6MHc3/fabric-language-kotlin-1.14.4%2Bkotlin.2.5.0.jar",
        "abba59557a24f1a8d01d5d34106bea4ab3af5e20a3329ca09ec838247105eacdcadf8c6bbf8c94a7849623df6b28efab17dd6fbe3729a57c83af982db6e9aac7",
        "This is a mod that enables usage of the Kotlin programming language for Fabric mods.", []),
    pin!("cloth-config", "Cloth Config API", "LGPL-3.0-only", true, true, "21.11.169+fabric", 1149266,
        "https://cdn.modrinth.com/data/9s6osm5g/versions/H5PKdRcX/cloth-config-21.11.169-fabric.jar",
        "c3be6c1c8a94c69a888b5694e88dfece1e4512944bc32b7ca03f9ff0dbff056c52794598348b661064e68443e973647db76536431c11322a9d66875105ae4d0d",
        "Configuration Library for Minecraft Mods", []),
    pin!("yacl", "YetAnotherConfigLib (YACL)", "LGPL-3.0-or-later", true, true, "3.8.2+1.21.11-fabric", 1126948,
        "https://cdn.modrinth.com/data/1eAoo2KR/versions/pHWDw3Vc/yet_another_config_lib_v3-3.8.2%2B1.21.11-fabric.jar",
        "392db7d471030cca27483ecf58c626a14cd73d71a18afe6d4173c6b030948b8a925b36e708d4cc2c897dfa3f20a7f23b999fc18aa6d36c156da29037601153ac",
        "A builder-based configuration library for Minecraft!", ["perf12111-fabric-api"]),
    pin!("fzzy-config", "Fzzy Config", "LicenseRef-TDL-M", true, true, "0.7.7+1.21.11", 2393199,
        "https://cdn.modrinth.com/data/hYykXjDp/versions/5SSZmpdx/fzzy_config-0.7.7%2B1.21.11.jar",
        "4831d81b938eb379fffc355af19e24316cb8eb883daed7abedcdfa7d5a9392ca931b6b930b493fc9b4e4c4b16610b8079a53b561f15070312c697611743ef5b4",
        "Config API with automatic GUIs, powerful validation options, server-client sync, and more!", ["perf12111-fabric-api", "perf12111-fabric-language-kotlin"]),
    pin!("placeholder-api", "Text Placeholder API", "LGPL-3.0-only", true, true, "2.8.2+1.21.10", 268662,
        "https://cdn.modrinth.com/data/eXts2L7r/versions/qxjzQ9xY/placeholder-api-2.8.2%2B1.21.10.jar",
        "507ab10b7938dcd14d33121b8462649bdbe575cef248e917dfdf7566078ab5d0195ca1add95eae4863de3f652eb56db0a8669a67d5b5344e094d086f9dab5a08",
        "Placeholder and Text manipulation library for your Minecraft mods.", []),
    pin!("walksylib", "WalksyLib", "MIT", true, true, "2.0.12+1.21.11", 2082506,
        "https://cdn.modrinth.com/data/7P86n6Vg/versions/rmyD3CZv/WalksyLib-2.0.12%2B1.21.11.jar",
        "c2acf3197599a52809f66cc354e4e35cfbb954fb3ded9a40f41a98ad95192c54432ffc6f262fd469511a77b0e4e39c755c51dabdb042d323a671d9f1805c05e8",
        "A config / utility library for my mods", ["perf12111-fabric-api"]),
    pin!("sodium", "Sodium", "LicenseRef-Polyform-Shield-1.0.0", false, true, "mc1.21.11-0.8.14-fabric", 1909150,
        "https://cdn.modrinth.com/data/AANobbMI/versions/rkdTcxoT/sodium-fabric-0.8.14%2Bmc1.21.11.jar",
        "04c43f9e8534b87a52c42ffd51b0e344d4ef92dc9cc52da33d13af6a18bf74b05380d2027f1e0db982698d0aff274c42741c1e21b313b0cd75ed3af005fc98d9",
        "A high-performance rendering engine replacement for Minecraft, which greatly improves frame rates and reduces micro-stutter.", []),
    pin!("sodium-extra", "Sodium Extra", "LGPL-3.0-only", false, true, "mc1.21.11-0.9.4+fabric", 471588,
        "https://cdn.modrinth.com/data/PtjYWJkn/versions/oqoegXMw/sodium-extra-fabric-0.9.4%2Bmc1.21.11.jar",
        "65d1c245ffc89efd8a3c9412efd4f11c2d365be2c15ec8a5edb8da4b9bca5537dea62bf0fd04462c34e2f785a9b3980b54d506a377bdb6f263a177b1d0e06edc",
        "The extra video settings Sodium leaves out - per-particle, sky, fog, animation and FPS-counter options.", ["perf12111-sodium"]),
    pin!("reeses-sodium-options", "Reese's Sodium Options", "MIT", false, true, "mc1.21.11-2.2.4+fabric", 258250,
        "https://cdn.modrinth.com/data/Bh37bMuy/versions/ffpCc8nY/reeses-sodium-options-fabric-2.2.4%2Bmc1.21.11.jar",
        "224e324effcaa03a38582b05c09cbd79a5922e916888b45849d966a6a7f30a7be18a8cc2ea09f44e79e6ea1a8d143a28c3cbfafdb398025b48ab1a1a7d71fd49",
        "A cleaner, tabbed, searchable Video Settings screen for Sodium (and Sodium Extra).", ["perf12111-sodium"]),
    pin!("lithium", "Lithium", "LGPL-3.0-only", false, true, "mc1.21.11-0.21.4-fabric", 900462,
        "https://cdn.modrinth.com/data/gvQqBUqZ/versions/Ow7wA0kG/lithium-fabric-0.21.4%2Bmc1.21.11.jar",
        "f14a5c3d2fad786347ca25083f902139694f618b7c103947f2fd067a7c5ee88a63e1ef8926f7d693ea79ed7d00f57317bae77ef9c2d630bf5ed01ac97a752b94",
        "No-compromises game logic optimization mod, useful for both single-player games and multi-player servers.", []),
    pin!("ferrite-core", "FerriteCore", "MIT", false, true, "8.2.0-fabric", 80138,
        "https://cdn.modrinth.com/data/uXXizFIs/versions/Ii0gP3D8/ferritecore-8.2.0-fabric.jar",
        "3210926a82eb32efd9bcebabe2f6c053daf5c4337eebc6d5bacba96d283510afbde646e7e195751de795ec70a2ea44fef77cb54bf22c8e57bb832d6217418869",
        "Memory usage optimizations", []),
    pin!("immediatelyfast", "ImmediatelyFast", "LGPL-3.0-or-later", false, true, "1.14.3+1.21.11-fabric", 302709,
        "https://cdn.modrinth.com/data/5ZwdcRci/versions/4EwhsTu7/ImmediatelyFast-Fabric-1.14.3%2B1.21.11.jar",
        "2564cb28259352c3aa5759aceca62667de08a7860a40910dad40a043af851a074b2d75cef50b9fa6f1971febb3a5ecebe4067cbd4b60e63ef711b85f4bc21407",
        "Speed up immediate mode rendering in Minecraft", []),
    pin!("modernfix-mvus", "ModernFix-mVUS", "LGPL-3.0-only", false, true, "5.26.3-build.2", 630900,
        "https://cdn.modrinth.com/data/TjSm1wrD/versions/QrRIY2rV/modernfix-5.26.3-build.2.jar",
        "81c991b1ab4e13a68cf79c25cd39cd3073348907ec002745c030d6a5d26fe5abd6eab1d35325e66acccdada2b78786c742581bd92e4e8ad9f3a424a0e98fe006",
        "A fork of ModernFix that adds minor version update support.", []),
    pin!("krypton", "Krypton", "LGPL-3.0-only", false, true, "0.2.10", 270195,
        "https://cdn.modrinth.com/data/fQEb0iXm/versions/O9LmWYR7/krypton-0.2.10.jar",
        "4dcd7228d1890ddfc78c99ff284b45f9cf40aae77ef6359308e26d06fa0d938365255696af4cc12d524c46c4886cdcd19268c165a2bf0a2835202fe857da5cab",
        "A mod to optimize the Minecraft networking stack", []),
    pin!("moreculling", "More Culling", "GPL-3.0-only", false, true, "1.6.2", 340975,
        "https://cdn.modrinth.com/data/51shyZVL/versions/wOzykoLV/moreculling-fabric-1.21.11-1.6.2.jar",
        "58cec88e84835c543d8604411f89a0984abe51f0332860354355ede290d2442fc33a86ecda1766e0b1a82ba4edfab27f3c9f6855c0af3234e200218b892756f2",
        "A mod that changes how multiple types of culling are handled in order to improve performance", ["perf12111-cloth-config"]),
    pin!("better-block-entities", "Better Block Entities", "LGPL-3.0-or-later", false, true, "1.3.4+mc1.21.11", 243720,
        "https://cdn.modrinth.com/data/ONZm0H7Y/versions/VTUyYQyY/bbe-fabric-1.3.4%2Bmc1.21.11.jar",
        "1c8a513af8d9694cf9c41765cb8359aa3680ba9a1b8806d99c472ae325597db2c493a0389e602e3cf07b33c938b35012192504d5775c9cd3f308ab8c16376280",
        "A Minecraft optimization mod for Fabric-Sodium that improves framerates by improving block entity rendering via a hybrid renderer", ["perf12111-sodium"]),
    pin!("ixeris", "Ixeris", "LGPL-3.0-only", false, true, "4.6.8+1.21.11-fabric", 776897,
        "https://cdn.modrinth.com/data/p8RJPJIC/versions/vdJXGhKj/Ixeris-4.6.8%2B1.21.11-fabric.jar",
        "3fcdbf895e0ccbd5cb74ed2cc26ca274240c6502e0cc74e0c597ed7abdf1c259e6a64b3aa53c35058207de0a59a593bd126f731e08101dfba5c0907b6848ecf8",
        "Buffered raw input and threaded event polling", []),
    pin!("threatengl", "ThreatenGL", "LGPL-3.0-only", false, true, "2.0.4-release.10", 51960,
        "https://cdn.modrinth.com/data/RSFrpoou/versions/nK30v84J/threatengl-fabric-2.0.4-release.10.jar",
        "4090d3929edbbaba8c441040395a5378978e34be4f356101d0988301d808ab5c29c8191d70c0a92ec9bc177ac7680316d8a7b3e280d432315069b64d81b68b34",
        "Threatens Minecraft to use modern versions of OpenGL", []),
    pin!("scalablelux", "ScalableLux", "LGPL-3.0-only", false, false, "0.1.6+fabric.c25518a", 182846,
        "https://cdn.modrinth.com/data/Ps1zyz6x/versions/PV9KcrYQ/ScalableLux-0.1.6%2Bfabric.c25518a-all.jar",
        "729515c1e75cf8d9cd704f12b3487ddb9664cf9928e7b85b12289c8fbbc7ed82d0211e1851375cbd5b385820b4fedbc3f617038fff5e30b302047b0937042ae7",
        "Moves light updates off the main thread and spreads them across your CPU cores (async lighting, based on Starlight).", []),
    pin!("c2me-fabric", "Concurrent Chunk Management Engine (Fabric)", "MIT", false, false, "0.3.6.0.0", 4687147,
        "https://cdn.modrinth.com/data/VSNURh3q/versions/olrVZpJd/c2me-fabric-mc1.21.11-0.3.6.0.0.jar",
        "c9b11100572fb71c3080ff11b011467624e8013b9942aade09a5c77eb62b3289667bad70501ddea8f35deb0a5d26884b79f76d4ed112d32342471ca7384b788a",
        "A Fabric mod designed to improve the chunk performance of Minecraft.", []),
    pin!("zfastnoise", "Fast Noise", "MPL-2.0", false, true, "1.0.40+1.21.11", 476871,
        "https://cdn.modrinth.com/data/OnlVIpq5/versions/Bmx6DadQ/zfastnoise-1.0.40%2B1.21.11.jar",
        "3e4cb7db316851f686bbc1c309467f2460c524b314fd259b18a1302cc5334f072b52a7f7cab08ee59243902bee06a8e667bb1b0b4305046b0ce3cb7bd16a1076",
        "Vanilla Worldgen optimization mod", []),
    pin!("alternate-current", "Alternate Current", "MIT", false, true, "mc1.21.11-1.9.0", 52557,
        "https://cdn.modrinth.com/data/r0v8vy1s/versions/XdouG8YV/alternate-current-mc1.21.11-1.9.0.jar",
        "6c6f9411fad87f5ad04648fe47946764bce5f9121af2155aa2be7731e52b11e9150ac2de1657e0407ecc4cf1c373ef605b4de020aa71db32ba051bf88aec2535",
        "An efficient and non-locational redstone dust implementation", []),
    pin!("quick-pack", "quick pack", "MIT", false, true, "fabric-1.5.1+1.21.11", 22515,
        "https://cdn.modrinth.com/data/pSISfJ4O/versions/mUvD2wEJ/quick-pack-fabric-1.5.1%2B1.21.11.jar",
        "a405234b6bf58038287480fe11c4f4ae63c891462f43bd6a5a9b7e205a8c956effc85a77b425039c3e367a29f9856fd5e6c24d9fbc6ce77a8548a0232c66a763",
        "Optimize datapack / resourcepack zip file loading times", []),
    pin!("debugify", "Debugify", "LGPL-3.0-only", false, true, "1.21.11+1.2", 379984,
        "https://cdn.modrinth.com/data/QwxR6Gcd/versions/eY6cliLn/debugify-1.21.11%2B1.2.jar",
        "763d64b7ae392e19384fbc5d70cfd48f6444d49ef38a43174c98406e741b305eff0bbe35652364b68a4ae489dfb376f919e9c963117633261bcd18a7f214ff74",
        "Fixes Minecraft bugs found on the bug tracker", ["perf12111-yacl", "perf12111-fabric-api"]),
    pin!("badoptimizations", "BadOptimizations", "MIT", false, true, "2.4.1", 269545,
        "https://cdn.modrinth.com/data/g96Z4WVZ/versions/Q3Dusz2j/BadOptimizations-2.4.1-1.21.11.jar",
        "ff91f1866f21a13a32d379080b8efb5d4e07577591228c1d307b34d052696c9bdcbaf7706208dfbac56abc2c29482a15edcbf11f69fc0a01e459c4c20a5c2c28",
        "Optimization mod that focuses on things other than rendering", []),
    pin!("dynamic-fps", "Dynamic FPS", "MIT", false, true, "3.11.6", 219961,
        "https://cdn.modrinth.com/data/LQ3K71Q1/versions/Fab7e5Th/dynamic-fps-3.11.6%2Bminecraft-1.21.11-fabric.jar",
        "c45652252e2176cb8e2c44dfd9032c617135a100dcf161b9e6e6717803c14d1359d0f940fa10dc1aa6ad80669983f4b9c5636c0c2953d3314e06f893f0cdc736",
        "Reduce resource usage while Minecraft is in the background, idle, or on battery.", ["perf12111-fabric-api"]),
    pin!("iris", "Iris Shaders", "LGPL-3.0-only", false, true, "1.10.8+1.21.11-fabric", 2807718,
        "https://cdn.modrinth.com/data/YL57xq9U/versions/ka9PDlsN/iris-fabric-1.10.8%2Bmc1.21.11.jar",
        "f0cad4b6af593b6fc25738c4ef5a2b346125f9693d25a0d486858e54798d2ea87b24d1497e1bb4391729d7d9e490f42771f7fb468d4e1420e372d8643f9e2055",
        "A modern shader pack loader for Minecraft intended to be compatible with existing OptiFine shader packs", ["perf12111-sodium"]),
    pin!("modmenu", "Mod Menu", "MIT", false, true, "17.0.1", 960882,
        "https://cdn.modrinth.com/data/mOgUt4GM/versions/cLkYaVuL/modmenu-17.0.1.jar",
        "cb68cc39c8da66d05a1d2054a0e7b62144881e0cdb5fd681bc4f337b1313fafac394246f4e0aa0c4b6343db9e9750250a00c1bb72689b762da685ce1ccfee51f",
        "Adds a mod menu to view the list of mods you have installed.", ["perf12111-fabric-api", "perf12111-placeholder-api"]),
    pin!("asynclogger", "Async Logger", "LGPL-3.0-only", false, true, "2.2.3+1.21.11-fabric", 596178,
        "https://cdn.modrinth.com/data/zvNzKfGF/versions/P5wu4rZ2/asynclogger-2.2.3%2B1.21.11-fabric.jar",
        "c85dca36e9f58981bac003f33e20c5d7dae425cbcb0a3f8af691cfd32f94e11905d50bae631a3d04c77a473dc22f489c6b4920394eb7c556e28996685a28cbf7",
        "Asynchronous logging and efficient filtering - the game log is written on a background thread instead of the render thread.", []),
    pin!("optipainting-reloaded", "OptiPainting Reloaded", "LGPL-3.0-or-later", false, true, "1.1.0+1.21.10", 42642,
        "https://cdn.modrinth.com/data/CrZpD5qF/versions/ngL4DlnN/OptiPainting-1.1.0%2B1.21.10.jar",
        "18e603ae88ff0b5f1b25c56a44526e29cd8b833aaaadd81afb668301fb2a3a6d745665f3e0ab2cc422a61cac52b50fef2dba0a8629b2dca43faf4733b7032d53",
        "Optimized painting rendering for modern Minecraft.", []),
    pin!("fastquit", "FastQuit", "MIT", false, true, "3.1.3+mc1.21.11", 61123,
        "https://cdn.modrinth.com/data/x1hIzbuY/versions/ip2tVKLp/fastquit-3.1.3%2Bmc1.21.11.jar",
        "29f080e82b58833cc2bb6af677c7b49825dbfeee8340d6952aadacbf83a3f5cdb71e2d1145b0e60f7454274577930c3600f3fe8a6f95cb5a423fa6f80d409a01",
        "Lets you return to the title screen early while your world is still saving in the background.", ["perf12111-cloth-config", "perf12111-fabric-api"]),
    pin!("language-reload", "Language Reload", "MIT", false, true, "1.7.7+1.21.11", 77177,
        "https://cdn.modrinth.com/data/uLbm7CG6/versions/rJRsdV10/language-reload-1.7.7%2B1.21.11.jar",
        "9524eac303b875382fabba4ae15e70408c668daa3ed9ffbee2a538b57c55e890a178d36899cfc369c20c8f19a7aaa6b07b8f5dd83f346ed5e78122bcb3b20198",
        "Reduces load times and adds fallbacks for languages", ["perf12111-fabric-api"]),
    pin!("appleskin", "AppleSkin", "Unlicense", false, true, "3.0.8+mc1.21.11", 180107,
        "https://cdn.modrinth.com/data/EsAfCjCV/versions/59ti1rvg/appleskin-fabric-mc1.21.11-3.0.8.jar",
        "d32206cb8d6fac7f0b579f7269203135777283e1639ccb68f8605e9f5469b5b54305fd36ba82c64b48b89ae4f1a38501bfb5827284520c3ec622d95edcfa34de",
        "Food/hunger-related HUD improvements", ["perf12111-fabric-api"]),
    pin!("shulkerboxtooltip", "Shulker Box Tooltip", "MIT", false, true, "5.2.16+1.21.11-fabric", 389259,
        "https://cdn.modrinth.com/data/2M01OLQq/versions/rZovgkWT/shulkerboxtooltip-fabric-5.2.16%2B1.21.11.jar",
        "98cd0950adafa086201d4595e558c15697ba1c9eda1b47c30803081ae48e2594e74cae5b743b3283990fa9d0da6caab87958bf2e97125bc3cb9107f6ab6f1882",
        "View the contents of shulker boxes from your inventory", ["perf12111-fabric-api"]),
    pin!("complete-shield-fixes", "Shield Fixes", "MIT", false, true, "2.1.0+1.21.11", 19388,
        "https://cdn.modrinth.com/data/HfLFMeJe/versions/U0KdeHqo/ShieldFixes-2.1.0%2B1.21.11.jar",
        "8480360ff8c504164df4bab02f9f16632d906f239be0b268834079f0903356bf3c71ed580af728cfa1ca2cecbfde1c0c11ccf86f9b04363458f7e08ccd4b1745",
        "Resolves issues with shield sounds and corrects the animation glitch where the player's shield doesn't display blocking properly.", ["perf12111-walksylib"]),
    pin!("statuseffecttimer", "Status Effect Timer", "LGPL-3.0-only", false, true, "2.0.0+1.21.6", 15449,
        "https://cdn.modrinth.com/data/T9FDHbY5/versions/bARFUUiZ/statuseffecttimer-2.0.0%2B1.21.6.jar",
        "c5531fde368e3b9fa0e74aa5aa36a04696a7fe448caaef27bde0002a4101a324c28aa6e575f613ea924ab470775ba75c395cefbebb0fc3235964ee2e8068bca5",
        "Overlay a timer on the Vanilla status effect HUD icons", []),
];

/// One pinned 1.8.9 extra mod (Replay Mod), offered where the machine offers replays.
pub struct ExtraPin {
    pub slug: &'static str,
    pub title: &'static str,
    pub licence: &'static str,
    pub forge_mod_id: &'static str,
    pub version: &'static str,
    pub size: i64,
    pub url: &'static str,
    pub sha512: &'static str,
    pub description: &'static str,
}

pub static REPLAYMOD: ExtraPin = ExtraPin {
    slug: "replaymod",
    title: "Replay Mod",
    licence: "GPL-3.0-or-later",
    forge_mod_id: "replaymod",
    version: "1.8.9-2.6.24",
    size: 16960989,
    url: "https://cdn.modrinth.com/data/Nv2fQJo5/versions/BBUuSZWF/replaymod-1.8.9-2.6.24.jar",
    sha512: "0b9c752846349027e3e45571c6acea98baced8042ef2afaf18ce72a091e7e55bc4b2a3d441da290e2651b14ed9573ba013d29b1a2d7549047c28f1cf14c58051",
    description: "Records your games so you can rewatch them from any angle: free camera, camera paths, slow motion, and export to a video. By CrushedPixel and johni0702. Open replays from Replays on the main menu, the Esc menu, Multiplayer or Singleplayer; what it records is set in Replay in the in-game mods.",
};

/// Mac-only rows.
pub const MAC_PREFIX: &str = "mac263-";
const MAC_MC: &str = "26.3";
/// In the saved row's notes once its "off by default" has been applied (same idea as [`EXTRA_DEFAULT_ON_MARK`]).
const MAC_DEFAULT_OFF_MARK: &str = "off by default since 20-12";

/// One Mac-only third-party mod, pinned to a GitHub release asset by GitHub's own SHA-256 digest.
pub struct MacPin {
    pub slug: &'static str,
    pub title: &'static str,
    pub licence: &'static str,
    pub version: &'static str,
    pub size: i64,
    pub url: &'static str,
    pub sha256: &'static str,
    pub description: &'static str,
}

/// OFF by default: 26.3 on Vulkan (MoltenVK) with Sodium beat it on the M5 Air, and Sodium cannot run
/// beside it, so a Mac missed every Sodium speed-up. Standing 340-342 fps / 1% low 231-242 against 301 / 147, flying
/// 312-315 / 120-134 against 295 / 95.
///
/// Ciderlight (Richard Qi, Apache-2.0): a native Apple Metal backend for 26.3. It puts Metal first in
/// `PreferredGraphicsApi.getBackendsToTry` and falls back to vanilla's backends by itself on an Intel Mac or
/// macOS < 14, so installing it never stops a game starting; `-Dciderlight.disable=true` turns it off.
/// ⚠ `breaks: sodium` - fine while 26.3 has no perf pins (`PERF_MC` is 1.21.11). If 26.3 ever gets Sodium, this
/// row must win on a Mac or Fabric refuses to start. ⚠ Its mixins are `defaultRequire: 1`: a Sour 26.3 mixin that
/// redirects/overwrites `GameRenderer.renderLevel()` / `applyPostEffects()`, `Camera.isDetached()` in
/// `LevelExtractor.extractVisibleEntities`, or `EntityRenderDispatcher.submit` in `LevelRenderer.submitEntities`
/// crashes the game at start on every Mac.
pub static CIDERLIGHT: MacPin = MacPin {
    slug: "ciderlight",
    title: "Ciderlight (Metal renderer)",
    licence: "Apache-2.0",
    version: "0.1.17",
    size: 330845,
    url: "https://github.com/riccqi/ciderlight/releases/download/v0.1.17/ciderlight-0.1.17.jar",
    sha256: "386ba7855e161bbc540c98c05ae8639feeb7c361e06b101c10cdef01fa857839",
    description: "Draws the game with Apple Metal instead of OpenGL on Apple chip Macs (macOS 14 or newer), for much higher fps. By Richard Qi. Falls back to the normal renderer by itself on a Mac it does not support.",
};

/// An Apple chip Mac. A universal .app runs the aarch64 slice there, so this is decided per slice at build time.
pub const fn mac_metal_machine() -> bool {
    cfg!(all(target_os = "macos", target_arch = "aarch64"))
}

/// The Mac pin for `id`, only on a machine that gets Mac pins.
pub fn mac_pin(id: &str, mac: bool) -> Option<&'static MacPin> {
    (mac && id.strip_prefix(MAC_PREFIX) == Some(CIDERLIGHT.slug)).then_some(&CIDERLIGHT)
}

/// The config files seeded for some perf mods: id -> (file in `config/`, body).
pub fn seed_configs() -> Vec<(&'static str, &'static str, &'static str)> {
    vec![
        ("perf12111-dynamic-fps", "dynamic_fps.json", DYNAMIC_FPS_CONFIG),
        ("perf263-dynamic-fps", "dynamic_fps.json", DYNAMIC_FPS_CONFIG),
        ("perf12111-badoptimizations", "badoptimizations.txt", BAD_OPTIMIZATIONS_CONFIG),
        ("perf12111-moreculling", "moreculling.toml", MORE_CULLING_CONFIG),
        ("mac263-ciderlight", "ciderlight.properties", CIDERLIGHT_CONFIG),
    ]
}

/// Ciderlight turns its own shaders (sun shadows, water reflections, waves, waving plants, AO) on HIGH by
/// itself on an M5. Measured on an M5 Air, 26.3, 16 chunks, full Retina: shaders HIGH 53 fps (1% low 35), shaders off 307 (151),
/// Ciderlight off = Apple OpenGL 88 (61); 1.21.11 on OpenGL 237 (68). Written only when the file is absent, so the player's
/// own choice in Video Settings > Ciderlight is never overwritten. Key/values from `ShaderSetting` (off/low/high).
const CIDERLIGHT_CONFIG: &str = "# Written by Sour Client: Ciderlight's own shaders start off (about 6x the fps on an M5). Video Settings > Ciderlight turns them on.\nshaders=off\n";
pub const MORE_CULLING_ID: &str = "perf12111-moreculling";

const DYNAMIC_FPS_CONFIG: &str = "{\n    \"enabled\": true,\n    \"uncap_menu_frame_rate\": false,\n    \"idle\": { \"timeout\": 300, \"condition\": \"vanilla\" },\n    \"states\": {\n        \"hovered\": { \"frame_rate_target\": -1, \"volume_multipliers\": {} },\n        \"unfocused\": { \"frame_rate_target\": 30, \"volume_multipliers\": {}, \"show_toasts\": true },\n        \"invisible\": { \"frame_rate_target\": 0, \"volume_multipliers\": {} },\n        \"abandoned\": { \"frame_rate_target\": 10, \"volume_multipliers\": {} }\n    },\n    \"download_natives\": false\n}\n";

const BAD_OPTIMIZATIONS_CONFIG: &str = "# BadOptimizations configuration - written by Sour Client (the two renderer caches are off on purpose).\nenable_lightmap_caching: true\nlightmap_time_change_needed_for_update: 80\nenable_sky_color_caching: true\nskycolor_time_change_needed_for_update: 3\nenable_debug_renderer_disable_if_not_needed: true\nenable_particle_manager_optimization: true\nenable_toast_optimizations: true\nenable_sky_angle_caching_in_worldrenderer: true\nenable_entity_renderer_caching: false\nenable_block_entity_renderer_caching: false\nenable_entity_flag_caching: true\nenable_remove_redundant_fov_calculations: true\nenable_remove_tutorial_if_not_demo: true\nshow_f3_text: false\nignore_mod_incompatibilities: false\nignore_mod_cache_hooks: false\nlog_config: true\nconfig_version: 6\n";

const MORE_CULLING_CONFIG: &str = "version = 1\nenableSodiumMenu = true\ndontCull = []\ncloudCulling = true\nsignTextCulling = true\nrainCulling = true\nuseBlockStateCulling = true\nuseCustomItemFrameRenderer = true\nitemFrameMapCulling = true\nuseItemFrameLOD = true\nitemFrameLODRange = 11\nuseItemFrame3FaceCulling = true\nitemFrame3FaceCullingRange = 2.0\npaintingCulling = true\nleavesCullingMode = \"DEPTH\"\nleavesCullingAmount = 2\nincludeMangroveRoots = false\nendGatewayCulling = false\nbeaconBeamCulling = true\nuseOnModdedBlocksByDefault = true\n\n[modCompatibility]\nminecraft = true\n";

/// A line naming the feature in `<home>/.sourclient/dev-features.txt` (<= 4 KB).
pub fn dev_feature(home: &std::path::Path, name: &str) -> bool {
    let f = home.join(".sourclient").join("dev-features.txt");
    match std::fs::metadata(&f) {
        Ok(m) if m.is_file() && m.len() <= 4096 => {}
        _ => return false,
    }
    std::fs::read(&f)
        .map(|b| String::from_utf8_lossy(&b).lines().any(|l| jjson::java_eq_ignore_case(jjson::java_trim(l), name)))
        .unwrap_or(false)
}

pub fn perf_pin(id: &str) -> Option<&'static PerfPin> {
    PERF_PINS
        .iter()
        .find(|p| id.strip_prefix(PERF_PREFIX) == Some(p.slug))
        .or_else(|| perf_pins_263().iter().find(|p| id.strip_prefix(PERF_PREFIX_263) == Some(p.slug)))
}

/// A perf row of either family (`ModernPerfMods.isPerfId`).
pub fn is_perf_id(id: &str) -> bool {
    id.starts_with(PERF_PREFIX) || id.starts_with(PERF_PREFIX_263)
}

/// One mod's 26.3 file; title, licence, library flag, description and dependencies come from its 1.21.11 row.
struct Build263 {
    slug: &'static str,
    version: &'static str,
    size: i64,
    url: &'static str,
    sha512: &'static str,
}

macro_rules! b263 {
    ($slug:expr, $ver:expr, $size:expr, $url:expr, $sha:expr) => {
        Build263 { slug: $slug, version: $ver, size: $size, url: $url, sha512: $sha }
    };
}

/// `ModernPerfMods.BUILDS_263` (see there for what is left out on 26.3 and why: ThreatenGL, OptiPainting, Fzzy
/// Config, Fabric Language Kotlin). Sodium is 0.9.2 so Iris 1.11.7 loads (see there).
static BUILDS_263: &[Build263] = &[
    b263!("fabric-api", "0.167.0+26.3", 1849354,
        "https://cdn.modrinth.com/data/P7dR8mSH/versions/lPHkrIVF/fabric-api-0.167.0%2B26.3.jar",
        "c01532a9a46ae90f83fb57de265e884bbb46106a844e6d9db21d08d1713f360e0a987255d5d965697465fe3910798af6c5dcf64ed3d34e85064ca41b7bff3d20"),
    b263!("cloth-config", "26.3.161+fabric", 1135028,
        "https://cdn.modrinth.com/data/9s6osm5g/versions/x10ElkQ0/cloth-config-fabric-26.3.161.jar",
        "6c258fd152cc37d54d08e39a28bcf1e0bf663079f5c49dcd38d4065d9ec74b902de0c65f2bcea0525ed35e4a25da76b0f4c5e88255799e3abca3426d838f86d5"),
    b263!("yacl", "3.9.7+26.3-fabric", 1125377,
        "https://cdn.modrinth.com/data/1eAoo2KR/versions/s9SjoFu1/yet_another_config_lib_v3-3.9.7%2B26.3-fabric.jar",
        "f3957028dd31cae78f08aee3e768f61bd12c4c8423257d357bc3c1a2172047c769d37901f99775c7ffff1e5ee794025dc72738b2869cab06f1c2811841d68b24"),
    b263!("placeholder-api", "3.2.0+26.3", 254959,
        "https://cdn.modrinth.com/data/eXts2L7r/versions/lXytLqWj/placeholder-api-3.2.0%2B26.3.jar",
        "eb2bb31e51068aad2581b7864ea7b11b1209ba1c2b27551cd5837d9b312b818b73bb47c06374b46b99b73401c62c6b6c115f702c55aed6afd467ad8ad6448de4"),
    b263!("walksylib", "2.0.7+26.3", 1947954,
        "https://cdn.modrinth.com/data/7P86n6Vg/versions/cq777LFS/WalksyLib-2.0.7%2B26.3.jar",
        "08b171ef10ae4d264257b376efe5ace6c0ed9a6b82e2e742d0e4450acf8ce8aadbd576c4b8a865f81980253de3f6d7f84adf1c9d4ffe4601c6a0935e99c06fd8"),
    b263!("sodium", "mc26.3-0.9.2-fabric", 1908068,
        "https://cdn.modrinth.com/data/AANobbMI/versions/bAZQdGpg/sodium-fabric-0.9.2%2Bmc26.3.jar",
        "f3f260f204b8ce5e8777c2c73f537956755ec61f3817b0b78b5e5568e8aa40f14891f146475075109747665c7c88a45ca0ca9a8df3c68d79c58ecdaa8d8c4b93"),
    b263!("sodium-extra", "mc26.3-0.9.5+fabric", 481973,
        "https://cdn.modrinth.com/data/PtjYWJkn/versions/fs5l9Q1U/sodium-extra-fabric-0.9.5%2Bmc26.3.jar",
        "785632a8e0081a207124ad72f0862216902b89f40d4133d91b9f9553c0fe345478685630505eaba2fd6e49fdcc388414dd1ad9694cd15a0c29a8fbe0bec8d022"),
    b263!("reeses-sodium-options", "mc26.3-2.2.5+fabric", 258082,
        "https://cdn.modrinth.com/data/Bh37bMuy/versions/EfchygKx/reeses-sodium-options-fabric-2.2.5%2Bmc26.3.jar",
        "9c6f335618c1ec03cf9030cd88cdc32be5457bf4fbabd49c76ed68df53530730cf4681ec3742f2c6efbd48cb2b784f24c636977a95d78df62af1214ec5488be0"),
    b263!("lithium", "mc26.3-0.26.4-fabric", 921530,
        "https://cdn.modrinth.com/data/gvQqBUqZ/versions/Lal8mJGR/lithium-fabric-0.26.4%2Bmc26.3.jar",
        "033f85813b0bcafe848a55dd741b9b1a30685dcdf774a922507bf63716b16bfd0fc12856ffc4ca3c76a36f6dc73310a7dfdc4b6dc9e35c21a4482627b1d30b85"),
    b263!("ferrite-core", "9.0.0-fabric", 72677,
        "https://cdn.modrinth.com/data/uXXizFIs/versions/d5ddUdiB/ferritecore-9.0.0-fabric.jar",
        "d81fa97e11784c19d42f89c2f433831d007603dd7193cee45fa177e4a6a9c52b384b198586e04a0f7f63cd996fed713322578bde9a8db57e1188854ae5cbe584"),
    b263!("immediatelyfast", "1.17.1+26.3-fabric", 99586,
        "https://cdn.modrinth.com/data/5ZwdcRci/versions/3MP9UR23/ImmediatelyFast-Fabric-1.17.1%2B26.3.jar",
        "8e139589fd995bce3d485a34d92a07243964212f7ed2e4fc2f6de5b9a74d0f59b03252e7ce40c64e006cf3e21bed5de27b830d33ef048b286e041f6178ad8428"),
    b263!("modernfix-mvus", "5.27.20-build.2", 1168784,
        "https://cdn.modrinth.com/data/TjSm1wrD/versions/pa9cAfYg/modernfix-5.27.20-build.2.jar",
        "b586434056107aac4ef86e9351d66170dac65a45a1e5f8bd48fb931b3012ab2431b16476eb9c256773339e2b4c60f6f3e90a4709180f700b2aea59ff607f4243"),
    b263!("krypton", "0.3.2", 268849,
        "https://cdn.modrinth.com/data/fQEb0iXm/versions/UugdIYJw/krypton-0.3.2.jar",
        "d1d57ebd41395b75b01f130cd9503eb8d208212424a399ff9f367f50be8fbc1c6472442b33c686e777c3148f6a609520e8fb732c755157c358cb207fd4d1123a"),
    b263!("moreculling", "1.9.1", 297173,
        "https://cdn.modrinth.com/data/51shyZVL/versions/5jIORlSK/moreculling-fabric-26.3-1.9.1.jar",
        "93ae8cfe7b07391ca2966a86a60798fe7f37c2092545ed52a74d01a405b66cc5ecb236e303dc5c966a5d1ac20480e88c4f35b1d7b75a31c790a32bf58551a909"),
    b263!("better-block-entities", "1.3.9+mc26.3", 207630,
        "https://cdn.modrinth.com/data/ONZm0H7Y/versions/9VvhfLcA/bbe-fabric-1.3.9%2Bmc26.3-mod.jar",
        "dbad4387672fea686a6610ac238d0243fdbce718bed3aafc6006068bf769df2eea8f2c7189f5cb3835008f11eb9c767f1e2eaf436c67bddc17fb8607af26dd88"),
    b263!("ixeris", "4.6.11+26.3-fabric", 769078,
        "https://cdn.modrinth.com/data/p8RJPJIC/versions/mj30lAl8/Ixeris-4.6.11%2B26.3-fabric.jar",
        "f7e63c8721c200c56c860188d142699db7b5133cc6354b536660016b26345b83375d0dd14b98971e48e96faa22c261f2a30ea444fe68237064d72f2b4c4ca345"),
    b263!("scalablelux", "0.3.0-alpha.0.7+26.3", 192490,
        "https://cdn.modrinth.com/data/Ps1zyz6x/versions/Rk0njkTn/ScalableLux-fabric-mc26.3-0.3.0-alpha.0.7-all.jar",
        "22a176c9ef8b939b5692fb820e7b2f051fe8d35be3799aa27f352ffb24e3320db1463bcf5dce970d0e8a0d3cf09b7cf200b78476fb81556cb6c35f157bc616af"),
    b263!("c2me-fabric", "0.4.2-alpha.0.126+26.3", 4706917,
        "https://cdn.modrinth.com/data/VSNURh3q/versions/uJXIGMNg/c2me-fabric-mc26.3-0.4.2-alpha.0.126.jar",
        "7667ed154f2115ea8076e0a25c5850f8224c4cbe0e899f236f1cc0528a772fdb9bd0c870f065af973fcfe39ddcb1f90464cdf1ad9e2c84a30e7e5e08e730fec5"),
    b263!("alternate-current", "mc26.3-1.9.0", 52230,
        "https://cdn.modrinth.com/data/r0v8vy1s/versions/nSBWPz6x/alternate-current-mc26.3-1.9.0.jar",
        "347fa8d0338a7e113c0cde70306d05037dbf9fc1e33c476159b4f5cf7b4fce8d3798d820ebf0e0dedd8450417802cb3a030bdcbecaf509961a83b2e43a469ad5"),
    b263!("quick-pack", "fabric-1.5.2+26.3", 22047,
        "https://cdn.modrinth.com/data/pSISfJ4O/versions/yxxSBFPA/quick-pack-fabric-1.5.2%2B26.3.jar",
        "c2ed32f95b6c6fe092ffbdd132586ddcceaaed1efc233caa988c00c992c9cf8ffab81f07b26b964e8e1efff548e2619f3f49186e84a2578f31108d9f91c09f60"),
    b263!("debugify", "26.3.0.0", 355344,
        "https://cdn.modrinth.com/data/QwxR6Gcd/versions/FMaS2nZn/debugify-26.3.0.0.jar",
        "921a2f31531990df93af4099cd7bece26886b7fc38021642ae32032e435b8686a0ee208dba4eb1ed0057e6e0b3332f990fb77778781afccfe0e52d28dfb07c26"),
    b263!("badoptimizations", "3.0.1", 76190,
        "https://cdn.modrinth.com/data/g96Z4WVZ/versions/J0NMnnFn/BadOptimizations-3.0.1-26.1-4.jar",
        "e3a467a36337421a54a94c6eee8fcde6a833ee25610861501bcf82742c82d5d1750b08d06d4b95152076e18adf1064cbad187be7c7928b761c0b8805a8cd6a86"),
    b263!("dynamic-fps", "3.11.10", 189474,
        "https://cdn.modrinth.com/data/LQ3K71Q1/versions/Jwq069rR/dynamic-fps-3.11.10%2Bminecraft-26.3.0-fabric.jar",
        "7976d11411babfa3ac0c38898f26ee6192f22a4f595b637eeae3cc5185f326c0e4b9fd7d00b3d7e8d020dd861295f0df52f9a9d7c67e88946d0ba9fff4a9f894"),
    b263!("iris", "1.11.7+26.3-fabric", 2850938,
        "https://cdn.modrinth.com/data/YL57xq9U/versions/vTN4NRGW/iris-fabric-1.11.7%2Bmc26.3.jar",
        "d8d3312f77fc52a48e4a6cd836fda33669bdebcb4de0b8c0d30adc808b287330a533e0baef355cc1ce6336a26851d9775369a802a4666b7b7a6266af20088f42"),
    b263!("modmenu", "21.0.2", 864098,
        "https://cdn.modrinth.com/data/mOgUt4GM/versions/Gu63yAGP/modmenu-21.0.2.jar",
        "981670d772d33c463f817d7c93b2197ff3aad482a891795c12ce1d58f9415df436844f6ac8ebad48c15ec450e52c35964dd303aef8bcd53ff773104e0760688d"),
    b263!("asynclogger", "2.2.3+26.1.2-fabric", 584418,
        "https://cdn.modrinth.com/data/zvNzKfGF/versions/3Klv7aWV/asynclogger-2.2.3%2B26.1.2-fabric.jar",
        "b35428bb1c687d2884d92e5a69b6e29653a1ade8bbe91e709a06083214e7c90d6ce49ed6a980a1a98f5673f358eeed252f62137d7d7eef879a1c729392df8bc7"),
    b263!("fastquit", "3.1.5+mc26.2", 63310,
        "https://cdn.modrinth.com/data/x1hIzbuY/versions/ZZ5dfboC/fastquit-3.1.5%2Bmc26.2.jar",
        "cb6e3547e3fd3c6df75cfa8bf948ded35e4ed7ccb81c401184c4f02c4b0694a141c673b238605e8719b4b48d2ba90616a3b921344cde2d68b58da3e33edca477"),
    b263!("language-reload", "1.7.8+26.3", 79325,
        "https://cdn.modrinth.com/data/uLbm7CG6/versions/QVn4cccd/language-reload-1.7.8%2B26.3.jar",
        "6366596875e9fa33b6b8119d08e5c18f3514662e319a735cedc8addb00bff4cf3179f3a33533b2070c1ddd776f23e6a5f22b69d0da0589f3091f0db9eead1d43"),
    b263!("appleskin", "3.0.10+mc26.3", 180194,
        "https://cdn.modrinth.com/data/EsAfCjCV/versions/PHjDtQay/appleskin-fabric-mc26.3-3.0.10.jar",
        "17d257af419b7530aa8617c2e8c0e4bbfabcf888f26655790e0188e7957e0bcd931f85f9a4c69fd27e889dee5082cf7b2b8741a14a6ed4425e9ef4bfe13a8b8c"),
    b263!("shulkerboxtooltip", "5.4.3+26.3-fabric", 424841,
        "https://cdn.modrinth.com/data/2M01OLQq/versions/60krd8u8/shulkerboxtooltip-fabric-5.4.3%2B26.3.jar",
        "e5c5dc22e1a7eb386a3e3499ad1ea0571f9992554d4bb023dc12b3a989e2389b65d4be337199ca842b6d194801f2340bcd976007eb4ab7440a3bdec4a0fbabf3"),
    b263!("complete-shield-fixes", "2.1.0+26.3", 20083,
        "https://cdn.modrinth.com/data/HfLFMeJe/versions/jGIpa9ET/ShieldFixes-2.1.0%2B26.3.jar",
        "16a85555235357c0c71b3106a236d53871a03d5560db060a7756d83e5cd05ab5da5a22b8e7bf81d8107fd2e62e2e7843832aa9fd64864cb6ac8a93f857293b5c"),
    b263!("statuseffecttimer", "2.0.0+26.3", 14952,
        "https://cdn.modrinth.com/data/T9FDHbY5/versions/NfHPutHW/statuseffecttimer-2.0.0%2B26.3.jar",
        "7dc22d4295a6733eb7d2578e42d490c2d475c1632ff6d5a6b5a9640cca762a42db8035b0f11e9feec770e9d13e8e60a30debfe5127bd8e2a02f65272d669be20"),
];

/// `ModernPerfMods.OFF_ON_263`: BadOptimizations' Sour config is written for its 1.21.11 build only.
const OFF_ON_263: &[&str] = &["badoptimizations"];

/// `ModernPerfMods.PINS_263`, built once from `BUILDS_263` and the 1.21.11 rows.
pub fn perf_pins_263() -> &'static [PerfPin] {
    static PINS: std::sync::OnceLock<Vec<PerfPin>> = std::sync::OnceLock::new();
    PINS.get_or_init(|| {
        BUILDS_263
            .iter()
            .map(|b| {
                let base = PERF_PINS.iter().find(|p| p.slug == b.slug).expect("every 26.3 row has a 1.21.11 row");
                let deps: Vec<&'static str> = base
                    .dependencies
                    .iter()
                    .filter_map(|d| d.strip_prefix(PERF_PREFIX))
                    .filter(|slug| BUILDS_263.iter().any(|o| o.slug == *slug))
                    .map(|slug| &*Box::leak(format!("{PERF_PREFIX_263}{slug}").into_boxed_str()))
                    .collect();
                PerfPin {
                    slug: b.slug,
                    title: base.title,
                    licence: base.licence,
                    library: base.library,
                    enabled_by_default: base.enabled_by_default && !OFF_ON_263.contains(&b.slug),
                    version: b.version,
                    size: b.size,
                    url: b.url,
                    sha512: b.sha512,
                    description: base.description,
                    dependencies: Box::leak(deps.into_boxed_slice()),
                }
            })
            .collect()
    })
}

/// The extra pin for `id`, only when the machine offers replays.
pub fn extra_pin(id: &str, replay: bool) -> Option<&'static ExtraPin> {
    (replay && id.strip_prefix(EXTRA_PREFIX) == Some(REPLAYMOD.slug)).then_some(&REPLAYMOD)
}

/// One registry row, defaults filled in.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: String,
    pub display_name: String,
    pub description: String,
    pub enabled: bool,
    pub required: bool,
    pub source_type: String,
    pub source_url: String,
    pub fallback_url: String,
    pub bundled_path: String,
    pub versions: Vec<String>,
    pub loader_type: String,
    pub resolved_version: String,
    pub checksum: String,
    pub checksum_algorithm: String,
    pub file_size_bytes: i64,
    pub dependencies: Vec<String>,
    pub conflicts: Vec<String>,
    pub priority: i64,
    pub auto_update: bool,
    pub cache_path: String,
    pub install_path: String,
    pub notes: String,
}

/// null/absent = "", else the value as text.
fn jstr(v: Option<&J>) -> String {
    match v {
        None | Some(J::Null) => String::new(),
        Some(J::Str(s)) => s.clone(),
        Some(J::Bool(b)) => b.to_string(),
        Some(J::Long(l)) => l.to_string(),
        Some(J::Double(d)) => jjson::java_double(*d),
        Some(other) => jjson::stringify(other), // a list/map's toString differs; nobody writes one here
    }
}

/// A boolean, or text reading "true"; `fallback` when blank.
fn jbool(v: Option<&J>, fallback: bool) -> bool {
    match v {
        Some(J::Bool(b)) => *b,
        other => {
            let s = jstr(other);
            if jjson::java_blank(&s) { fallback } else { s.eq_ignore_ascii_case("true") }
        }
    }
}

/// A whole number, or text parsed as one; `fallback` otherwise.
fn jlong(v: Option<&J>, fallback: i64) -> i64 {
    match v {
        Some(J::Long(l)) => *l,
        Some(J::Double(d)) => *d as i64,
        other => jstr(other).parse::<i64>().unwrap_or(fallback),
    }
}

/// Each item's string, blanks dropped.
fn jlist(v: Option<&J>) -> Vec<String> {
    match v {
        Some(J::List(items)) => items.iter().map(|i| jstr(Some(i))).filter(|s| !jjson::java_blank(s)).collect(),
        _ => Vec::new(),
    }
}

fn upper(s: &str) -> String {
    s.to_uppercase()
}

impl Row {
    /// A row from a map, defaults filled in.
    pub fn from(map: &J) -> Row {
        let get = |k: &str| map.get(k);
        let raw = |k: &str| jstr(get(k));
        let id = raw("id");
        let display = raw("displayName");
        let source_type = raw("sourceType");
        let loader = raw("loaderType");
        let checksum = jjson::java_trim(&raw("checksum")).to_string();
        let algorithm = raw("checksumAlgorithm");
        Row {
            display_name: if jjson::java_blank(&display) { id.clone() } else { display },
            description: raw("description"),
            enabled: jbool(get("enabled"), true),
            required: jbool(get("required"), true),
            source_type: if jjson::java_blank(&source_type) { "artifact_url".into() } else { jjson::java_trim(&source_type).to_lowercase() },
            source_url: jjson::java_trim(&raw("sourceUrl")).to_string(),
            fallback_url: jjson::java_trim(&raw("fallbackUrl")).to_string(),
            bundled_path: jjson::java_trim(&raw("bundledPath")).to_string(),
            versions: jlist(get("supportedMcVersions")),
            loader_type: if jjson::java_blank(&loader) { "forge".into() } else { jjson::java_trim(&loader).to_lowercase() },
            resolved_version: jjson::java_trim(&raw("resolvedVersion")).to_string(),
            checksum_algorithm: if jjson::java_blank(&algorithm) {
                if checksum.chars().count() == 40 { "SHA-1".into() } else { "SHA-256".into() }
            } else {
                upper(jjson::java_trim(&algorithm))
            },
            checksum,
            file_size_bytes: jlong(get("fileSizeBytes"), 0),
            dependencies: jlist(get("dependencies")),
            conflicts: jlist(get("conflicts")),
            priority: jlong(get("priority"), 0) as i32 as i64,
            auto_update: jbool(get("autoUpdateEnabled"), true),
            cache_path: raw("cachePath"),
            install_path: raw("installPath"),
            notes: raw("notes"),
            id,
        }
    }

    /// The row as a map, key for key.
    pub fn to_j(&self) -> J {
        let s = |v: &str| J::Str(v.to_string());
        let l = |v: &[String]| J::List(v.iter().map(|x| J::Str(x.clone())).collect());
        J::Map(vec![
            ("id".into(), s(&self.id)),
            ("displayName".into(), s(&self.display_name)),
            ("description".into(), s(&self.description)),
            ("enabled".into(), J::Bool(self.enabled)),
            ("required".into(), J::Bool(self.required)),
            ("sourceType".into(), s(&self.source_type)),
            ("sourceUrl".into(), s(&self.source_url)),
            ("fallbackUrl".into(), s(&self.fallback_url)),
            ("bundledPath".into(), s(&self.bundled_path)),
            ("supportedMcVersions".into(), l(&self.versions)),
            ("loaderType".into(), s(&self.loader_type)),
            ("resolvedVersion".into(), s(&self.resolved_version)),
            ("checksum".into(), s(&self.checksum)),
            ("checksumAlgorithm".into(), s(&self.checksum_algorithm)),
            ("fileSizeBytes".into(), J::Long(self.file_size_bytes)),
            ("dependencies".into(), l(&self.dependencies)),
            ("conflicts".into(), l(&self.conflicts)),
            ("priority".into(), J::Long(self.priority)),
            ("autoUpdateEnabled".into(), J::Bool(self.auto_update)),
            ("cachePath".into(), s(&self.cache_path)),
            ("installPath".into(), s(&self.install_path)),
            ("notes".into(), s(&self.notes)),
        ])
    }

    pub fn to_value(&self) -> Value {
        serde_json::from_str(&jjson::stringify(&self.to_j())).unwrap_or(Value::Null)
    }

    fn blank(id: String) -> Row {
        Row {
            id: id.clone(),
            display_name: id,
            description: String::new(),
            enabled: true,
            required: true,
            source_type: "artifact_url".into(),
            source_url: String::new(),
            fallback_url: String::new(),
            bundled_path: String::new(),
            versions: Vec::new(),
            loader_type: "forge".into(),
            resolved_version: String::new(),
            checksum: String::new(),
            checksum_algorithm: "SHA-256".into(),
            file_size_bytes: 0,
            dependencies: Vec::new(),
            conflicts: Vec::new(),
            priority: 0,
            auto_update: true,
            cache_path: String::new(),
            install_path: String::new(),
            notes: String::new(),
        }
    }

    /// A perf pin: everything except `enabled`.
    fn apply_perf(&mut self, pin: &PerfPin) {
        self.display_name = format!("{}{}", pin.title, if pin.library { " (library)" } else { "" });
        self.description = pin.description.into();
        self.required = false;
        self.source_type = "artifact_url".into();
        self.source_url = pin.url.into();
        self.fallback_url.clear();
        self.bundled_path.clear();
        self.versions = vec![if self.id.starts_with(PERF_PREFIX_263) { PERF_MC_263 } else { PERF_MC }.into()];
        self.loader_type = "fabric".into();
        self.resolved_version = pin.version.into();
        self.checksum = pin.sha512.into();
        self.checksum_algorithm = "SHA-512".into();
        self.file_size_bytes = pin.size;
        self.dependencies = pin.dependencies.iter().map(|d| d.to_string()).collect();
        self.conflicts.clear();
        self.priority = if pin.library { 60 } else { 50 };
        self.auto_update = true;
        self.notes = format!("Third-party, {}, downloaded from Modrinth and SHA-512 pinned - see ModernPerfMods.", pin.licence);
    }

    /// An extra pin: everything except `enabled`.
    fn apply_extra(&mut self, pin: &ExtraPin) {
        self.display_name = pin.title.into();
        self.description = pin.description.into();
        self.required = false;
        self.source_type = "artifact_url".into();
        self.source_url = pin.url.into();
        self.fallback_url.clear();
        self.bundled_path.clear();
        self.versions = vec![EXTRA_MC.into()];
        self.loader_type = "forge".into();
        self.resolved_version = pin.version.into();
        self.checksum = pin.sha512.into();
        self.checksum_algorithm = "SHA-512".into();
        self.file_size_bytes = pin.size;
        self.dependencies.clear();
        self.conflicts.clear();
        self.priority = 50;
        self.auto_update = true;
        self.notes = format!("Third-party, {}, downloaded from Modrinth and SHA-512 pinned, {EXTRA_DEFAULT_ON_MARK} - see Forge189ExtraMods.", pin.licence);
    }

    /// A Mac pin: everything except `enabled` (the player's switch survives a refresh).
    fn apply_mac(&mut self, pin: &MacPin) {
        self.display_name = pin.title.into();
        self.description = pin.description.into();
        self.required = false;
        self.source_type = "artifact_url".into();
        self.source_url = pin.url.into();
        self.fallback_url.clear();
        self.bundled_path.clear();
        self.versions = vec![MAC_MC.into()];
        self.loader_type = "fabric".into();
        self.resolved_version = pin.version.into();
        self.checksum = pin.sha256.into();
        self.checksum_algorithm = "SHA-256".into();
        self.file_size_bytes = pin.size;
        self.dependencies.clear();
        self.conflicts.clear();
        self.priority = 50;
        self.auto_update = true;
        self.notes = format!("Third-party, {}, downloaded from its GitHub release and SHA-256 pinned, Apple chip Macs only, {MAC_DEFAULT_OFF_MARK} - see registry::CIDERLIGHT.", pin.licence);
    }
}

/// The four first-party rows, then the perf pins, then the extras (then, on an Apple chip
/// Mac, the Mac pins).
pub fn default_registry(replay: bool) -> Vec<Row> {
    default_registry_for(replay, mac_metal_machine())
}

pub fn default_registry_for(replay: bool, mac: bool) -> Vec<Row> {
    let core = |id: &str, name: &str, desc: &str, path: &str, mc: &str, loader: &str, notes: &str| {
        let mut r = Row::blank(id.into());
        r.display_name = name.into();
        r.description = desc.into();
        r.source_type = "bundled_local".into();
        r.bundled_path = path.into();
        r.versions = vec![mc.into()];
        r.loader_type = loader.into();
        r.resolved_version = "1.0.0".into();
        r.priority = 100;
        r.notes = notes.into();
        r
    };
    let mut rows = vec![
        core("sourclient-core-game-side", "Sour Client Core", "First-party Sour Client 1.8.9 core jar shipped with this workspace.",
            "bundled-mods/sour-forge-1.8.9/core/SourClient-1.8.9.jar", "1.8.9", "forge",
            "Local development fallback until a hosted artifact or manifest is configured."),
        core("sourclient-core-game-side-1122", "Sour Client Core (1.12.2)", "First-party Sour Client 1.12.2 core jar \u{2014} T8's first port target.",
            "bundled-mods/sour-forge-1.12.2/core/SourClient-1.12.2.jar", "1.12.2", "forge",
            "Built by game-side/forge-1.8.9/targets/1.12.2/build-1122.ps1. NOT LAUNCH-PROVED."),
        core("sourclient-core-game-side-1201", "Sour Client Core (1.20.1)", "First-party Sour Client 1.20.1 core jar \u{2014} T8's modern target.",
            "bundled-mods/sour-forge-1.20.1/core/SourClient-1.20.1.jar", "1.20.1", "forge",
            "Built by game-side/forge-1.8.9/targets/1.20.1/build-1201.ps1. NOT LAUNCH-PROVED."),
        core("sourclient-core-game-side-12111", "Sour Client Core (1.21.11 Fabric)", "First-party Sour Client 1.21.11 Fabric core jar.",
            "bundled-mods/sour-fabric-1.21.11/core/SourClient-1.21.11.jar", "1.21.11", "fabric",
            "Built by game-side/forge-1.8.9/targets/1.21.11-fabric/build-12111.ps1. NOT LAUNCH-PROVED."),
        core("sourclient-core-game-side-263", "Sour Client Core (26.3 Fabric)", "First-party Sour Client 26.3 Fabric core jar.",
            "bundled-mods/sour-fabric-26.3/core/SourClient-26.3.jar", "26.3", "fabric",
            "Built by game-side/forge-1.8.9/targets/26.3-fabric/build-263.ps1. Dev only (profiles offer 26.3 where dev-features.txt names it)."),
    ];
    for pin in PERF_PINS {
        let mut r = Row::blank(format!("{PERF_PREFIX}{}", pin.slug));
        r.enabled = pin.enabled_by_default;
        r.apply_perf(pin);
        rows.push(r);
    }
    for pin in perf_pins_263() {
        let mut r = Row::blank(format!("{PERF_PREFIX_263}{}", pin.slug));
        r.enabled = pin.enabled_by_default;
        r.apply_perf(pin);
        rows.push(r);
    }
    if replay {
        let mut r = Row::blank(format!("{EXTRA_PREFIX}{}", REPLAYMOD.slug));
        r.apply_extra(&REPLAYMOD);
        rows.push(r);
    }
    if mac {
        let mut r = Row::blank(format!("{MAC_PREFIX}{}", CIDERLIGHT.slug));
        r.enabled = false;
        r.apply_mac(&CIDERLIGHT);
        rows.push(r);
    }
    rows
}

/// Machine facts seeding reads besides the registry.
pub struct Seed {
    pub replay: bool,
    pub cpus: usize,
    /// An Apple chip Mac: gets the `MAC_PREFIX` rows.
    pub mac: bool,
}

impl Seed {
    pub fn here() -> Seed {
        Seed {
            replay: true, // Replay Mod is offered to everyone
            cpus: std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1),
            mac: mac_metal_machine(),
        }
    }
}

/// Seed a state's `coreMods` with the defaults, and switch the perf mods off once on a low-thread CPU (which
/// reads/latches `settings.lowThreadPerfModsChecked`). Returns the rows, whether they changed, and whether the
/// latch was set.
pub fn seed(core_mods: &Value, low_thread_checked: bool, facts: &Seed) -> (Vec<Row>, bool, bool) {
    let current: Vec<Row> = parse_list(core_mods);
    let (mut rows, mut changed) = if current.is_empty() {
        (default_registry_for(facts.replay, facts.mac), true)
    } else {
        let mut present = std::collections::HashSet::new();
        let mut merged = Vec::new();
        let mut changed = false;
        for mut d in current {
            if is_perf_id(&d.id) {
                match perf_pin(&d.id) {
                    None => { changed = true; continue; }
                    Some(pin) => { d.apply_perf(pin); changed = true; }
                }
            } else if d.id.starts_with(EXTRA_PREFIX) {
                match extra_pin(&d.id, facts.replay) {
                    None => { changed = true; continue; }
                    Some(pin) => {
                        if !d.notes.contains(EXTRA_DEFAULT_ON_MARK) {
                            d.enabled = true;
                        }
                        d.apply_extra(pin);
                        changed = true;
                    }
                }
            } else if d.id.starts_with(MAC_PREFIX) {
                match mac_pin(&d.id, facts.mac) {
                    None => { changed = true; continue; }
                    Some(pin) => {
                        // Off once for everybody who had it; switched on again after that, it stays on.
                        if !d.notes.contains(MAC_DEFAULT_OFF_MARK) {
                            d.enabled = false;
                        }
                        d.apply_mac(pin);
                        changed = true;
                    }
                }
            }
            present.insert(d.id.clone());
            merged.push(d);
        }
        for fallback in default_registry_for(facts.replay, facts.mac) {
            if !present.contains(&fallback.id) {
                merged.push(fallback);
                changed = true;
            }
        }
        (merged, changed)
    };
    // Once, and only switches off on a CPU with 4 threads or fewer.
    let mut latched = false;
    if !low_thread_checked {
        latched = true;
        if facts.cpus <= 4 {
            for d in rows.iter_mut() {
                if matches!(d.id.as_str(), "perf12111-c2me-fabric" | "perf12111-scalablelux" | "perf263-c2me-fabric" | "perf263-scalablelux") {
                    if d.enabled {
                        changed = true;
                    }
                    d.enabled = false;
                }
            }
        }
    }
    (rows, changed, latched)
}

/// A state's `coreMods` list (serde) as rows; blank ids dropped.
pub fn parse_list(core_mods: &Value) -> Vec<Row> {
    let text = serde_json::to_string(core_mods).unwrap_or_default();
    match jjson::parse(&text) {
        Ok(J::List(items)) => items.iter().map(map_or_empty).map(|m| Row::from(&m)).filter(|r| !r.id.is_empty()).collect(),
        _ => Vec::new(),
    }
}

fn map_or_empty(item: &J) -> J {
    if item.is_map() { item.clone() } else { J::Map(Vec::new()) }
}

pub fn rows_value(rows: &[Row]) -> Value {
    Value::Array(rows.iter().map(Row::to_value).collect())
}

/// The editor's text: `{"mods":[...]}`.
pub fn editor_json(rows: &[Row]) -> String {
    jjson::stringify(&J::Map(vec![("mods".into(), J::List(rows.iter().map(Row::to_j).collect()))]))
}

/// The editor's text back: a bare list or `{"mods": [...]}`; blank text is an empty registry. Unlike state.json,
/// a blank id is KEPT (validation then names it). Err = the parse failure's message.
pub fn parse_editor_json(text: &str) -> Result<Vec<Row>, String> {
    let text = if jjson::java_blank(text) { "{\"mods\":[]}" } else { text };
    let parsed = jjson::parse(text)?;
    let items = match &parsed {
        J::List(items) => items.clone(),
        J::Map(_) => match parsed.get("mods") {
            Some(J::List(items)) => items.clone(),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    };
    Ok(items.iter().map(map_or_empty).map(|m| Row::from(&m)).collect())
}

/// Every error in the registry.
pub fn validate(rows: &[Row]) -> Vec<String> {
    let mut errors = Vec::new();
    let mut ids = std::collections::HashSet::new();
    for d in rows {
        if jjson::java_blank(&d.id) {
            errors.push("A core mod entry is missing its id.".to_string());
            continue;
        }
        if !ids.insert(d.id.clone()) {
            errors.push(format!("Duplicate core mod id: {}", d.id));
        }
        let id = &d.id;
        if jjson::java_blank(&d.display_name) {
            errors.push(format!("Core mod {id} is missing a displayName."));
        }
        if jjson::java_blank(&d.loader_type) {
            errors.push(format!("Core mod {id} is missing a loaderType."));
        }
        match d.source_type.as_str() {
            "artifact_url" => {
                if !url_ending(&d.source_url, ".jar") {
                    errors.push(format!("Core mod {id} must use a direct artifact .jar URL. Random webpages are rejected."));
                }
                if !d.fallback_url.is_empty() && !url_ending(&d.fallback_url, ".jar") {
                    errors.push(format!("Core mod {id} fallbackUrl must also be a direct .jar URL."));
                }
            }
            "manifest_url" => {
                if !url_ending(&d.source_url, ".json") {
                    errors.push(format!("Core mod {id} must use a direct .json manifest URL. Random webpages are rejected."));
                }
                if !d.fallback_url.is_empty() && !url_ending(&d.fallback_url, ".json") {
                    errors.push(format!("Core mod {id} fallbackUrl must also be a direct .json manifest URL."));
                }
            }
            "bundled_local" => {
                if d.bundled_path.is_empty() {
                    errors.push(format!("Core mod {id} uses bundled_local but has no bundledPath."));
                }
            }
            other => errors.push(format!("Core mod {id} has unsupported sourceType: {other}")),
        }
    }
    errors
}

/// A direct artifact / manifest URL: it must parse as a URI, the scheme must be http(s), and the lower-cased
/// (decoded) path must end with `ext`. Spaces and the other characters RFC 2396 does not allow raw read as false.
pub fn url_ending(url: &str, ext: &str) -> bool {
    if url.chars().any(|c| c.is_whitespace() || c.is_control() || "\"<>\\^`{|}".contains(c)) {
        return false;
    }
    let Some((scheme, rest)) = url.split_once(':') else { return false };
    if !(scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")) {
        return false;
    }
    let rest = rest.split(['#']).next().unwrap_or("");
    let rest = rest.split('?').next().unwrap_or("");
    let path = match rest.strip_prefix("//") {
        Some(after) => after.find('/').map(|i| &after[i..]).unwrap_or(""),
        None => return false, // an opaque URI (http:x.jar) has no path
    };
    percent_decode(path).to_lowercase().ends_with(ext)
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(b) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(replay: bool, cpus: usize) -> Seed {
        Seed { replay, cpus, mac: false }
    }

    #[test]
    fn ciderlight_starts_with_its_shaders_off() {
        let (_, name, body) = seed_configs().into_iter().find(|(id, _, _)| *id == "mac263-ciderlight").expect("seeded");
        assert_eq!(name, "ciderlight.properties");
        assert!(body.lines().any(|l| l == "shaders=off"));
    }

    #[test]
    fn an_apple_chip_mac_gets_ciderlight_for_263_and_nobody_else_keeps_it() {
        let mac = Seed { replay: true, cpus: 8, mac: true };
        let (rows, _, _) = seed(&Value::Null, true, &mac);
        let r = rows.iter().find(|r| r.id == "mac263-ciderlight").expect("Mac gets the row");
        assert!(!r.enabled && !r.required, "off by default since 20-12");
        assert_eq!((r.versions.clone(), r.loader_type.as_str()), (vec!["26.3".to_string()], "fabric"));
        assert_eq!((r.checksum_algorithm.as_str(), r.checksum.len(), r.file_size_bytes), ("SHA-256", 64, 330845));
        assert!(validate(&rows).is_empty(), "{:?}", validate(&rows));
        // An older row goes off once; the pin itself is rewritten.
        let core = json!([{ "id": "mac263-ciderlight", "enabled": true, "resolvedVersion": "0.0.1" }]);
        let (mut rows, _, _) = seed(&core, true, &mac);
        let r = rows.iter_mut().find(|r| r.id == "mac263-ciderlight").unwrap();
        assert!(!r.enabled && r.resolved_version == "0.1.17");
        // Switched on again by the player, it survives a refresh.
        r.enabled = true;
        let (rows, _, _) = seed(&rows_value(&rows), true, &mac);
        assert!(rows.iter().find(|r| r.id == "mac263-ciderlight").unwrap().enabled);
        // A state copied to Windows / an Intel Mac drops it, and a fresh one never has it.
        let (rows, _, _) = seed(&core, true, &facts(true, 8));
        assert!(rows.iter().all(|r| !r.id.starts_with(MAC_PREFIX)));
        assert!(default_registry_for(true, false).iter().all(|r| !r.id.starts_with(MAC_PREFIX)));
    }

    #[test]
    fn an_empty_registry_gets_every_default_and_the_editor_text_is_javas_shape() {
        let (rows, changed, latched) = seed(&Value::Null, false, &facts(false, 16));
        assert!(changed && latched);
        assert_eq!(rows.len(), 5 + PERF_PINS.len() + perf_pins_263().len());
        assert_eq!(rows[0].id, "sourclient-core-game-side");
        assert_eq!(rows[4].id, "sourclient-core-game-side-263");
        assert_eq!(rows[5].id, "perf12111-fabric-api");
        assert_eq!(rows[5].display_name, "Fabric API (library)");
        assert!(validate(&rows).is_empty(), "{:?}", validate(&rows));
        let text = editor_json(&rows[..1]);
        assert_eq!(text, "{\"mods\":[{\"id\":\"sourclient-core-game-side\",\"displayName\":\"Sour Client Core\",\"description\":\"First-party Sour Client 1.8.9 core jar shipped with this workspace.\",\"enabled\":true,\"required\":true,\"sourceType\":\"bundled_local\",\"sourceUrl\":\"\",\"fallbackUrl\":\"\",\"bundledPath\":\"bundled-mods/sour-forge-1.8.9/core/SourClient-1.8.9.jar\",\"supportedMcVersions\":[\"1.8.9\"],\"loaderType\":\"forge\",\"resolvedVersion\":\"1.0.0\",\"checksum\":\"\",\"checksumAlgorithm\":\"SHA-256\",\"fileSizeBytes\":0,\"dependencies\":[],\"conflicts\":[],\"priority\":100,\"autoUpdateEnabled\":true,\"cachePath\":\"\",\"installPath\":\"\",\"notes\":\"Local development fallback until a hosted artifact or manifest is configured.\"}]}");
    }

    #[test]
    fn seeding_keeps_the_players_rows_refreshes_pins_and_drops_retired_ones() {
        let core = json!([
            { "id": "sourclient-core-game-side", "enabled": false, "sourceType": "bundled_local", "bundledPath": "x.jar" },
            { "id": "perf12111-sodium", "enabled": false, "resolvedVersion": "old" },
            { "id": "perf12111-gnetum", "enabled": true },
            { "id": "extra189-replaymod", "enabled": false, "notes": "old row" },
            { "id": "" }
        ]);
        let (rows, changed, _) = seed(&core, true, &facts(true, 16));
        assert!(changed);
        let first = &rows[0];
        assert!(!first.enabled && first.bundled_path == "x.jar", "a first-party row stays as the player left it");
        let sodium = rows.iter().find(|r| r.id == "perf12111-sodium").unwrap();
        assert!(!sodium.enabled && sodium.resolved_version == "mc1.21.11-0.8.14-fabric");
        assert!(rows.iter().all(|r| r.id != "perf12111-gnetum"));
        let replay = rows.iter().find(|r| r.id == "extra189-replaymod").unwrap();
        assert!(replay.enabled, "a row stored before 30-10 is switched on once");
        assert!(replay.notes.contains(EXTRA_DEFAULT_ON_MARK));
        // Without the dev feature the extra row is dropped.
        let (rows, _, _) = seed(&core, true, &facts(false, 16));
        assert!(rows.iter().all(|r| !r.id.starts_with(EXTRA_PREFIX)));
    }

    #[test]
    fn a_four_thread_cpu_switches_the_two_thread_heavy_mods_off_once() {
        let core = json!([{ "id": "perf12111-c2me-fabric", "enabled": true }]);
        let (rows, _, latched) = seed(&core, false, &facts(false, 4));
        assert!(latched);
        assert!(!rows.iter().find(|r| r.id == "perf12111-c2me-fabric").unwrap().enabled);
        let (rows, _, latched) = seed(&core, true, &facts(false, 4));
        assert!(!latched && rows.iter().find(|r| r.id == "perf12111-c2me-fabric").unwrap().enabled);
    }

    #[test]
    fn validation_reads_javas_rules() {
        let rows = parse_editor_json(r#"[{"id":"a","sourceUrl":"https://x.org/a.jar?x=1"},{"id":"a","sourceType":"manifest_url","sourceUrl":"https://x.org/m.txt"},{"id":""},{"id":"b","sourceType":"Bundled_Local"},{"id":"c","sourceType":"zip"}]"#).unwrap();
        assert_eq!(validate(&rows), vec![
            "Duplicate core mod id: a".to_string(),
            "Core mod a must use a direct .json manifest URL. Random webpages are rejected.".to_string(),
            "A core mod entry is missing its id.".to_string(),
            "Core mod b uses bundled_local but has no bundledPath.".to_string(),
            "Core mod c has unsupported sourceType: zip".to_string(),
        ]);
        assert!(url_ending("HTTPS://cdn.x/a%2Bb.JAR", ".jar"));
        assert!(!url_ending("https://x/a b.jar", ".jar"));
        assert!(!url_ending("ftp://x/a.jar", ".jar"));
        assert!(!url_ending("https://x/a.jar.html", ".jar"));
        assert_eq!(parse_editor_json("  ").unwrap().len(), 0);
        assert_eq!(parse_editor_json("{\"x\":1}").unwrap().len(), 0);
        assert!(parse_editor_json("{").is_err());
    }

    #[test]
    fn a_row_reads_through_javas_getters() {
        let rows = parse_editor_json(r#"{"mods":[{"id":"x","sourceType":" MANIFEST_URL ","checksum":"0123456789012345678901234567890123456789","priority":"7","enabled":"false","supportedMcVersions":["1.8.9","", 5]}]}"#).unwrap();
        let r = &rows[0];
        assert_eq!((r.display_name.as_str(), r.source_type.as_str(), r.loader_type.as_str(), r.checksum_algorithm.as_str()), ("x", "manifest_url", "forge", "SHA-1"));
        assert_eq!((r.priority, r.enabled, r.versions.clone()), (7, false, vec!["1.8.9".to_string(), "5".to_string()]));
    }
}
