# SourClient — Privacy Policy

**Effective date:** 2027-01-02
**Policy version:** `2027-01-02.1`
**Operator / data controller:** sourama (an individual, New Zealand)
**Contact:** contact@sourclient.com
**Official site:** https://sourclient.com

This policy describes what the SourClient launcher, game-side mod, and backend actually
collect and do with it. It is written against the real code paths (audited 2026-07-11);
nothing is collected beyond what is listed here.

**Changed on 2027-01-02 — shared settings profiles.** In the game you can share a settings profile with
a code, or publish it for everyone (section 1.1). Nothing is shared unless you do it, and you can delete it again.

**Changed on 2027-01-02:** Two new features use outside services (section 1.3). **True Ping** sends the UUIDs
of players in your Hypixel games to bordic.xyz. It is on by default. **Lyrics** asks LRCLIB for the lyrics of
the song that's playing. It is off by default.

**Changed on 2026-12-26 — performance data. This one IS new collection, and only from people who
turn it on.** If you press Share, the launcher sends a weekly summary of how the game runs on your PC
(section 1.1). It is off by default.

**Changed on 2026-11-30:** Three things the game-side mod already did are now written down here.
**Chat Translate** sends the chat text you ask to translate to our backend, which passes it to a
translation service (section 1.1). The **Denicker** can send a kill or bed count, with your own key, to
the bordic.xyz lookup service (section 1.3). And the mod removes the Forge entries it writes into a
world's `level.dat`, keeping a backup first (section 1.2). We also say more plainly that the build mark in
the anti-tamper check tells us which of our builds a copy came from.

**Changed on 2026-11-29:** The launcher now makes the same kind of **anti-tamper check** as the mod,
once each time it starts (section 1.1): its version and operating system, a fingerprint (SHA-256) of the
launcher program and its file name, the name and logo it was built with, an id of its build mark, which
backend it is set to use, and the UUID of the account you are signed in with. When it signs you in to our
backend it also sends its version and a one-time proof that it is one of our builds. We use both only to
find copies of our launcher that have been renamed, changed, or rebuilt and passed off as ours.

**Changed on 2026-11-26:** The game-side mod now makes one **anti-tamper check** each time the game
starts (section 1.1). It tells us what the mod file calls itself, a fingerprint (SHA-256) of that file, the
build mark it carries, whether the SourClient launcher started it, the Minecraft version and your Minecraft
UUID. We use it only to find copies of our mod that have been renamed or passed around outside our
launcher. Separately, the account tokens the launcher leaves in your game folder for the in-game account
switcher are now stored encrypted.

**Changed on 2026-11-16:** Playtime from more than one computer is now added together. To do
that, the launcher sends a random id along with its playtime total, made once for its own playtime
log, and the backend keeps one total per id (section 1.1). The id holds no hardware, network or
personal detail. Nothing else about what is collected changed.

**Changed on 2026-09-06:** Terminology only. What this document used to call a **cape** is now
called a **cloak**, throughout — the same feature, the same data, the same handling. Nothing about
what is collected, shared, or retained changed, and no new collection was introduced. Two things are
deliberately NOT renamed: the endpoint paths (`/cape/<uuid>.png` and the others), because those are
the real URLs and renaming them here would document routes that do not exist; and the reference in
section 4 to the **official-Minecraft-cape check**, which screens uploads against Mojang's own capes
and is named accurately.

**Changed on 2026-08-21:** Two disclosures, both of things already happening.

1. Section 4 (Sharing) now names the content-moderation provider that uploaded cloak images
   are screened by.
2. Section 1.1 now describes **your public profile** — the playtime, join date, plan and
   cosmetics behind the players page — and the switches that control it. This was already
   being collected and published and was **not** described here, which also made one line in
   section 1.2 wrong: it said playtime "is not uploaded", and the launcher has been reporting
   it to the backend. That line is corrected rather than removed, because a policy that
   quietly drops a claim it used to make is harder to check than one that says what changed.

No new collection was introduced by either change; both close a gap between this document
and the code.

**Also changed on 2026-08-21 (second revision), again all disclosure of things already
happening — no new collection:**

3. Section 1.1 now **names the third party your skin is loaded from** (minotar.net) and says
   plainly that it receives the IP address of **anyone viewing the page**, not only the player
   whose card it is. The old wording said "a third party" without naming it and described it
   from the wrong side.
4. Section 1.1's public-profile table now separates what the **API publishes** from what the
   **player page draws**, because the page stopped drawing the owned-cosmetics list on
   2026-08-21 while the API kept publishing it. The switch that governs it did not change.
5. **(2026-09-28)** The payment provider is now **Stripe**, in 1.4 and 4. Stripe is a processor
   rather than a merchant of record, so for a purchase we are the seller and receive the order's
   amount and the buyer's email address from Stripe's checkout (see 1.4). Nothing had been sold
   before this change.
5b. Section 4 (Sharing) and 1.4 named **Lemon Squeezy** as the payment provider and merchant
   of record, instead of describing payments as hypothetical. Payments are live.
6. Section 5 (Retention) now lists **two stores it was silent about**: the staff audit log, and
   the cloak moderation record — which includes the UUID of anyone who **reports** a cloak.
7. Section 6 (Your rights) now offers **objection, restriction and portability**, which were
   missing, and Section 9 explains our position on an EU Article 27 representative.

**Changed on 2026-10-07 — friends and direct messages. This one IS new collection.** The Service
can now keep a friends list and carry messages between friends. Section 1.1 describes what that
stores, section 4 who sees it, and section 5 how long it is kept: **messages are deleted after 30
days**, and **staff read a conversation only when someone in it reports it**.

**Changed on 2026-10-21 — the Creator Program. This one IS new collection, and only from people
who apply.** Section 1.5 says what an application and membership store, section 4 adds Stripe
Connect for creator payouts, and section 5 how long it is kept. Nobody who does not apply is
affected. *(Draft: the program is not open yet.)*

**Changed on 2026-10-30 — buying without an account.** Section 1.4 now says that a cosmetic can be
bought by typing a Minecraft name, and that the name is looked up with Mojang to find the UUID it is
delivered to. No new collection: a purchase already recorded the UUID, and the email stays in Stripe.

## 1. What we collect and why

### 1.1 SourClient backend (cloak sync / accounts) — data sent to sourclient.com

| Data | Where it comes from | Why | Stored? |
|---|---|---|---|
| Minecraft **UUID** and **username** | Sent by the launcher/client when you sign in to the cloak service (`/auth/begin`, `/auth/complete`) | Proving you own the Minecraft account (via Mojang's join-server handshake) and keying your cloak to your player | Yes — in short-lived auth challenges, in signed session tokens, and as the filename of your cloak (`<uuid>.png`) |
| **IP address** | Automatic on any connection | Rate limiting (abuse prevention) and server logs | Transiently in memory for rate limiting; may appear in server logs |
| **Cloak image** you upload | You | Displaying your cloak to you and other SourClient users, once it has been screened (see the [Content Policy](https://sourclient.com/content-policy)) | Yes — until you delete or replace it |
| **Session token** | Minted by the backend after Mojang verification | Keeping you signed in (expires automatically) | Signed token held by your launcher; secret key on the server |

Authentication works by the standard Minecraft server-join handshake: the backend asks
Mojang's session server to confirm your account performed the join. **We never see or
store your Microsoft/Minecraft password or Microsoft access token on the backend.**

Anyone using SourClient can query whether a given UUID has a cloak and fetch that cloak
image (`GET /cape/<uuid>.png`) — that is how cloaks are shown to other players. Your cloak
image and its association with your UUID are therefore public to other users while set.

**Your public profile (the players page).** Signing in creates a profile on the backend
that powers [sourclient.com/players](https://sourclient.com/players), where anyone can
look up a SourClient user by username.

| Data | Where it comes from | Why | Stored? |
|---|---|---|---|
| **Playtime** | Reported periodically by the launcher while you play (`POST /profile/<uuid>/heartbeat`) | Your public card and the playtime ranking | Yes — as a running total per computer you play on, added together for your card. Each computer is told apart by a random id the launcher makes for its own playtime log; it holds nothing about you or the machine |
| **Anti-tamper check** | Sent once by the game-side mod each time the game starts (`POST /client/hello`): the mod file's name and the name it gives itself, a SHA-256 fingerprint of the file, its build mark (a code that tells us which of our builds the file was made from, so a copy that was passed on can be traced to the build it came from), whether the SourClient launcher started it, the Minecraft version, and your Minecraft UUID | Finding renamed or redistributed copies of our mod (a copy is reported to us privately so we can act on it) | Yes — in a log of limited size; no IP address, hardware id or other detail is kept with it |
| **Chat Translate** (only if you turn it on) | Sent by the game-side mod when a chat line is translated (`POST /translate`), whether you clicked the globe or it was translated automatically: the text of that line or of what you typed, the language to translate into, and your SourClient session so the daily limit can be counted. A line can be any chat the game shows you, including private and party messages | Translating it. The backend passes the text, and nothing about you, to its translation service (DeepL or Microsoft Translator) and shows you the answer | The text: no — translations are held in the backend's memory for a short while so a repeated line is not sent twice, and are gone when it restarts. A count of characters translated is kept per account per day, and one for the whole service per month |
| **Launcher anti-tamper check** | Sent once by the launcher each time it starts (`POST /client/launcher-hello`): its version, operating system and processor type, a SHA-256 fingerprint of the launcher program and its file name, the product name, app id and logo fingerprint it was built with, an id of its build mark (none for a build made from source), the address of the backend it is set to use, and the UUID of the account you are signed in with (if any). At sign-in to our backend it also sends its version and a one-time proof of its build mark | Finding renamed, modified or rebuilt copies of our launcher (a copy is reported to us privately so we can act on it) | Yes — in a log of limited size; no IP address, hardware id or other detail is kept with it |
| **Performance data** (only if you turn it on) | A weekly summary sent by the launcher: average FPS, 1% low and stutters; processor and its thread count, graphics card, driver, memory and operating system; game and client version, resolution and main video settings; minutes measured, in lobbies and in games; how busy the game's processor threads were; game memory used, its limit and memory cleanup pauses | Finding and fixing performance problems, and publishing typical FPS by hardware on sourclient.com | Yes, with the day it arrived, but without your username, UUID, IP address or any other ID. Reports are deleted after 90 days (see section 5 for backups) |
| **Join date** | The first time your account contacts the backend | Your public card | Yes |
| **Plan** (Free or Sour Gold) | Your entitlements | Your public card | Yes |
| **Cosmetics you own and wear** | Your entitlements | Your public card | Yes |
| **Username and skin** | Mojang | Identifying whose card it is | Username yes; the skin is loaded from a third party at view time (see below), not stored by us |

**Settings profiles you share (only if you share one).** A settings profile is how your HUD and mods are set
up. Sharing sends the look and layout settings. The game leaves out keybinds, chat messages, API keys and
other personal settings.

- **By code:** we store the settings, the profile's name, your UUID and the time. Any signed-in player who has the
  code gets the settings and the name, not who shared it.
- **Public:** we also store the text and pictures you add. Staff look at every public profile and every change to
  one before other players see it. Once approved, signed-in players see it with your username. Pictures come
  from you, so check that nothing private is in them. Hidden information inside the picture files is removed.
- **When you add someone's public profile to your game,** we store your UUID with it so you're counted once. Only
  the total is shown.
- **When you report a public profile,** we store your UUID, the reason and the time. Staff can see who reported it.

**"Published" and "drawn on the page" are not the same thing, and the difference is in your
favour.** The switches control what the backend **publishes** — what `GET /profile/by-name/<you>`
returns to anyone who asks. What any given page chooses to *draw* from that is a separate,
narrower thing: since 2026-08-21 the player page shows the cloak you are **wearing**, on a model
you can turn, and the mark beside your name, and no longer lists everything you own. Your
cosmetics switch still governs publication exactly as before. Nothing you switched on is
published more widely than it was, and nothing you switched off is published at all.

**Your skin is loaded from minotar.net, and that means minotar.net sees the visitor.**
The skin shown on the players page, on a player's page, and in the launcher's sign-in card is
fetched from **minotar.net** by the browser at the moment the page is viewed. We do not store
it. Two consequences worth stating plainly:

- minotar.net receives **your username**, because it is in the image URL, and
- minotar.net receives the **IP address of whoever is looking at the page** — which is usually
  not you. Anyone viewing anyone's card makes that request.

minotar.net is a third party with its own privacy policy; this one does not govern it. There is
no way to view a page that shows Minecraft skins without some service being asked for the skin.

**You are asked before any of this is published.** The launcher shows a consent screen
straight after your first sign-in, listing the four details above as individual switches
plus a single switch for whether you appear on the players page at all. You can change
any of it later on your account page at sourclient.com. Turning a detail off blanks it on
your card; turning off the top switch removes you from the players page and from search
entirely, so a lookup for your username returns nothing.

**Your username and skin cannot be hidden while you are on the page** — they are what a
public card is. The switch that covers them is the one that takes you off the page.

Where a detail is switched off, the backend omits it rather than serving a placeholder,
so the difference between "hidden" and "zero" is not inferable from the public response.

**Friends and direct messages.** If you use friends, the backend stores the following. None of
it is public: it is shown only to you and, where the table says so, to your friends.

| Data | Where it comes from | Why | Stored? |
|---|---|---|---|
| **Friends list**, friend **requests** sent and received, and players you have **blocked** (each by UUID and username, with the date) | You | Running the friends list | Yes — until you remove the friend, cancel or answer the request, or unblock |
| **Messages** you send and receive (the text, who sent it, and when), plus when each of you last read the conversation | You and your friend | Delivering messages, including to a friend who was offline when you sent them | Yes — **30 days**, then deleted |
| **What you are doing**: in the launcher, in game, the game version, and **the server you are on** (for example mc.hypixel.net) | The launcher, from the running game and its log | Showing your friends whether you are around and where | **No** — held in memory only while you are connected, and shown to your friends only. The server is shown by default and can be turned off in Friends settings. A LAN or local address is never shown. "Appear offline" hides all of it |
| **When you were last online** | The backend, when you disconnect | Showing your friends "last online 3h ago" | Yes — the latest time only; not updated while you appear offline |
| Your Friends **settings** (accept requests, show my server, appear offline) | You | Respecting them | Yes |

**Messages are not read, scanned, or analysed** — not for advertising, not for profiling, and not
automatically for moderation. The one exception is a **report**: if someone in a conversation
reports it, the **last 50 messages** of that conversation are copied into the report so that staff
can judge it, and staff read that copy. The copy is kept with the report (see section 5).

### 1.2 Launcher (on your device)

- Your Microsoft sign-in uses Microsoft's device-code flow. Tokens issued by Microsoft
  (access/refresh tokens, XUID, UUID, username) are stored **locally on your device**
  in the launcher's data folder so you stay signed in. They are sent to
  Microsoft/Xbox/Mojang services to authenticate you — never to our backend. On Windows the
  access and refresh tokens are **encrypted at rest** using the operating system's own
  data-protection keystore (DPAPI), tied to your Windows user account, so the saved file is not
  readable if it is copied to another machine, another user, or a backup.
- Launcher settings, instances, logs, and diagnostics are stored locally on your device
  and are not uploaded. If you turn on performance data, the summary described in 1.1 is sent. Your
  logs are not.
- Playtime is tracked locally **and**, while you are signed in, reported to the backend
  as a running total so it can appear on your public profile. (This line used to say
  playtime was not uploaded. It is — see 1.1 — and switching off the playtime detail on
  your public profile stops it being *shown*, not being *counted*. To stop it being sent,
  sign out.)
- **World files.** Forge writes `FML` and `Forge` entries into a world's `level.dat` when you play it.
  So that the same saves folder still works in a client without Forge, the game-side mod removes those
  two entries when it starts and when it closes, and touches nothing else in the file. The first time it
  changes a world it keeps the original beside it as `level.dat_sourbak`, and it checks the new file
  before keeping it. Each run is written to the game log. Start the game with
  `-Dsourclient.stripforgestamp=false` to turn it off.

### 1.3 Optional third-party integrations (off by default, your own API keys)

- **Hypixel API stats overlays:** if you enable them and supply your own Hypixel API
  key, the client sends other players' UUIDs/usernames to Hypixel's API and displays the
  responses. Governed by the Hypixel API Policy (https://developer.hypixel.net/policies/).
  Responses are cached in memory only. Your API key stays in your local config file.
- **Urchin tags:** if you opt in and supply your own Urchin API key, the client sends
  player UUIDs/usernames you encounter to the Coral API (api.urchin.gg) and displays
  returned tags. Your key stays in your local config; it is never logged or transmitted
  to us.
- **True Ping:** the client sends the UUIDs of players in your Hypixel games to bordic.xyz and shows the average
  ping it returns. True Ping in the Tab List settings is on by default and can be turned off there. Show Ping in the
  Name Tags settings does the same when you turn it on. No key or account details are sent, and answers are kept in memory only.
- **Denicker:** works out who a nicked player is from what Hypixel already sends your game. If you
  also give it your own key for the Aurora lookup service (bordic.xyz), it sends that service a
  lifetime final-kill or bed count stated in a kill message, the search range you set and your key, and
  gets back a short list of player names. To check a name it can ask Mojang's API for that name's UUID
  and Hypixel's API (with your own Hypixel key) for that player's stats. Results are shown only to you.
  Your keys stay in your local config.
- **Lyrics:** if you turn on Lyrics, the title, artist and length of the song that's playing are sent to
  LRCLIB (lrclib.net) to find its lyrics. LRCLIB also receives your IP address. This can include videos in
  your browser, unless you set Show Media From in the Media Player settings to Spotify. Lyrics are kept in
  memory only.
- **Mojang/Microsoft services:** the launcher downloads game files from Mojang servers
  and authenticates via Microsoft; those services see your IP and account data under
  their own privacy policies.

### 1.4 What we do NOT collect

No real names, no passwords, and **no payment card details** — card data is handled entirely by
**Stripe**, our payment processor, under its own privacy policy. Card numbers never reach any
SourClient system.

**If you buy something**, Stripe's checkout collects your email address and billing country, and
we can see those, the amount, and which Minecraft account the purchase was for, in our Stripe
account. We use them only to deliver the purchase, handle refunds and support, and meet our tax
and record-keeping obligations. Outside a purchase we collect no email address.

**Buying without an account.** You can buy a cosmetic without signing in: you type the Minecraft
name it is for, and we look that name up with Mojang to find the account's UUID, which is what the
cosmetic is delivered to. We keep the UUID with the purchase, as for any purchase; we do not keep
the email on our own servers - it stays in our Stripe account, as above.

Also not collected: apart from the two anti-tamper checks above, and performance data if you turn it on, no telemetry/analytics, no advertising identifiers, no behavioural
profiling, no targeted advertising, and **nothing is ever shared with advertisers or data
brokers.**

### 1.5 Creator Program (only if you apply)

If you apply to the [Creator Program](https://sourclient.com/creators), we store what you put in
the application: your channel links and follower counts, your average views or live viewers, how
often you post, what you make, an **email address** to reply to, the code you would like, any
notes, whether you are under 18, and the version of the
[Creator Program Agreement](https://sourclient.com/creator-agreement) you accepted and when. We do
not ask for a parent or guardian's name to join. If you are under 18 and we invite you to the paid
Sour Creator tier, we then store your **parent or guardian's name and contact details**, because
they accept the Agreement with you.
We use it to decide on the application and to contact you about it.

If you join, we also keep: your tier and code, the months we marked in good standing, the Sour
Gold the program granted you, and, for each player who starts a trial with your code, their
Minecraft UUID, when, and a **salted one-way hash of the network they connected from** — never the
IP address itself. The hash exists only to stop one person farming your code with several
accounts, and means nothing outside our system.

As a Sour Creator, each sale of your cloak is recorded against you (the item, the buyer's and
payer's Minecraft UUIDs, the amount, Stripe's fee, the tax, your share and its payout status) so
your account page can show it and you can be paid. **Payouts go through Stripe Connect**: you give
your identity and bank details to Stripe on Stripe's own pages, and we store only the Stripe
account id, the country you picked, and whether Stripe says the account is ready. We never see
your bank details.

## 2. Legal bases and applicable law

sourama operates from **New Zealand**, so the **Privacy Act 2020** and its 13
Information Privacy Principles apply (https://www.privacy.org.nz/privacy-act-2020/privacy-principles/)
— including collecting only what is necessary (IPP1), security safeguards (IPP5),
access and correction rights (IPP6–7), retention limits (IPP9), and controls on
cross-border disclosure (IPP12).

For users in the EU/UK, the GDPR/UK-GDPR may apply to the backend service
(https://commission.europa.eu/law/law-topic/data-protection/reform/rules-business-and-organisations_en).
Our legal bases are: **performance of a contract** (operating the cloak/account service
you request, and the friends list and messages when you use them) and **legitimate interests**
(rate limiting, abuse prevention, security logging, and acting on a reported conversation), and
**consent** (performance data). You can withdraw it at any time in the launcher under
Settings > Privacy, which stops any further reports.

## 3. Children

SourClient is not directed at children under 13, and the backend does not knowingly
collect personal information from children under 13. Minecraft UUIDs, usernames, and IP
addresses can be "personal information" under the US COPPA rule (see the FTC's COPPA
guidance, https://www.ftc.gov/legal-library/browse/rules/childrens-online-privacy-protection-rule-coppa —
persistent identifiers such as IP addresses count). If we learn that a child under 13
has created backend data, we will delete it. Parents/guardians can contact
contact@sourclient.com to request deletion.

**The Terms of Use set a minimum age of 13 to use the Service, or 16 where that is the local
age of digital consent**, and require a parent or guardian's permission and payment for anyone
under 18 who buys something. That is a condition of use, not only a statement about who we aim
at.

## 4. Sharing

We do not sell or rent personal information. Data is shared only:

- with **Mojang** (session server) to verify account ownership during sign-in;
- with **other SourClient users**, limited to: your cloak image and the fact that your
  UUID has one, plus whichever public-profile details you have left switched on (see 1.1);
- with **other signed-in SourClient users**, the settings profiles you share (see 1.1);
- with **your friends**, limited to: your messages to them, whether you are online or in game,
  your game version, and — unless you turn it off — the server you are on (see 1.1). Someone
  who is not your friend sees none of it;
- with **anyone visiting the website**, for the same public-profile details — the players
  page needs no account to read, so "public" there means public, not "public to other
  users";
- with the **content-moderation provider** used to screen uploads before they are stored
  (currently Sightengine, an EU processor). **The image only** — no username, UUID, IP
  address, or account data is sent with it, and the image is transmitted for classification
  rather than stored by us there. Screening is described in the
  [Content Policy](https://sourclient.com/content-policy); the official-Minecraft-cape check
  runs locally and sends nothing anywhere;
- with infrastructure providers hosting the backend (Oracle Cloud Infrastructure, in
  Australia, and Cloudflare as CDN/proxy) acting as processors — this is also the
  cross-border disclosure for NZ Privacy Act IPP12 purposes: backend data is stored in
  Australia, a jurisdiction with comparable privacy safeguards (the Australian Privacy
  Act 1988);
- with **Stripe**, the payment processor, when you buy something. Stripe receives what a card
  transaction needs, plus your Minecraft UUID so the purchase can be applied to the right
  account. We receive their confirmation, never your card details;
- with **Stripe Connect**, if you are a Sour Creator and set up payouts: Stripe receives your
  email address (from your application) and your Minecraft UUID and code when the account is
  made, and the amount of each payout. Stripe collects your identity and bank details itself;
- with **DeepL** or **Microsoft Translator**, the text of a chat line you translate with Chat Translate
  (see 1.1). It is sent from our backend with nothing about you attached;
- with **minotar.net**, whenever a page showing a Minecraft skin is viewed — see the note in 1.1.
  This one is not a disclosure we make; it is a request the viewer's own browser makes, and it
  carries the viewer's IP address;
- if legally required (e.g. a valid legal demand).

## 5. Retention

- Auth challenges: minutes (single-use, expired entries swept).
- Session tokens: expire automatically (hours; the token TTL is enforced server-side).
- Cloak images: until you replace or delete them, or until removed by moderation.
- Public profile (playtime total, join date, plan, cosmetics, username): until you ask us
  to delete it. Switching yourself off the players page stops it being published; it does
  not by itself erase it.
- Settings profiles you share by code: until you delete the code, or share more than 20 (the oldest stops working).
- Public settings profiles: until you delete them. If staff remove one, it's hidden from everyone but stays in your
  list with the reason until you delete it. Who added it is kept for as long as the profile is. Reports are kept
  until staff close them.
- All of these go when your account data is removed.
- Rate-limit records: minutes, in memory.
- Anti-tamper checks (mod and launcher): a rolling log capped in size (the oldest entries are dropped first). When a check
  points to a copy of our mod or launcher, the UUIDs seen on that copy are kept with that finding.
- **Direct messages: 30 days**, then deleted automatically (checked daily). A conversation is also
  deleted in full if either of you has your account data removed.
- Friends list, requests, blocks and Friends settings: until you change them, or until your
  account data is removed. Removing your data takes you off every other player's friends list
  too. **A block someone else made against you is kept** — it is their safety record, not yours.
- What you are doing (online, in game, server): memory only, gone when you disconnect.
- **A reported conversation**: the copy of its last 50 messages is kept with the report for as
  long as the report is (the report queue is capped in size, and the oldest resolved reports go
  first), so that a decision made on it can be reviewed or appealed.
- **Performance data**: 90 days, then deleted. Backups can keep a copy for about 15 more days.
- Server logs (which may include IPs, UUIDs, usernames): rotated and kept no longer
  than 90 days.
- **Creator Program applications**: while they are open, and for 12 months after a decision, so a
  reapplication can be read against the last one. Ask and we delete a turned-down one sooner.
- **Creator Program membership and the sales ledger**: for as long as you are a member, then for
  7 years, because the ledger is a record of money paid and New Zealand tax law requires us to
  keep those. The trial-start records (UUID, date, network hash) are kept for 13 months, long
  enough to check a month's Gold and a tier review.
- **Staff audit log**: an append-only record of actions that change what an account has or
  whether it can play — plan grants and revokes, bans and unbans, role changes, and purchases.
  Each entry holds the UUID acted on, the action, and when. It exists so that "who took this
  away" and "I paid and did not get it" have answers, which is why it cannot be edited or
  deleted selectively. It is capped at the most recent **20,000 entries**; past that, the oldest
  are dropped. **That is a size limit, not a time limit** — a quiet period means entries live
  longer. Erasure requests are handled as described in section 6.
- **Cloak moderation record**: for each cloak, its rating, where the rating came from, and any
  reports made against it. **A report stores the UUID of the person who made it**, so that the
  same account cannot report one cloak repeatedly to force it out of view. Reports are cleared
  when a cloak is re-rated; the rating itself is kept while the cloak exists.

## 6. Your rights

You can, at any time:

- **See** your data: your cloak image, fetchable directly
  (`GET /cape/<your-uuid>.png`), and your public profile, visible on the players page or
  at `GET /profile/by-name/<your-username>`.
- **Delete** your data: delete your cloak from the launcher (DELETE endpoint) or email
  contact@sourclient.com from a verifiable channel and we will remove your cloak, your
  public profile, your shared settings profiles, your friends list and your conversations, and any
  associated records.
  To end a single friendship or stop someone contacting you, remove or block them in the
  launcher — no request needed.
- **Stop publishing** your data without deleting it: switch yourself off the players page,
  from the first-run screen, your account page, or by asking us.
- **Correct** your data: usernames come from Mojang; change your name there and it
  propagates on next sign-in.
- **Take your data with you** (portability): your public card is already machine-readable at
  `GET /profile/by-name/<your-username>`, and we will send you your full backend record — profile,
  settings, cloak, and any audit entries about your account — as JSON on request.
- **Object** to processing we do on the basis of legitimate interests (rate limiting, abuse
  prevention, security logging). Tell us why and we will stop unless we have grounds that
  override it, and we will say what they are rather than simply refusing.
- **Ask us to pause** (restrict processing) while a complaint, a correction, or an objection is
  being worked out, instead of having to choose between leaving it and deleting it.
- Complain: in NZ, to the Office of the Privacy Commissioner (privacy.org.nz); in the
  EU/UK, to your local supervisory authority.

Performance reports hold nothing that links them to you, so we can't find or delete one you already
sent. They are deleted after 90 days, and backups can keep a copy for about 15 more days.

We answer these within 30 days. There is no charge, and using any of them never costs you
access to the Service or any part of it.

## 7. Security

Backend transport is HTTPS. Session tokens are signed with a server-side secret. On your
device, the Microsoft access and refresh tokens are encrypted at rest with the operating
system's data-protection keystore (Windows DPAPI), bound to your user account. Cloak
uploads are validated (PNG structure and fixed dimensions) and size-limited. Rate limits
apply to auth and upload endpoints. No password database exists to breach. If a data
breach occurs that risks serious harm, we will notify affected users and the NZ Office
of the Privacy Commissioner as required by the Privacy Act 2020.

## 8. Changes

Changes to this policy will be announced via the launcher and/or sourclient.com. The
current version always lives at sourclient.com and in this repository.

## 9. Contact, and our position on an EU representative

sourama — contact@sourclient.com

There is one data controller and it is one person, reachable at the address above. Everything in
section 6 goes there.

**On GDPR Article 27 (an EU/UK representative):** we do not have one, and rather than leave that
unexplained — a representative is what a policy is usually silent about — here is the reasoning.
Article 27 requires a representative unless the processing is occasional, does not involve
large-scale processing of special-category data, and is unlikely to result in a risk to people's
rights and freedoms. SourClient processes a Minecraft UUID, a username, a playtime total, a join
date, an optional image you chose to upload, a friends list and 30 days of messages between
friends, and server logs. It processes no special-category
data at all, sells nothing to advertisers, and profiles nobody. We consider the exemption to
apply. If that assessment is wrong we would rather be told than be right by default: write to the
address above, or complain to your supervisory authority, and we will appoint one.
