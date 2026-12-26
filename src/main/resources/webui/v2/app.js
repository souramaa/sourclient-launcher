(() => {
'use strict';
const win = document.getElementById('win');
const IT = window.ITEMS, BY = Object.fromEntries(IT.map((i) => [i.id, i]));
const TY = Object.fromEntries(D.types.map((t) => [t.k, t]));
const PR = () => D.profiles;
const pinned = (id) => S.pins.includes(id);
const prof = (id) => D.profiles.find((p) => p.id === id) || D.profiles[0];
Object.assign(window.IC, {
  gauge: '<path d="m12 14 4-4"/><path d="M3.34 19a10 10 0 1 1 17.32 0"/>',
  // Quick join's singleplayer worlds: Lucide box
  cube: '<path d="M21 8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16Z"/><path d="m3.3 7 8.7 5 8.7-5"/><path d="M12 22V12"/>',
  reply: '<polyline points="9 17 4 12 9 7"/><path d="M20 18v-2a4 4 0 0 0-4-4H4"/>',
  // Profiles layout: Lucide list, layout-grid small, arrow-up-down; Discover: compass
  list: '<path d="M8 6h13"/><path d="M8 12h13"/><path d="M8 18h13"/><path d="M3 6h.01"/><path d="M3 12h.01"/><path d="M3 18h.01"/>',
  grid9: '<rect x="3" y="3" width="5" height="5" rx="1"/><rect x="9.5" y="3" width="5" height="5" rx="1"/><rect x="16" y="3" width="5" height="5" rx="1"/><rect x="3" y="9.5" width="5" height="5" rx="1"/><rect x="9.5" y="9.5" width="5" height="5" rx="1"/><rect x="16" y="9.5" width="5" height="5" rx="1"/><rect x="3" y="16" width="5" height="5" rx="1"/><rect x="9.5" y="16" width="5" height="5" rx="1"/><rect x="16" y="16" width="5" height="5" rx="1"/>',
  sort: '<path d="m21 16-4 4-4-4"/><path d="M17 20V4"/><path d="m3 8 4-4 4 4"/><path d="M7 4v16"/>',
  compass: '<circle cx="12" cy="12" r="10"/><path d="m16.24 7.76-2.12 6.36-6.36 2.12 2.12-6.36 6.36-2.12z"/>',
  // Game log key beside Play: Lucide square-terminal
  glog: '<rect width="18" height="18" x="3" y="3" rx="2"/><path d="m7 11 2-2-2-2"/><path d="M11 13h4"/>',
  belloff: '<path d="M8.7 3A6 6 0 0 1 18 8a21.3 21.3 0 0 0 .6 5"/><path d="M17 17H3s3-2 3-9a4.67 4.67 0 0 1 .3-1.7"/><path d="M10.3 21a1.94 1.94 0 0 0 3.4 0"/><path d="m2 2 20 20"/>',
});
const ic = (n, s = 18, sw = 1.9) => `<svg width="${s}" height="${s}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="${sw}" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${IC[n] || ''}</svg>`;
const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));
const LOADED = new Set();
window.__ld = (el) => { el.classList.add('ld'); LOADED.add(el.getAttribute('src')); };
const FB = window.IMG_FB = {}; // src -> a fallback picture when it does not load (live.js: site cut-out -> store face)
window.__fb = (el) => { const f = FB[el.getAttribute('src')]; if (f && el.getAttribute('src') !== f) el.setAttribute('src', f); };
// Load/error do not bubble, so listen in the capture phase: one listener instead of inline handlers (CSP).
document.addEventListener('load', (e) => { const t = e.target; if (t && t.hasAttribute && t.hasAttribute('data-ld')) window.__ld(t); }, true);
document.addEventListener('error', (e) => { const t = e.target; if (t && t.hasAttribute && t.hasAttribute('data-fb')) window.__fb(t); }, true);
const im = (src, cls = '', extra = '') => `<img src="${src}" alt="" draggable="false" class="img-in ${LOADED.has(src) ? 'ld' : ''} ${cls}" data-ld data-fb ${extra}>`;
const thumb = (id) => (window.CARD_PIC && window.CARD_PIC(id)) || BY[id].face || (BY[id].type === 'cloak' ? `a/cape/${id}.jpg` : `a/s/${id}.webp`);
const figure = (id) => BY[id].face || (BY[id].type === 'cloak' ? `a/cape/${id}.jpg` : `a/c/${id}.webp`);
const shot = (k) => `a/shot/${k}.jpg`;
const verCls = (v) => v === '1.21.11' ? 'm' : '';
const ver = (p) => `<span class="ver ${verCls(p.ver)}"><i></i>${p.ver} · ${p.loader}</span>`;
const ME = () => D.me || D.accounts[3] || { n: '', head: null };
const hsrc = (h) => /^(data:|https?:|a\/)/.test(h) ? h : `a/head/${h}.png`;
const shotSrc = (s, sq) => s[3] ? (sq ? s[3] : s[4]) : shot(s[0] + (sq ? '-sq' : ''));
// Sample week for the file-opened mock only. In the launcher (window.sour), live.js fills D.wk from real playtime;
// until it has, the cards show nothing rather than made-up numbers.
const WK = () => D.wk || (window.sour
  ? { total: '0m', diff: 'Nothing played this week', top: 'None yet', sessions: '0', streak: '0 days', best: '0 days' }
  : { total: '14h 02m', diff: '5h 33m less than last week', top: 'Hypixel', sessions: '45', streak: '46 days', best: '61 days' });
const pic = (p, sq) => p.icon || shot(p.pic + (sq ? '-sq' : ''));
const greet = () => { const h = new Date().getHours(); return h < 5 ? 'Good evening' : h < 12 ? 'Good morning' : h < 18 ? 'Good afternoon' : 'Good evening'; };
const HOOK = {}; // live.js: startLaunch / stopRun on the real launcher
const head = (n, cls = '') => { const a = D.accounts.find((x) => x.n === n) || D.friends.find((x) => x.n === n) || {}; const h = a.head || (D.heads && D.heads[n]) || (n === ME().n ? ME().head : null);
  return h ? `<img class="head ${cls}" src="${hsrc(h)}" alt="">` : `<span class="ava ${cls}" style="background:${a.col || '#23302a'}">${n ? esc(String(n)[0].toUpperCase()) : ic('user', 14)}</span>`; };
// rounds the TOTAL first: playtime minutes are fractional (session ms / 60000), or the page would show 'h 37.0707...m'
const hm = (x) => { const m = Math.round(Number(x) || 0); return m >= 60 ? `${Math.floor(m / 60)}h ${String(m % 60).padStart(2, '0')}m` : `${m}m`; };

/* ------------------------------------------------------------------ state */
const S = {
  view: 'gold', page: 'home', cosTab: 'wardrobe', cosCat: 'all', cosQ: '',
  worn: { wings: 'wings_phoenix', cloak: null, hat: 'hat_crown_gold', necklace: 'necklace_gold_chain', bandana: null, glasses: null, watch: 'watch_classic_gold', bracelet: null },
  focus: 'wings_phoenix', opts: {}, gear: false,
  ccOn: true, ccSel: 1, ccPage: 0, ccDir: 0, ccCheck: 'good', cc: { zoom: 100, x: 0, y: 0 }, ccView: '3d', ccRot: 152,
  skinSel: 0, skinModel: 'classic', skinCopy: '',
  pins: ['g', 'modern'], sel: 'g', detail: null, dTab: 'mods', modSrc: 'mr', modQ: '', browse: false, browseOut: false, detailOut: false, modCat: 'all', modSort: 'rel', modPick: null, inst: {}, profQ: '', dirty: false,
  wcell: null, widgets: ['week', 'friends', 'quick', 'news', 'shots'], wsize: { week: 't', friends: 's', quick: 's', news: 's', shots: 's', gold: 's', community: 's', streak: 's' }, editing: false,
  setSec: 'appearance', bg: 'autumn', frost: 62, fblur: 40, tint: 3, vig: 50, dim: 30, bgblur: 0, accent: '#087815',
  runs: {}, popHidden: {}, menu: null, dialog: null, closing: false, drawer: null, drawerOut: false, chatWith: null, frView: null, chatMenu: false, chatDraft: '', emojiOpen: false, chats: {},
  frSet: { showServer: true, allowRequests: true, appearOffline: false, sound: false }, blocked: ['xX_Sweaty_Xx'],
  ob: null, obs: {}, tour: null, toast: null, ptRange: '7', shotF: 'All',
  pub: { on: true, playtime: true, plan: true, cosmetics: true, joined: true },
  prefs: { startup: false, close: 'Minimize launcher', autoupd: true, rpc: true, multi: false, verify: true, console: false, repair: true, nfReq: true, nfOnline: true, nfMsg: true, nfUpd: true, nfSound: false },
  hasUpdate: true,
};
const gold = () => S.view !== 'free';
// The home LAYOUT follows the account's own Gold, not the staff view: staff keep every other Gold feature, but a staff
// account that loses Gold gets the free home like anyone else. Before
// the plan is known (first paint) staff keep the old rule.
const homeGold = () => S.view === 'gold' || (S.view === 'staff' && (!D.me || !D.me.n || !!D.me.gold));
/* Profiles page layout and the bottom bar, kept on this PC. pv: cards | compact | list.
   ps: sort - mine (the order they were made in), recent, name, version, played. pg: group - none | version | loader.
   rail: what the bottom bar shows - both (pinned, then the rest) | pinned (pinned only).
   Discover: dm - screen (tick profiles first, the default) | dropdown (the old "Install to" menu);
   dt - which profiles start ticked: play (the one Play starts) | last (your last pick) | none; dl - that last pick. */
const UIP_DEF = { rail: 'both', pv: 'cards', ps: 'mine', pg: 'none', dm: 'screen', dt: 'play', dl: [] };
const UIP = (() => { try { return Object.assign({}, UIP_DEF, JSON.parse(localStorage.getItem('sour.uiPrefs') || '{}')); } catch (e) { return Object.assign({}, UIP_DEF); } })();
const saveUIP = () => { try { localStorage.setItem('sour.uiPrefs', JSON.stringify(UIP)); } catch (e) { /* no storage */ } };
/* More than one game at once (Settings > Run more than one game). One entry per
   profile: { i, p } while starting, 'run' once Minecraft is up. The Play button follows the SELECTED card. */
const RUN = (id) => S.runs[id == null ? S.sel : id];
const RUNNING = () => Object.keys(S.runs);
const opts = (id) => (S.opts[id] = S.opts[id] || { pose: 'standing', size: 1, up: 0, lr: 0, fb: 0, tint: null });

/* entry animations only play the first time a key appears */
let prevK = new Set(), curK = new Set();
const once = (k, cls) => { curK.add(k); return prevK.has(k) ? '' : cls; };

/* ------------------------------------------------------------------ top + bottom */
const NAV = [['home', 'Home'], ['profiles', 'Profiles'], ['discover', 'Discover'], ['cosmetics', 'Cosmetics'], ['playtime', 'Playtime'], ['screenshots', 'Screenshots']];
/* The lime mark takes the accent too, so it matches the recoloured words. Each pixel keeps
   its own lightness and shading and gets the accent's hue; a grey accent greys it. Made once per accent on a canvas;
   the shipped green keeps the original file. */
// The default accent, a deep green. It fills; applyVars derives the readable text shade. A look saved with #2FC24A moves to this.
const ACCENT0 = '#087815';
let markUrl = 'a/mark.png', markFor = ACCENT0;
const hexHsl = (hex) => { const n = parseInt(String(hex).replace('#', ''), 16), r = (n >> 16 & 255) / 255, g = (n >> 8 & 255) / 255, b = (n & 255) / 255;
  const mx = Math.max(r, g, b), mn = Math.min(r, g, b), l = (mx + mn) / 2, d = mx - mn; if (!d) return [0, 0, l];
  const s = d / (1 - Math.abs(2 * l - 1)), h = mx === r ? ((g - b) / d + 6) % 6 : mx === g ? (b - r) / d + 2 : (r - g) / d + 4; return [h * 60, s, l]; };
function markSrc() {
  const a = String(S.accent || ACCENT0).toUpperCase(); if (a === markFor) return markUrl;
  markFor = a; if (a === ACCENT0) { markUrl = 'a/mark.png'; return markUrl; }
  const img = new Image();
  img.onload = () => { if (markFor !== a) return;
    const c = document.createElement('canvas'); c.width = img.naturalWidth; c.height = img.naturalHeight; const g = c.getContext('2d'); g.drawImage(img, 0, 0);
    const px = g.getImageData(0, 0, c.width, c.height), dt = px.data, [H, Sa] = hexHsl(a), k = Math.min(1, Sa / 0.55);
    for (let i = 0; i < dt.length; i += 4) {
      if (!dt[i + 3]) continue;
      const [, s0, l] = hexHsl('#' + ((dt[i] << 16) | (dt[i + 1] << 8) | dt[i + 2]).toString(16).padStart(6, '0'));
      const s = s0 * k, q = l < .5 ? l * (1 + s) : l + s - l * s, p = 2 * l - q, f = (t) => { t = (t + 1) % 1; return t < 1 / 6 ? p + (q - p) * 6 * t : t < .5 ? q : t < 2 / 3 ? p + (q - p) * (2 / 3 - t) * 6 : p; };
      dt[i] = f(H / 360 + 1 / 3) * 255; dt[i + 1] = f(H / 360) * 255; dt[i + 2] = f(H / 360 - 1 / 3) * 255;
    }
    g.putImageData(px, 0, 0); markUrl = c.toDataURL('image/png'); render();
  };
  img.src = 'a/mark.png';
  return markUrl;
}
function Top() {
  const me = ME();
  const nav = NAV.concat(window.LIVE_CREATOR && window.LIVE_CREATOR.on() ? [['creator', 'Creator']] : []);
  return `<header class="top frost">
    <div class="brand" data-a="go" data-v="home" title="Home"><img src="${markSrc()}" alt=""><span><b>SOUR</b> CLIENT</span></div>
    <nav class="nav">${nav.map(([k, n]) => `<button class="${S.page === k || (k === 'home' && (S.page === 'gamelog' || S.page === 'changelog')) ? 'on' : ''}" data-a="go" data-v="${k}" data-tour="nav-${k}">${n}</button>`).join('')}</nav>
    <div class="sp"></div>
    ${/* the "Playing g" pill is gone: Home shows the running game, and the Game log button there */ ''}
    ${S.hasUpdate ? `<button class="updpill" data-a="dlg" data-v="update">${ic('download', 15, 2.2)}Update ready</button>` : ''}
    <button class="ibtn" data-a="drawer" data-v="friends" data-tour="friends" title="Friends">${ic('users', 20)}${frAlerts() ? `<span class="dot">${frAlerts() > 9 ? '9+' : frAlerts()}</span>` : ''}</button>
    <button class="ibtn" data-a="menu" data-v="notifs" data-tour="bell" title="Notifications">${ic('bell', 20)}${window.LIVE_NT && !window.LIVE_NT().unread ? '' : '<span class="dot small"></span>'}</button>
    <button class="ibtn ${S.menu && S.menu.type === 'report' ? 'on' : ''}" data-a="menu" data-v="report" title="Report">${ic('flag', 19)}</button>
    ${!me.n ? `<button class="acct" data-a="dlg" data-v="signin" data-x="add" data-tour="acct">${head('')}<span class="nm">Sign in<small style="color:var(--faint)">Microsoft account</small></span></button>` : `<button class="acct ${S.menu && S.menu.type === 'account' ? 'open' : ''}" data-a="menu" data-v="account" data-tour="acct">
      ${(() => { const r = rankOf(me.n, gold(), me.tier); return `${head(me.n)}<span class="nm"><span style="color:${r.color}">${esc(me.n)}</span><small style="color:${r.sub}">${r.label}</small></span>`; })()}${ic('down', 16)}</button>`}
    <div class="wctl"><button data-a="wmin" title="Minimize"><svg width="12" height="12" viewBox="0 0 12 12"><path d="M1 6h10" stroke="currentColor" stroke-width="1.2"/></svg></button><button data-a="wmax" title="${S.winMax ? 'Restore' : 'Maximize'}">${S.winMax ? '<svg width="11" height="11" viewBox="0 0 11 11"><rect x=".6" y="2.6" width="7.8" height="7.8" fill="none" stroke="currentColor" stroke-width="1.2"/><path d="M2.6 2.6V.6h7.8v7.8h-2" fill="none" stroke="currentColor" stroke-width="1.2"/></svg>' : '<svg width="11" height="11" viewBox="0 0 11 11"><rect x=".6" y=".6" width="9.8" height="9.8" fill="none" stroke="currentColor" stroke-width="1.2"/></svg>'}</button><button class="x" data-a="wclose" title="Close">${ic('x', 15, 1.6)}</button></div>
  </header>`;
}
function railProfiles() {
  // Pinned only (Settings > Launcher): the bar holds the pins and nothing else, however few
  if (UIP.rail === 'pinned') return S.pins.map((id) => D.profiles.find((p) => p.id === id)).filter(Boolean).slice(0, 5);
  const list = [...S.pins.map(prof).filter(Boolean), ...PR().filter((p) => !pinned(p.id))].slice(0, 5);
  // by the profile prof() really returns - an unknown S.sel resolves to a profile already in the list, and must not
  // be added again as a second card
  const cur = prof(S.sel);
  if (cur && !list.find((p) => p.id === cur.id)) list[4] = cur;
  return list;
}
function Bottom() {
  return `<footer class="bottom frost ${once('bottombar', 'barin')}">
    <div class="rail" data-tour="rail">
      ${railProfiles().map((p) => `<button data-flip="rail-${p.id}" class="pcard ${S.sel === p.id ? 'on' : ''}" data-a="pick" data-v="${p.id}" data-ctx="prof" data-id="${p.id}">
        ${im(pic(p, 1))}<span class="t"><b>${pinned(p.id) ? `<span class="pinmark" title="Pinned">${ic('pin', 11, 2.4)}</span>` : ''}${esc(p.name)}</b>${ver(p)}</span>${RUN(p.id) ? `<span class="runtag ${RUN(p.id) === 'run' ? '' : 'busy'}" title="${RUN(p.id) === 'run' ? 'Running' : 'Starting'}">${RUN(p.id) === 'run' ? '<i></i>' : '<span class="spin"></span>'}</span>` : ''}</button>`).join('')}
      ${UIP.rail === 'pinned' && !railProfiles().length ? `<button class="rail-empty" data-a="go" data-v="profiles">${ic('pin', 15, 2.2)}<span><b>Nothing pinned yet</b><span>Pin a profile and it stays here</span></span></button>` : ''}
      <button class="pmore" data-a="menu" data-v="allprof" title="All profiles (${PR().length})" aria-label="All profiles (${PR().length})">${ic('grid', 22)}</button>
    </div>
    <div class="launch">
      ${/* Game log sits beside Play while a log is kept */ ''}
      ${window.LIVE_GLOG && window.LIVE_GLOG.on() ? `<button class="glkey ${window.LIVE_GLOG.running() ? 'live' : ''}" data-a="go" data-v="gamelog" title="Game log" aria-label="Game log">${ic('glog', 20)}<span>Log</span>${window.LIVE_GLOG.running() ? '<i class="glst-dot"></i>' : ''}</button>` : ''}
      <button class="play pl-${PLAY_LOOK} ${RUN() === 'run' ? 'run' : RUN() ? 'busy' : ''}" id="playbtn" data-a="play" data-tour="play">${playHTML()}</button>
    </div>
  </footer>`;
}
const STEPS = ['Checking 1,284 game files', 'Checking 42 mods, updating 3', 'Downloading 1.8.9 assets', 'Starting Minecraft'];
function statusHTML(id) {
  const L = RUN(id);
  if (!L) return '';
  if (L === 'run') return `<b><i class="ok"></i>Running</b><span>${RUNNING().length > 1 ? 'Alongside ' + RUNNING().filter((x) => x !== id).map((x) => esc(prof(x).name)).join(', ') : 'The launcher minimises while you play.'}</span>`;
  const steps = L.steps || STEPS, pct = L.pct != null ? Math.round(L.pct) : Math.round(((L.i + L.p) / steps.length) * 100);
  return `<b><span class="spin" style="width:13px;height:13px;border-width:2px"></span><span class="lsl" title="${esc(L.label || steps[L.i])}">${esc(L.label || steps[L.i])}</span></b><div class="track"><i style="width:${pct}%"></i></div><span class="num">Step ${Math.min(L.i, steps.length - 1) + 1} of ${steps.length} · ${pct}%</span>`;
}
function LaunchPop() {
  if (S.ob != null) return '';
  const ids = RUNNING().filter((id) => !S.popHidden[id]);
  if (!ids.length) return '';
  return `<div class="lpops">${ids.map((id) => { const p = prof(id), run = RUN(id) === 'run';
    return `<div class="lpop ${once('lpop' + id, 'in')}" data-key="lp-${id}" role="status">${im(pic(p, 1))}
    <div class="t"><b>${run ? esc(p.name) + ' is running' : 'Starting ' + esc(p.name)}</b><div class="lstat" data-run="${id}">${statusHTML(id)}</div>
      ${run ? `<div class="lpact"><button class="btn sm" data-a="stopask" data-v="${id}">Stop</button></div>`
        : RUN(id).stopping ? '' : `<div class="lpact"><button class="btn sm" data-a="launchcancel" data-v="${id}">Cancel</button></div>`}</div>
    <button class="x" data-a="lpopx" data-v="${id}" title="Hide" aria-label="Hide">${ic('x', 15)}</button></div>`; }).join('')}</div>`;
}
/* Play. Three looks, picked by
   PLAY_LOOK: a = keycap (solid accent, a lit top edge and a pressed-in bottom edge), b = dark key with an accent
   ring and an accent play disc, c = pill with the profile's own picture. All three say which profile Play starts.
   localStorage sour.playLook overrides it for the screenshots; the default is a. */
// d: a graphite
// button with a rounded green key - see the .pl-d CSS. The older looks stay reachable through localStorage.
const PLAY_LOOK = (() => { try { const v = localStorage.getItem('sour.playLook'); return ['a', 'b', 'c', 'd'].includes(v) ? v : 'd'; } catch (e) { return 'd'; } })();
function playHTML() {
  const p = prof(S.sel);
  if (PLAY_LOOK === 'd') {
    // One layout in every state: title + profile left, the key right. Two stacked layers per
    // busy state cross-fade on hover exactly as before (Launching -> Cancel, Running -> Stop).
    const lay = (cls, t, key, off) => `<span class="${cls}"><span class="pl-d-t"><b>${t}</b><small>${esc(p.name)} · ${esc(p.ver)}</small></span><span class="pl-d-go${off ? ' off' : ''}">${key}</span></span>`;
    if (RUN() === 'run') return lay('pl-run', 'Running', '<i class="pl-dot"></i>', 1) + lay('pl-stop', 'Stop', ic('stop', 16), 1);
    if (RUN()) return RUN().stopping ? lay('pl-stopping', 'Cancelling', '<span class="spin"></span>', 1)
      : lay('pl-busy', 'Launching', '<span class="spin"></span>', 1) + lay('pl-cancel', 'Cancel', ic('x', 17, 2.2), 1);
    return `<span class="pl-d-t"><b>Play</b><small>${esc(p.name)} · ${esc(p.ver)}</small></span><span class="pl-d-go">${ic('play', 20)}</span>`;
  }
  // Running: says Running, and turns into Stop only under the pointer, like Launching/Cancel.
  if (RUN() === 'run') return `<span class="pl-run"><i class="pl-dot"></i><span style="font-size:18px">Running</span></span><span class="pl-stop">${ic('stop', 20)}<span style="font-size:18px">Stop</span></span>`;
  // Starting: Play turns into Cancel on hover, so an accidental launch can be stopped.
  if (RUN()) return RUN().stopping ? `<span class="pl-stopping"><span class="spin"></span><span style="font-size:18px">Cancelling…</span></span>`
    : `<span class="pl-busy"><span class="spin"></span><span style="font-size:18px">Launching</span></span><span class="pl-cancel">${ic('x', 18)}<span style="font-size:18px">Cancel</span></span>`;
  const who = `<small>${esc(p.name)} · ${esc(p.ver)}</small>`;
  if (PLAY_LOOK === 'a') return `<span class="pl-stack"><span class="pl-top">${ic('play', 17)}Play</span>${who}</span>`;
  const lead = PLAY_LOOK === 'c' ? `<span class="pl-pic">${im(pic(p, 1))}</span>` : `<span class="pl-disc">${ic('play', 16)}</span>`;
  return `${lead}<span class="sub">Play${who}</span>`;
}

/* ------------------------------------------------------------------ home */
const WDEF = {
  week: { n: 'Last 7 days', ico: 'clock' }, friends: { n: 'Friends', ico: 'users' }, quick: { n: 'Quick join', ico: 'server' }, news: { n: 'News', ico: 'spark' },
  shots: { n: 'Latest screenshots', ico: 'camera' }, gold: { n: 'Sour Gold', ico: 'crown' }, community: { n: 'Discord', ico: 'chat' }, streak: { n: 'Streak', ico: 'zap' },
};
/* Each widget size shows more, not the same thing stretched. Small = the headline; tall adds rows
   below; wide puts a second column beside it. */
const wStats = () => [['Top server', esc(WK().top)], ['Sessions', WK().sessions], ['Streak', WK().streak]];
// the last n days, oldest first, as [Date, minutes] (live.js fills D.days from playtime; the mock makes some up)
const wDays = (n) => { const src = D.days || [], out = []; for (let i = n - 1; i >= 0; i--) { const d = new Date(); d.setHours(0, 0, 0, 0); d.setDate(d.getDate() - i); out.push([d, src.length > i ? src[src.length - 1 - i] : 0]); } return out; };
function dayGrid(n, cols) {
  const days = wDays(n), max = Math.max(60, ...days.map((d) => d[1]));
  return `<div class="wdays" style="grid-template-columns:repeat(${cols},1fr)">${days.map(([d, m], i) => `<i class="${m ? 'on' : ''} ${i === n - 1 ? 'today' : ''}" style="${m ? `opacity:${(0.45 + 0.55 * Math.min(1, m / max)).toFixed(2)}` : ''}" ${tip(i === n - 1 ? 'Today' : d.toLocaleDateString('en-GB', { weekday: 'short', day: 'numeric', month: 'short' }), m ? hm(m) : 'Not played')}></i>`).join('')}</div>`;
}
function widgetBody(k, sz0) {
  const sz = sz0 || S.wsize[k];
  if (k === 'week' && sz === 'w') {
    const max = Math.max(1, ...D.week.map((d) => d[1]));
    return `<div class="wcols"><div style="flex:none;width:200px;display:flex;flex-direction:column;justify-content:center"><div class="big">${WK().total}</div><div style="font-size:12.5px;color:var(--mute);margin-top:6px">${esc(WK().diff)}</div></div>
      <div class="bars" style="height:auto;align-self:stretch;flex:1">${D.week.map(([d, m], i) => `<div ${tip(i === 6 ? 'Today' : dayName(6 - i), hm(m))}><i class="${i === 6 ? 'on' : ''}" style="height:${Math.max(6, (m / max) * 100)}%"></i><small>${d}</small></div>`).join('')}</div>
      <div class="wside">${wStats().map(([a, b]) => `<div class="wstat"><span>${a}</span><b>${b}</b></div>`).join('')}</div></div>`;
  }
  if (k === 'week') {
    const max = Math.max(1, ...D.week.map((d) => d[1]));
    return `<div><div class="big">${WK().total}</div><div style="font-size:12.5px;color:var(--mute);margin-top:6px">${esc(WK().diff)}</div></div>
      <div class="bars ${sz === 't' ? '' : 'fill'}">${D.week.map(([d, m], i) => `<div ${tip(i === 6 ? 'Today' : dayName(6 - i), hm(m))}><i class="${i === 6 ? 'on' : ''}" style="height:${Math.max(6, (m / max) * 100)}%"></i><small>${d}</small></div>`).join('')}</div>
      ${sz === 't' ? `<div style="display:grid;grid-template-columns:repeat(3,1fr);gap:8px;padding-top:6px;border-top:1px solid var(--line)">${wStats().map(([a, b]) => `<div><div style="font-size:11.5px;color:var(--faint)">${a}</div><b style="font-size:13.5px">${b}</b></div>`).join('')}</div>
      <div><button class="wsub" data-a="ptall" ${tip('All sessions', 'Every session you have played, newest first')}>Recent sessions${ic('right', 13, 2.4)}</button>${D.sessions.slice(0, 2).map((s) => `<div class="srow"><span class="t"><b>${esc(s.srv)}</b><span>${s.when} · ${esc(s.prof)}</span></span><b class="num" style="font-size:13px">${s.len}</b></div>`).join('')}</div>` : ''}`;
  }
  if (k === 'friends') {
    const on = D.friends.filter((f) => f.on);
    // A friend row is two lines (49px), so the short card used to hold ONE friend.
    // The short card now draws one-line rows (name, then status beside it) and fits three; the tall one keeps five full rows.
    const n = sz === 't' ? 5 : sz === 'w' ? 6 : 3, cr = sz === 't' ? '' : ' c';
    // Nobody online: the card stood empty. Show who was on most recently instead, dimmed.
    const ago = (st) => { const m = /(\d+|an?)\s+(minute|hour|day|week|month|year)/.exec(st || ''); if (!m) return 1e12; const k = { minute: 1, hour: 60, day: 1440, week: 10080, month: 43200, year: 525600 }[m[2]]; return (/^\d/.test(m[1]) ? +m[1] : 1) * k; };
    const total = D.friendsTotal != null ? D.friendsTotal : D.friends.length;
    if (!on.length) {
      // Only friends with a real "last online" time: someone never seen online is no help here.
      const recent = D.friends.filter((f) => ago(f.st) < 1e12).sort((a, b) => ago(a.st) - ago(b.st)).slice(0, n);
      const line = total ? 'No friends online right now' : 'No friends yet';
      const sub = total ? '' : 'Add one from the Friends panel';
      return `<div class="${sz === 'w' ? 'wfr2' : ''}" style="display:flex;flex-direction:column;gap:9px;flex:1;min-height:0;overflow:hidden">${recent.length ? recent.map((f) => `<div class="frow${cr}" style="opacity:.6"><span class="on-dot off">${head(f.n)}</span><span class="t">${frName(f.n)}<span>${esc(f.st)}</span></span></div>`).join('')
        : `<div class="fr-none"><b>${line}</b>${sub ? `<span>${sub}</span>` : ''}</div>`}</div>
      <div style="margin-top:auto;font-size:12.5px;color:var(--mute)">${recent.length ? 'Nobody online · ' : ''}<b style="color:var(--fg)">${total}</b> ${total === 1 ? 'friend' : 'friends'}</div>`;
    }
    // Fewer online than the card holds: the rest of the rows show who was on most recently, dimmed, so one
    // friend does not sit above a big empty gap.
    const fill = D.friends.filter((f) => !f.on && ago(f.st) < 1e12).sort((x, y) => ago(x.st) - ago(y.st)).slice(0, Math.max(0, n - on.length));
    return `<div class="${sz === 'w' ? 'wfr2' : ''}" style="display:flex;flex-direction:column;gap:9px;flex:1;min-height:0;overflow:hidden">${on.slice(0, n).map((f) => `<div class="frow${cr}"><span class="on-dot ${f.on === 2 ? 'idle' : ''}">${head(f.n)}</span><span class="t">${frName(f.n)}<span>${esc(f.st)}</span></span>${f.join ? `<button class="btn sm" style="margin-left:auto" data-a="joinfriend" data-v="${esc(f.n)}">Join</button>` : ''}</div>`).join('')}${fill.map((f) => `<div class="frow${cr}" style="opacity:.55"><span class="on-dot off">${head(f.n)}</span><span class="t">${frName(f.n)}<span>${esc(f.st)}</span></span></div>`).join('')}</div>
      <div style="margin-top:auto;font-size:12.5px;color:var(--mute)"><b style="color:var(--fg)">${on.length}</b> online · <b style="color:var(--fg)">${D.friendsTotal != null ? D.friendsTotal : 14}</b> ${D.friendsTotal === 1 ? 'friend' : 'friends'}</div>`;
  }
  if (k === 'quick') {
    // Singleplayer worlds too: your newest worlds take half the rows, servers the rest
    const n = sz === 's' ? 2 : 4, wl = quickWorlds(S.sel, prof(S.sel).ver).slice(0, Math.floor(n / 2));
    const list = quickServers(prof(S.sel).ver).slice(0, n - wl.length);
    return `<div class="${sz === 'w' ? 'wq2' : ''}">${wl.map((w) => `<div class="srow"><span class="sico" style="background:#4fbf7322;color:#4fbf73">${ic('cube', 15)}</span><span class="t"><b>${esc(w.f)}</b><span>Singleplayer${w.t ? ' · ' + agoText(w.t) : ''}</span></span><button class="btn sm" data-a="quickworld" data-v="${esc(w.f)}">${ic('play', 12)}Play</button></div>`).join('')}${list.map((s) => { const st = qjStatus(s.a), icon = (st && st.icon) || (D.srvIcons || {})[baseHost(s.a)]; return `<div class="srow">${icon ? `<span class="sico" style="background:none"><img src="${esc(icon)}" alt="" style="width:100%;height:100%;border-radius:inherit;image-rendering:pixelated;object-fit:cover"></span>` : `<span class="sico" style="background:${s.c}22;color:${s.c}">${esc(s.l)}</span>`}<span class="t"><b>${esc(s.n)}</b><span>${st && st.ok && st.online != null ? qjLine(st) : s.m ? hm(Math.round(s.m)) + ' played' : esc(s.a)}</span></span><button class="btn sm" data-a="quickjoin" data-v="${esc(s.a)}">${ic('play', 12)}Join</button></div>`; }).join('')}</div>`;
  }
  if (k === 'news') return storiesBody(sz);
  if (k === 'news0') return `<div class="news"><b style="font-family:var(--display);font-size:15px">Sour Client ${esc((window.LIVE_UPD && window.LIVE_UPD.ver) || '1.1.13')}</b><ul>${D.news.slice(0, sz === 't' ? 4 : 2).map((n) => `<li>${n}</li>`).join('')}</ul><button class="btn sm ghost" style="align-self:flex-start;margin-left:-10px" data-a="${window.LIVE_CL && window.LIVE_CL.has() ? 'changelog' : window.sour ? 'openurl' : 'toast'}" data-v="${window.LIVE_CL && window.LIVE_CL.has() ? '' : window.sour ? 'https://sourclient.com/changelog.html' : 'Opens the full changelog'}">Read all changes ${ic('right', 14)}</button></div>`;
  if (k === 'shots' && D.shotsLoading) return `<div class="shotstrip ${sz === 'w' ? 'six' : ''}">${'<i class="shot-ph"></i>'.repeat(sz === 's' ? 3 : 6)}</div>`;
  if (k === 'shots') return `<div class="shotstrip ${sz === 'w' ? 'six' : ''}">${D.shots.slice(0, sz === 's' ? 3 : 6).map((s) => `<button data-a="shotview" data-v="${s[0]}">${im(shotSrc(s, 1))}</button>`).join('')}</div>`;
  if (k === 'gold' && !gold()) return `<div class="wgold art ${sz === 'w' ? 'wide' : ''}"><div class="gad-pile ${once('wgpile', 'in')}" aria-hidden="true"><div class="gad-fan">${pileImgs(GOLD_AD_PILE)}</div></div><b>Make the client yours</b>
      <div class="wg-perks">${[['image', 'Any image or GIF as your cloak'], ['crown', 'A gold mark next to your name'], ['grid', 'Your own home layout and colours']].slice(0, sz === 's' ? 2 : 3).map(([i, t]) => `<span>${ic(i, 15, 2.1)}${t}</span>`).join('')}</div>
      <button class="btn sm gold" data-a="dlg" data-v="goldUpsell">${ic('crown', 14, 2.2)}Get Sour Gold</button></div>`;
  if (k === 'gold') return gold() ? `<div style="display:flex;flex-direction:column;gap:6px"><b style="font-family:var(--display);font-size:18px;color:var(--gold-hi)">Lifetime member</b><span style="font-size:12.5px;color:var(--mute);line-height:1.45">Custom cloak, home layout, backgrounds and accent colours are unlocked.</span></div><button class="btn sm" style="margin-top:auto;align-self:flex-start" data-a="go" data-v="cosmetics:cloak">${ic('image', 14)}Edit custom cloak</button>`
    : `<div style="display:flex;flex-direction:column;gap:6px"><b style="font-family:var(--display);font-size:18px;color:var(--gold-hi)">Try Sour Gold</b><span style="font-size:12.5px;color:var(--mute);line-height:1.45">Upload your own cloak, arrange this page, pick any background.</span></div><button class="btn sm gold" style="margin-top:auto;align-self:flex-start" data-a="dlg" data-v="goldUpsell">See what you get</button>`;
  if (k === 'community') return `<div style="display:flex;flex-direction:column;gap:6px"><b style="font-family:var(--display);font-size:18px">Sour Client Discord</b><span style="font-size:12.5px;color:var(--mute)">Ask for help, find a party, see new cosmetics first.</span></div><button class="btn sm" style="margin-top:auto;align-self:flex-start;background:#5865F2;box-shadow:none" data-a="${window.sour ? 'openurl' : 'toast'}" data-v="${window.sour ? 'https://discord.gg/HNhbhrHRtW' : 'Opens the Sour Client Discord'}">Open Discord ${ic('ext', 13)}</button>`;
  if (k === 'streak') {
    const head0 = `<div class="big">${WK().streak}</div><span style="font-size:12.5px;color:var(--mute)">Play today to keep it going. Your best was ${WK().best}.</span>`;
    if (sz === 'w') return `<div class="wcols"><div style="display:flex;flex-direction:column;gap:8px;min-width:0">${head0}</div><div class="wside" style="width:auto;flex:1;max-width:440px"><span class="wcap">Last 14 days</span>${dayGrid(14, 14)}</div></div>`;
    if (sz === 't') return `${head0}<div style="margin-top:auto;display:flex;flex-direction:column;gap:6px"><span class="wcap">Last 4 weeks</span>${dayGrid(28, 7)}</div>`;
    return head0;
  }
  return '';
}
/* Quick join: common servers for the selected profile's version until playtime shows which ones you really play
   (10 minutes or more on that version), then those first, most played on top. */
const QJ_KNOWN = [
  { n: 'Hypixel', a: 'mc.hypixel.net', c: '#e3b341', v: ['1.8.9', '1.12.2', '1.21.11'] },
  { n: 'Minemen Club', a: 'as.minemen.club', c: '#e05252', v: ['1.8.9', '1.12.2'] },
  { n: 'PvP Legacy', a: 'pvplegacy.net', c: '#d9534f', v: ['1.8.9'] },
  { n: 'Bedwars Practice', a: 'bedwarspractice.club', c: '#5aa9e6', v: ['1.8.9'] },
  { n: 'DonutSMP', a: 'donutsmp.net', c: '#c58af9', v: ['1.21.11'] },
  { n: 'Pika Network', a: 'play.pika-network.net', c: '#5aa9e6', v: ['1.21.11'] },
  { n: 'CubeCraft', a: 'play.cubecraft.net', c: '#4fbf73', v: ['1.21.11'] },
];
/* Quick join's worlds: the saves the launcher found for this profile (home.worlds), newest first. Not on 1.12.2: it has
   no way in (1.8.9's mod opens one from the title screen; 1.20+ takes --quickPlaySingleplayer). */
function quickWorlds(id, ver) {
  if (ver === '1.12.2') return [];
  return ((D.worlds || {})[id] || []).filter((w) => w && w.f);
}
function agoText(ms) {
  const m = Math.max(0, Math.round((Date.now() - ms) / 60000));
  if (m < 60) return m <= 1 ? 'just now' : m + ' min ago';
  const h = Math.round(m / 60); if (h < 24) return h + (h === 1 ? ' hour ago' : ' hours ago');
  const d = Math.round(h / 24); return d + (d === 1 ? ' day ago' : ' days ago');
}
const QJ_COLS = ['#e3b341', '#5aa9e6', '#e05252', '#4fbf73', '#c58af9', '#f08a4b'];
// Quick join's live line: live.js pings the shown servers (home.serverStatus) and keeps D.srvStatus; asking for
// one here is what puts it on that list. "21,304 online · 38 ms", the ping tinted the way the server list tints its bars.
const qjStatus = (a) => { if (HOOK.srvWant) HOOK.srvWant(a); return (D.srvStatus || {})[String(a).toLowerCase()]; };
const qjLine = (st) => `${Number(st.online).toLocaleString('en-US')} online${st.ping != null ? ` · <span style="color:${st.ping < 80 ? 'var(--zest-hi)' : st.ping < 160 ? '#E0B04A' : '#F06A6A'}">${st.ping} ms</span>` : ''}`;
const baseHost = (a) => String(a).toLowerCase().replace(/:\d+$/, '').split('.').slice(-2).join('.');
function quickServers(ver) {
  const played = Object.entries((D.playedSrv || {})[ver] || {}).filter(([a, m]) => m >= 10 && a !== 'no server').sort((x, y) => y[1] - x[1]);
  const out = [], seen = new Set();
  played.forEach(([a, m]) => { const b = baseHost(a); if (seen.has(b)) return; seen.add(b);
    const k = QJ_KNOWN.find((x) => baseHost(x.a) === b);
    const nm = k ? k.n : b.split('.')[0].replace(/^./, (c) => c.toUpperCase());
    out.push({ n: nm, a, m, c: k ? k.c : QJ_COLS[out.length % QJ_COLS.length], l: nm[0].toUpperCase() }); });
  QJ_KNOWN.filter((x) => x.v.includes(ver) || !QJ_KNOWN.some((y) => y.v.includes(ver))).forEach((x) => { if (!seen.has(baseHost(x.a))) { seen.add(baseHost(x.a)); out.push(Object.assign({ l: x.n[0], m: 0 }, x)); } });
  return out;
}
function Widget(k, place) {
  const d = WDEF[k], sz = (!homeGold() && FREE_WSIZE[k]) || S.wsize[k];
  // Not editing: the whole card opens its page, the arrow stays as the visible hint.
  const link = S.editing ? null : { week: ['go', 'playtime'], friends: ['drawer', 'friends'], shots: ['go', 'screenshots'], streak: ['go', 'playtime'] }[k];
  return `<section data-flip="w-${k}" class="w frost ${sz === 't' ? 'tall' : sz === 'w' ? 'wide' : ''} ${link ? 'wlink' : ''}" data-w="${k}" ${link ? `data-a="${link[0]}" data-v="${link[1]}"` : ''}${place ? ` style="${place}"` : ''}>
    ${S.editing ? `<button class="w-x" data-a="wremove" data-v="${k}" title="Remove">${ic('x', 14, 2.4)}</button>` : ''}
    <div class="w-h"><span style="display:flex;align-items:center;gap:7px">${S.editing ? ic('grip', 15) : ''}${k === 'gold' && !gold() ? `<span style="color:var(--gold-hi);display:inline-flex">${ic('crown', 14, 2.2)}</span>Sour Gold` : d.n}</span>${S.editing ? `<div class="w-sz"><div class="seg" style="padding:2px">${[['s', 'Small'], ['t', 'Tall'], ['w', 'Wide']].map(([v, n]) => `<button class="${sz === v ? 'on' : ''}" style="padding:3px 7px;font-size:11px" data-a="wsize" data-v="${k}:${v}">${n}</button>`).join('')}</div></div>` : ''}${S.editing || !{ week: 1, friends: 1, shots: 1 }[k] ? '' : `<button data-a="${k === 'friends' ? 'drawer' : 'go'}" data-v="${k === 'week' ? 'playtime' : k === 'friends' ? 'friends' : 'screenshots'}" title="Open">${ic('right', 16)}</button>`}</div>
    ${widgetBody(k, sz)}
  </section>`;
}
function Home() {
  const avail = Object.keys(WDEF).filter((k) => !S.widgets.includes(k));
  return `<div class="home">
    <div class="hero">
      <h2>${greet()},<br>${esc(ME().n)}</h2>
    </div>
    <div class="board ${S.editing ? 'editing' : ''}" data-tour="board">
      <div class="board-head">${S.editing ? (avail.length ? `<div class="wgadd"><span>Add</span>${avail.map((k) => `<button data-a="wadd" data-v="${k}" title="Add ${esc(WDEF[k].n)}">${ic(WDEF[k].ico, 14)}${WDEF[k].n}</button>`).join('')}</div>` : '<span>Drag a widget to any free space.</span>') : '<span></span>'}
        ${S.editing && homeGold() ? `<button class="btn sm ghost" data-a="wreset">Reset layout</button><button class="btn sm pri" data-a="wedit">${ic('check', 15, 2.4)}Done</button>`
          : `${homeGold() ? `<button class="btn sm frost" data-a="wedit">${ic('move', 15)}Edit layout</button>` : ''}`}</div>
    </div>
    ${WidgetGrid()}
  </div>`;
}

/* Home widget grid: sorted by default, never on the greeting. The whole home below the Edit layout row is a
   grid of widget-sized slots (as many ~374px columns as fit, stretched to fill the width, and 166px rows); a small widget
   takes one slot, tall 1x2, wide 2x1, so there are no half-offset positions. S.wcell keeps each moved widget's [col, row]; anything without a valid cell
   (new, never moved, or pushed off by a smaller window) goes to its default slot or the nearest free one. Cells the
   greeting covers are never used. In Edit layout a widget follows the pointer and a ghost shows the cells it will
   take; dropped on taken cells it goes to the nearest free ones. Reset layout clears S.wcell. */
const WG_MINW = 360, WG_GAP = 12, WG_ROWH = 166, WG_HEAD = 42;
// the default (the old board): two columns against the right edge, counted from the right so a wide window keeps it there
const WG_DEF = { week: [-2, 0], friends: [-1, 0], quick: [-1, 1], news: [-2, 2], shots: [-1, 2] };
// free accounts: News beside the tall week card, the Gold banner across the row under both
const WG_FREE = { week: [-2, 0], friends: [-1, 0], news: [-1, 1], gold: [-2, 2] };
const wgSpan = (k) => { const sz = (!homeGold() && FREE_WSIZE[k]) || S.wsize[k]; return sz === 'w' ? [2, 1] : sz === 't' ? [1, 2] : [1, 1]; };
let wgHero = null; // the greeting's box in grid-layer px, measured after each render (wgMeasure)
function wgGeo() {
  const h = win.querySelector('.home'), rw = h ? h.clientWidth - 56 : W - 56, rh = (h ? h.clientHeight - 46 : H - 212) - WG_HEAD;
  const cols = Math.max(2, Math.floor((rw + WG_GAP) / (WG_MINW + WG_GAP))), cw = (rw - (cols - 1) * WG_GAP) / cols;
  return { cols, cw, rows: Math.max(1, Math.floor((rh + WG_GAP) / (WG_ROWH + WG_GAP))), rw, rh };
}
const wgBox = (g, c, r, sc, sr) => [c * (g.cw + WG_GAP), r * (WG_ROWH + WG_GAP), sc * g.cw + (sc - 1) * WG_GAP, sr * WG_ROWH + (sr - 1) * WG_GAP];
// cells nothing may use: off the grid, or under the greeting
function wgBlocked(g) {
  const b = new Set();
  if (wgHero) for (let r = 0; r < g.rows; r++) for (let c = 0; c < g.cols; c++) {
    const [x, y, w, h] = wgBox(g, c, r, 1, 1), [hx, hy, hw, hh] = wgHero;
    if (x < hx + hw && x + w > hx && y < hy + hh && y + h > hy) b.add(c + ',' + r);
  }
  return b;
}
const wgFits = (g, used, c, r, sc, sr) => {
  if (c < 0 || r < 0 || c + sc > g.cols || r + sr > g.rows) return false;
  for (let y = r; y < r + sr; y++) for (let x = c; x < c + sc; x++) if (used.has(x + ',' + y)) return false;
  return true;
};
const wgTake = (used, c, r, sc, sr) => { for (let y = r; y < r + sr; y++) for (let x = c; x < c + sc; x++) used.add(x + ',' + y); };
function wgNearest(g, used, c0, r0, sc, sr) {
  let best = null, bd = Infinity;
  for (let r = 0; r + sr <= g.rows; r++) for (let c = 0; c + sc <= g.cols; c++) {
    const d = (c - c0) * (c - c0) + (r - r0) * (r - r0) * 1.4;
    if (d < bd && wgFits(g, used, c, r, sc, sr)) { bd = d; best = [c, r]; }
  }
  return best;
}
// every shown widget's cell: saved ones first (in order), then the rest at their default or the nearest free cell.
// `skip` leaves one widget out (the one being dragged), so the ghost can be worked out against the others.
// A saved cell on the right half of the board is kept counted from the RIGHT edge (negative column), so a wider or
// narrower window keeps it against that edge. Left-half cells stay counted from the left.
function wgSave(g, cells) {
  const o = {};
  Object.keys(cells).forEach((k) => { const p = cells[k]; if (!Array.isArray(p)) return;
    const c = p[0] < 0 ? g.cols + p[0] : p[0], [sc] = wgSpan(k);
    o[k] = [c + sc / 2 >= g.cols / 2 ? c - g.cols : c, p[1]]; });
  return o;
}
const wgAbs = (g, p) => (Array.isArray(p) && p[0] < 0 ? [g.cols + p[0], p[1]] : p);
function wgLayout(g, skip) {
  if (S.wcellOld && S.wcell) { S.wcell = wgSave(g, S.wcell); S.wcellOld = false; } // an older save: all counted from the left
  const used = wgBlocked(g), out = {}, ks = homeWidgets().filter((k) => k !== skip), cells = (homeGold() && S.wcell) || {};
  const later = [];
  ks.forEach((k) => { const p = wgAbs(g, cells[k]), [sc, sr] = wgSpan(k);
    if (Array.isArray(p) && wgFits(g, used, p[0], p[1], sc, sr)) { out[k] = p; wgTake(used, p[0], p[1], sc, sr); } else later.push(k); });
  later.forEach((k) => { const [sc, sr] = wgSpan(k), def = homeGold() ? WG_DEF : WG_FREE, d = def[k] ? [g.cols + def[k][0], def[k][1]] : [g.cols - sc, 0], p = wgNearest(g, used, d[0], d[1], sc, sr);
    if (p) { out[k] = p; wgTake(used, p[0], p[1], sc, sr); } });
  return { out, used };
}
function wgMeasure() {
  const lay = win.querySelector('.wgl'), h2 = win.querySelector('.hero h2');
  if (!lay || !h2) return;
  const o = lay.getBoundingClientRect(), r = h2.getBoundingClientRect();
  const box = [(r.left - o.left) / SC, (r.top - o.top) / SC, r.width / SC, r.height / SC].map(Math.round);
  if (!wgHero || box.some((v, i) => Math.abs(v - wgHero[i]) > 2)) { wgHero = box; requestAnimationFrame(render); }
}
// News text that does not fit scrolls, and fades out at the edge where more is hidden. The classes say which edges have more: fb = below, ft = above.
function storyFade() {
  win.querySelectorAll('.st-txt').forEach((el) => {
    const set = () => { const more = el.scrollHeight - el.clientHeight > 1; el.classList.toggle('fb', more && el.scrollTop + el.clientHeight < el.scrollHeight - 1); el.classList.toggle('ft', more && el.scrollTop > 1); };
    if (!el._fade) { el._fade = 1; el.addEventListener('scroll', set, { passive: true }); }
    set();
  });
}
// A render during a widget drag (a friends push, the Quick join ping) rewrites the widget's class and style, so it
// dropped back under its neighbours and its position snapped. Put the drag state back after each one.
function wgKeepDrag() {
  const d = wgDrag;
  if (!d || !d.on) { win.querySelectorAll('.wgghost').forEach((n) => n.remove()); return; } // never a ghost left behind

  const el = win.querySelector(`.wgl > .w[data-w="${d.k}"]`); if (!el) return;
  d.el = el; el.classList.add('wmoving'); el.style.zIndex = '30';
  if (d.x != null) { el.style.left = d.x + 'px'; el.style.top = d.y + 'px'; }
  if (d.ghost && !d.ghost.isConnected) el.parentNode.appendChild(d.ghost);
  const o = d.hk && win.querySelector(`.wgl > .w[data-w="${d.hk}"]`);
  if (o) { if (d.swap) { o.style.left = d.swap.ob[0] + 'px'; o.style.top = d.swap.ob[1] + 'px'; o.classList.add('wswapped'); } else if (d.hT) o.classList.add('wswapwait'); }
}
HOOK.afterRender = () => { wgMeasure(); storyFade(); wgKeepDrag(); }; // live.js chains its own hooks after this one
function WidgetGrid() {
  const g = wgGeo(), { out } = wgLayout(g), blocked = S.editing ? wgBlocked(g) : null;
  const cells = S.editing ? (() => { let h = ''; for (let r = 0; r < g.rows; r++) for (let c = 0; c < g.cols; c++) { if (blocked.has(c + ',' + r)) continue;
    const [x, y, w, hh] = wgBox(g, c, r, 1, 1); h += `<i style="left:${x}px;top:${y}px;width:${w}px;height:${hh}px"></i>`; } return `<div class="wgcells">${h}</div>`; })() : '';
  const ws = homeWidgets().filter((k) => out[k]).map((k) => { const [sc, sr] = wgSpan(k), [x, y, w, h] = wgBox(g, out[k][0], out[k][1], sc, sr);
    return Widget(k, `left:${x}px;top:${y}px;width:${w}px;height:${h}px`); }).join('');
  return `<div class="wgl ${S.editing ? 'editing' : ''}">${cells}${ws}</div>`;
}

/* ------------------------------------------------------------------ profiles */
const PSORT = [['mine', 'Order made'], ['recent', 'Recently played'], ['name', 'Name'], ['version', 'Version'], ['played', 'Most played']];
const PGROUP = [['none', 'No groups'], ['version', 'By version'], ['loader', 'By loader']];
const PVIEW = [['cards', 'Cards', 'grid'], ['compact', 'Compact', 'grid9'], ['list', 'List', 'list']];
const verKey = (v) => String(v || '').split('.').map((x) => String(parseInt(x, 10) || 0).padStart(4, '0')).join('.');
const profMins = (p) => (p.mins != null ? p.mins : (parseFloat(p.hours) || 0) * 60);
function profSorted(list) {
  const out = list.slice(), byName = (a, b) => a.name.localeCompare(b.name, undefined, { sensitivity: 'base', numeric: true });
  if (UIP.ps === 'name') out.sort(byName);
  else if (UIP.ps === 'recent') out.sort((a, b) => (b.lastT || 0) - (a.lastT || 0) || byName(a, b));
  else if (UIP.ps === 'played') out.sort((a, b) => profMins(b) - profMins(a) || byName(a, b));
  else if (UIP.ps === 'version') out.sort((a, b) => verKey(b.ver).localeCompare(verKey(a.ver)) || byName(a, b));
  return out;
}
function profCard(p) {
  if (UIP.pv === 'list') return `<div data-flip="prof-${p.id}" class="prow frost ${S.sel === p.id ? 'sel' : ''}" role="button" tabindex="0" data-a="open" data-v="${p.id}" data-ctx="prof" data-id="${p.id}">
      <span class="prow-pic">${im(pic(p, 1))}</span><span class="prow-n"><b>${esc(p.name)}</b>${ver(p)}</span>
      <span class="prow-m">${p.mods} ${p.mods === 1 ? 'mod' : 'mods'}</span><span class="prow-m">${esc(p.hours || '0h')} played</span><span class="prow-m">${esc(p.last || 'Never')}</span>
      <span class="prow-a"><button class="pinb ${pinned(p.id) ? 'on' : ''}" data-a="pin" data-v="${p.id}" title="${pinned(p.id) ? 'Unpin' : 'Pin to the bottom bar'}">${ic('pin', 15, 2.2)}</button><button class="more" data-a="ctxbtn" data-v="${p.id}" title="More">${ic('dots', 18)}</button><button class="btn sm pri" data-a="playp" data-v="${p.id}">${ic('play', 13)}Play</button></span></div>`;
  return `<div data-flip="prof-${p.id}" class="prof frost ${S.sel === p.id ? 'sel' : ''}" role="button" tabindex="0" data-a="open" data-v="${p.id}" data-ctx="prof" data-id="${p.id}">
        <div class="pic" style="background-image:url(${pic(p)})"><span class="pill">${ver(p)}</span>
          <button class="pplay" data-a="playp" data-v="${p.id}" title="Play ${esc(p.name)}">${ic('play', 18)}</button></div>
        <button class="pinb ${pinned(p.id) ? 'on' : ''}" data-a="pin" data-v="${p.id}" title="${pinned(p.id) ? 'Unpin' : 'Pin to the bottom bar'}">${ic('pin', 15, 2.2)}</button><button class="more" data-a="ctxbtn" data-v="${p.id}" title="More">${ic('dots', 18)}</button>
        <div class="info"><b>${esc(p.name)}</b><div class="meta"><span>${p.mods} ${p.mods === 1 ? 'mod' : 'mods'}</span><span>${p.hours} played</span>${UIP.pv === 'compact' ? '' : `<span>${p.last}</span>`}</div></div>
      </div>`;
}
function Profiles() {
  const q = S.profQ.toLowerCase();
  const list = profSorted(PR().filter((p) => !q || p.name.toLowerCase().includes(q)));
  const gridCls = UIP.pv === 'list' ? 'plist' : 'pgrid' + (UIP.pv === 'compact' ? ' compact' : '');
  const addBtn = UIP.pv === 'list' ? `<button class="prow add" data-flip="prof-add" data-a="dlg" data-v="newProfile">${ic('plus', 18, 2.2)}New profile</button>`
    : `<button class="prof add" data-flip="prof-add" data-a="dlg" data-v="newProfile">${ic('plus', 26, 2)}New profile</button>`;
  const pins = list.filter((p) => pinned(p.id)), rest = list.filter((p) => !pinned(p.id));
  // groups: version (newest first) or loader, each its own heading; pinned stay on top whatever the grouping
  let body = '';
  if (UIP.pg === 'none') body = `${pins.length ? `<div class="psec" data-flip="psec-all">All profiles</div>` : ''}<div class="${gridCls}">${rest.map(profCard).join('')}${q ? '' : addBtn}</div>`;
  else {
    const keyOf = (p) => (UIP.pg === 'version' ? p.ver : p.loader) || 'Other', keys = [];
    rest.forEach((p) => { if (!keys.includes(keyOf(p))) keys.push(keyOf(p)); });
    if (UIP.pg === 'version') keys.sort((a, b) => verKey(b).localeCompare(verKey(a)));
    else keys.sort((a, b) => a.localeCompare(b));
    body = keys.map((k) => { const g = rest.filter((p) => keyOf(p) === k);
      return `<div class="psec" data-flip="psec-g-${esc(k)}">${UIP.pg === 'version' ? 'Minecraft ' : ''}${esc(k)}<span>${g.length} ${g.length === 1 ? 'profile' : 'profiles'}</span></div><div class="${gridCls}">${g.map(profCard).join('')}</div>`; }).join('')
      + (q ? '' : `<div class="${gridCls}" style="padding-top:0">${addBtn}</div>`);
  }
  const sortName = (PSORT.find((x) => x[0] === UIP.ps) || PSORT[0])[1];
  return `<div data-key="pg-profiles" class="page ${once('pg-profiles', 'enter')} ${S.detail && !S.detailOut ? 'detail-open' : ''}"><div class="scroll" data-sk="profiles" style="height:100%">
    <div class="phead"><h1>Profiles</h1><span class="pill">${PR().length}</span><div class="sp"></div>
      <div class="search" style="width:220px">${ic('search', 16)}<input id="profq" class="field" data-in="profQ" placeholder="Search profiles" value="${esc(S.profQ)}"></div>
      <div class="seg pview" role="group" aria-label="Layout">${PVIEW.map(([k, n, i]) => `<button class="${UIP.pv === k ? 'on' : ''}" data-a="pview" data-v="${k}" ${tip(n)} aria-label="${n}">${ic(i, 16)}</button>`).join('')}</div>
      <button class="btn ${S.menu && S.menu.type === 'proflay' ? 'on' : ''}" data-a="menu" data-v="proflay">${ic('sort', 15)}${sortName}${UIP.pg !== 'none' ? ' · ' + (UIP.pg === 'version' ? 'by version' : 'by loader') : ''}${ic('down', 14, 2.2)}</button>
      <button class="btn" data-a="dlg" data-v="import">${ic('download', 16)}Import</button>
      <button class="btn pri" data-a="dlg" data-v="newProfile">${ic('plus', 16, 2.4)}New profile</button>${setGear('game', 'Settings for every profile')}</div>
    <div style="padding:6px 28px 0;font-size:12.5px;color:var(--faint)">Click a profile to open it. Pinned profiles show first on the bottom bar.</div>
    ${pins.length ? `<div class="psec" data-flip="psec-pin">${ic('pin', 14, 2.2)}Pinned<span>Always first on the bottom bar</span></div><div class="${gridCls}">${pins.map(profCard).join('')}</div>` : ''}
    ${body}${q && !list.length ? `<p class="pnone">No profile is called “${esc(S.profQ)}”.</p>` : ''}
  </div>${S.detail ? Detail() : ''}</div>`;
}
/* ------------------------------------------------------------------ get mods (its own page) */
const MOD_CATS = [['all', 'All', 'grid'], ['perf', 'Performance', 'zap'], ['hud', 'HUD and info', 'layers'], ['pvp', 'PvP', 'shield'], ['sky', 'SkyBlock', 'spark'], ['visual', 'Visual', 'eye'], ['util', 'Utility', 'sliders'], ['lib', 'Libraries', 'puzzle']];
const MOD_MORE = {
  '1.8.9': [
    { n: 'NotEnoughUpdates', a: 'Moulberry', d: 'Item list, recipes and prices for SkyBlock', dl: '9.4M', c: '#c33ad6', src: 'mr', cat: ['sky'], up: '3 days ago' },
    { n: 'Patcher Lite', a: 'Sk1er', d: 'Small fixes for long-standing 1.8.9 bugs', dl: '21M', c: '#3a7bd6', src: 'cf', cat: ['perf', 'util'], up: '2 weeks ago', clash: 'Sour Client already includes these fixes' },
    { n: 'Keystrokes Plus', a: 'Canelex', d: 'Show keys and clicks per second on screen', dl: '4.2M', c: '#d6923a', src: 'mr', cat: ['hud', 'pvp'], up: '1 month ago' },
    { n: 'Hit Colour', a: 'Twodee', d: 'Change the red flash when you hit a player', dl: '1.1M', c: '#d63a3a', src: 'mr', cat: ['pvp', 'visual'], up: '5 days ago' },
    { n: 'Bedwars Overlay', a: 'Seraph', d: 'Stats for everyone in your Bedwars lobby', dl: '3.3M', c: '#3ad6c0', src: 'cf', cat: ['hud', 'pvp'], up: 'Yesterday' },
    { n: 'Scrollable Tooltips', a: 'Fabulous', d: 'Scroll long item tooltips with the mouse wheel', dl: '890K', c: '#9a3ad6', src: 'mr', cat: ['util'], up: '3 weeks ago' },
    { n: 'Essential Lib', a: 'Spark', d: 'Shared code some 1.8.9 mods need', dl: '30M', c: '#7a7a7a', src: 'cf', cat: ['lib'], up: '1 week ago' },
    { n: 'Particle Multiplier', a: 'Moro', d: 'More or fewer hit particles', dl: '2.7M', c: '#d6d63a', src: 'mr', cat: ['visual', 'pvp'], up: '2 months ago' },
    { n: 'Auto GG', a: 'Sk1er', d: 'Says gg for you when a game ends', dl: '7.6M', c: '#3ad64f', src: 'cf', cat: ['util'], up: '4 days ago' },
    { n: 'Low Fire', a: 'Tobi', d: 'Moves the fire overlay down so you can see', dl: '5.0M', c: '#d6693a', src: 'mr', cat: ['visual', 'pvp'], up: '6 days ago' },
  ],
  '1.21.11': [
    { n: 'Sodium Extra', a: 'FlashyReese', d: 'More video settings on top of Sodium', dl: '42M', c: '#3abfd6', src: 'mr', cat: ['perf', 'visual'], up: '2 days ago' },
    { n: 'Iris Shaders', a: 'coderbot', d: 'Run shader packs alongside Sodium', dl: '80M', c: '#8b3ad6', src: 'mr', cat: ['visual'], up: 'Yesterday', clash: 'Already part of Sour Client on 1.21.11' },
    { n: 'Mod Menu', a: 'Prospector', d: 'A list of your mods with their settings', dl: '110M', c: '#d6a53a', src: 'mr', cat: ['util'], up: '1 week ago' },
    { n: 'Jade', a: 'Snownee', d: 'Shows what you are looking at', dl: '75M', c: '#3ad68b', src: 'cf', cat: ['hud'], up: '3 days ago' },
    { n: 'Fabric API', a: 'FabricMC', d: 'The library almost every Fabric mod needs', dl: '300M', c: '#d6c8a0', src: 'mr', cat: ['lib'], up: 'Today' },
    { n: 'Continuity', a: 'PepperCode1', d: 'Connected textures for glass and bookshelves', dl: '24M', c: '#5ad63a', src: 'mr', cat: ['visual'], up: '2 weeks ago' },
    { n: 'Dynamic FPS', a: 'juliand665', d: 'Lowers the frame rate when the game is in the background', dl: '35M', c: '#3a6bd6', src: 'mr', cat: ['perf'], up: '5 days ago' },
    { n: 'Chat Heads', a: 'dzwdz', d: 'Player heads next to chat messages', dl: '18M', c: '#d63ab0', src: 'cf', cat: ['hud', 'util'], up: '1 month ago' },
    { n: 'Better Ping Display', a: 'Cuddles', d: 'Ping in milliseconds on the tab list', dl: '12M', c: '#3ad6d6', src: 'mr', cat: ['hud', 'pvp'], up: '3 weeks ago' },
  ],
};
const MOD_CAT0 = { SkyHanni: ['sky'], 'Dungeon Rooms': ['sky'], Chatting: ['util', 'hud'], 'Item Physic Lite': ['visual'], 'Better Fps': ['perf'], 'Entity Culling': ['perf'], ImmediatelyFast: ['perf'], Zoomify: ['util'], AppleSkin: ['hud'], "Xaero's Minimap": ['hud', 'util'] };
const MOD_UP0 = ['2 days ago', '1 week ago', 'Yesterday', '3 weeks ago', '4 months ago'];
function modPool(p) {
  const base = (p.ver === '1.21.11' ? D.mods.discover2 : D.mods.discover1).map((m, i) => Object.assign({ cat: MOD_CAT0[m.n] || ['util'], up: MOD_UP0[i % 5] }, m));
  return base.concat(MOD_MORE[p.ver] || []);
}
const dlNum = (s) => parseFloat(s) * (/M$/.test(s) ? 1e6 : /K$/.test(s) ? 1e3 : 1);
const modBtn = (m, big) => { const st = S.inst[m.n];
  return st === 'done' ? `<span class="pill z" ${big ? 'style="height:38px;padding:0 14px"' : ''}>${ic('check', 12, 2.6)}Added</span>`
    : st ? `<span class="btn ${big ? '' : 'sm'}" style="pointer-events:none"><span class="spin" style="width:13px;height:13px;border-width:2px"></span>Adding</span>`
    : `<button class="btn ${big ? '' : 'sm'} ${m.clash ? '' : 'pri'}" data-a="install" data-v="${esc(m.n)}">${ic('download', 14)}${big ? 'Add to ' + esc(prof(S.detail).name) : 'Add'}</button>`; };
/* Modrinth green and CurseForge orange, each with a small mark, so the source reads at a glance */
const SRC = { mr: ['Modrinth', '#1bd96a'], cf: ['CurseForge', '#f16436'] };
const srcMark = (k, s = 14) => k === 'mr'
  ? `<svg class="smark" width="${s}" height="${s}" viewBox="0 0 24 24" fill="none" stroke="#1bd96a" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="9"/><path d="M7 15.5l3.6-5.3 2.6 3.6 3.6-5.3"/></svg>`
  : `<svg class="smark" width="${s}" height="${s}" viewBox="0 0 24 24" aria-hidden="true"><path fill="#f16436" d="M2.5 6.5h13.2c.2 2.6 2.2 4.2 5.8 4.4v1.9c-2.4.1-4 .9-4.8 2.4l1.6 2.6v1.7H8.6v-1.7l1.7-2.4C6.6 14.8 4 12.6 2.5 9.4z"/></svg>`;
const srcTag = (k) => `<span class="src ${k}">${srcMark(k, 13)}${SRC[k][0]}</span>`;
function ModBrowseOld(p) {
  const q = S.modQ.toLowerCase();
  let list = modPool(p).filter((m) => (S.modSrc === 'all' || m.src === S.modSrc) && (S.modCat === 'all' || m.cat.includes(S.modCat)) && (!q || (m.n + ' ' + m.d + ' ' + m.a).toLowerCase().includes(q)));
  if (S.modSort === 'dl') list = list.slice().sort((a, b) => dlNum(b.dl) - dlNum(a.dl));
  if (S.modSort === 'az') list = list.slice().sort((a, b) => a.n.localeCompare(b.n));
  const pick = S.modPick && modPool(p).find((m) => m.n === S.modPick);
  const added = Object.keys(S.inst).filter((k) => S.inst[k] === 'done').length;
  const srcName = S.modSrc === 'cf' ? 'CurseForge' : S.modSrc === 'all' ? 'Modrinth and CurseForge' : 'Modrinth';
  return `<div data-key="browse-${p.id}" class="browse ${S.browseOut ? 'slideout' : once('browse-' + p.id, 'slidein')}">
    <div class="dhead"><button class="back" data-a="browseclose">${ic('left', 16, 2.2)}${esc(p.name)}</button>
      <div class="t"><h1>Get mods</h1><span style="display:flex;gap:8px;align-items:center">${ver(p)}<span style="font-size:12.5px;color:var(--faint)">Only mods made for ${p.ver} ${p.loader} are shown</span></span></div><div style="flex:1"></div>
      ${added ? `<span class="pill z" style="height:30px;padding:0 12px">${ic('check', 12, 2.6)}${added} added this time</span>` : ''}
      <button class="btn" data-a="${window.sour ? 'modfiles' : 'toast'}" data-v="Pick .jar files to add">${ic('upload', 15)}Add from a file</button>
      <button class="btn pri" data-a="browseclose">${ic('check', 15, 2.4)}Done</button></div>
    <div class="bbody ${pick ? 'has-pick' : ''}">
      <aside class="bside frost">
        <div class="search">${ic('search', 16)}<input id="modq" class="field" data-in="modQ" placeholder="Search ${srcName}" value="${esc(S.modQ)}"></div>
        <div class="bsec">From</div>
        <div class="srcs">${[['mr', 'Modrinth'], ['cf', 'CurseForge'], ['all', 'Both']].map(([k, n]) => { const c = modPool(p).filter((m) => k === 'all' || m.src === k).length;
          return `<button class="${k} ${S.modSrc === k ? 'on' : ''}" data-a="modsrc" data-v="${k}"><span class="smk">${k === 'all' ? srcMark('mr', 15) + srcMark('cf', 15) : srcMark(k, 18)}</span><span>${n}</span><small>${c}</small></button>`; }).join('')}</div>
        <div class="bsec">Category</div>
        <div class="bcats">${MOD_CATS.map(([k, n, i]) => { const c = modPool(p).filter((m) => k === 'all' || m.cat.includes(k)).length; return c ? `<button class="${S.modCat === k ? 'on' : ''}" data-a="modcat" data-v="${k}">${ic(i, 16)}<span>${n}</span><small>${c}</small></button>` : ''; }).join('')}</div>
        <div class="bnote">${ic('shield', 15)}<span>Mods that clash with Sour Client features show a warning before they’re added.</span></div>
      </aside>
      <section class="bres">
        <div class="bres-h"><b>${list.length} ${list.length === 1 ? 'mod' : 'mods'}${S.modCat !== 'all' ? ' in ' + MOD_CATS.find((c) => c[0] === S.modCat)[1] : ''}</b><div style="flex:1"></div>
          <span style="font-size:12.5px;color:var(--faint)">Sort</span><div class="seg" style="padding:2px">${[['rel', 'Relevance'], ['dl', 'Downloads'], ['az', 'A to Z']].map(([k, n]) => `<button class="${S.modSort === k ? 'on' : ''}" style="padding:4px 10px" data-a="modsort" data-v="${k}">${n}</button>`).join('')}</div></div>
        <div class="scroll" data-sk="bres" style="flex:1"><div class="bgrid">${list.map((m) => `<div data-flip="mc-${esc(m.n)}" class="mcard frost ${S.modPick === m.n ? 'on' : ''}" role="button" tabindex="0" data-a="modpick" data-v="${esc(m.n)}">
            <div class="mc-top"><span class="mico" style="background:${m.c}22;color:${m.c}">${m.n[0]}</span><span class="t"><b>${esc(m.n)}</b><span>by ${esc(m.a)}</span></span>${modBtn(m)}</div>
            <p>${esc(m.d)}</p>
            ${m.clash ? `<div class="clash">${ic('alert', 13)}${esc(m.clash)}</div>` : ''}
            <div class="mc-f"><span>${ic('download', 13)}${m.dl}</span><span>${ic('clock', 13)}${m.up}</span>${srcTag(m.src)}<span class="tags">${m.cat.map((c) => `<i>${MOD_CATS.find((x) => x[0] === c)[1]}</i>`).join('')}</span></div></div>`).join('')
          || `<div class="bempty">${ic('search', 26)}<b>Nothing found</b><span>Try another word, or look in ${S.modSrc === 'mr' ? 'CurseForge' : 'Modrinth'} too.</span><button class="btn sm" data-a="modsrc" data-v="all">Search both</button></div>`}</div></div>
      </section>
      ${pick ? `<aside class="bpick frost ${once('pick-' + pick.n, 'ob-anim')}"><div class="bp-h"><span class="mico" style="width:56px;height:56px;font-size:22px;border-radius:14px;background:${pick.c}22;color:${pick.c}">${pick.n[0]}</span>
          <span class="t"><b>${esc(pick.n)}</b><span>by ${esc(pick.a)}</span></span><button class="ibtn" data-a="modpick" data-v="" title="Close">${ic('x', 17)}</button></div>
        ${modBtn(pick, true)}
        ${pick.clash ? `<div class="clash">${ic('alert', 13)}${esc(pick.clash)}</div>` : ''}
        <p style="margin:0;color:#d6dcd7;font-size:13.5px;line-height:1.55">${esc(pick.d)}. Works with ${p.ver} ${p.loader}; the newest file is picked for you, and anything it needs is added with it.</p>
        <div class="bp-shots"><div style="background-image:url(${shot(['hypixel', 'scene-hill', 'hud'][pick.n.length % 3])})"></div><div style="background-image:url(${shot(['menu', 'speed', 'scene-lake'][pick.n.length % 3])})"></div></div>
        <div class="kvs">${[['Downloads', pick.dl], ['Updated', pick.up], ['Version', p.ver === '1.21.11' ? '0.6.' + (pick.n.length % 9) : '1.' + (pick.n.length % 7) + '.2'], ['From', srcTag(pick.src)], ['Licence', ['MIT', 'LGPL-3.0', 'All rights reserved'][pick.n.length % 3]]].map(([a, b]) => `<div><span>${a}</span><b>${b}</b></div>`).join('')}</div>
        <button class="btn sm ghost" data-a="toast" data-v="Opens ${esc(pick.n)} on ${pick.src === 'mr' ? 'modrinth.com' : 'curseforge.com'}">View on ${pick.src === 'mr' ? 'Modrinth' : 'CurseForge'} ${ic('ext', 13)}</button></aside>` : ''}
    </div></div>`;
}

function Detail() {
  const p = prof(S.detail), modern = p.ver === '1.21.11';
  const inst = modern ? D.mods.installed2 : D.mods.installed1;
  const disc = (modern ? D.mods.discover2 : D.mods.discover1).filter((m) => (S.modSrc === 'all' || m.src === S.modSrc) && (!S.modQ || m.n.toLowerCase().includes(S.modQ.toLowerCase())));
  let body = '';
  if (S.dTab === 'mods') body = ModsTab(p);
  else if (S.dTab === 'modsOld') body = `<div class="dbody ${once('db-' + p.id + S.dTab, 'ob-anim')}">
    <section class="mlist frost"><div class="mlist-h"><b style="font-family:var(--display);font-size:15px">Installed</b><span class="pill">${inst.length + Object.keys(S.inst).filter((k) => S.inst[k] === 'done').length}</span><div style="flex:1"></div><button class="btn sm" data-a="${window.sour ? 'modfiles' : 'toast'}" data-v="Pick .jar files to add">${ic('plus', 14, 2.3)}Add files</button>${window.sour ? '' : `<button class="btn sm ghost" data-a="toast" data-v="Checked 6 mods. 2 updates found">${ic('reset', 14)}Check updates</button>`}</div>
      <div class="scroll inst" data-sk="inst" style="flex:1">${inst.map((m) => `<div class="mrow"><span class="mico" style="background:${m.c}22;color:${m.c}">${m.n[0]}</span><span class="t"><b>${esc(m.n)} ${m.upd ? '<span class="pill z" style="height:18px;margin-left:4px">Update</span>' : ''}</b><span>${esc(m.a)} · ${m.v}</span><small>${m.src === 'mr' || m.src === 'cf' ? srcTag(m.src) : m.src === 'core' ? 'Part of Sour Client' : 'Added from a file'}</small></span>
        ${m.locked ? `<span class="pill">${ic('lock', 12)}Always on</span>` : `<button class="tog ${m.on ? 'on' : ''}" data-a="modtog" data-v="${m.n}" title="Turn on or off"></button><button class="ibtn" style="width:32px;height:32px" data-a="dlg" data-v="removeMod" data-x="${esc(m.n)}" title="Remove">${ic('trash', 16)}</button>`}</div>`).join('')}
        ${Object.keys(S.inst).filter((k) => S.inst[k] === 'done').map((n) => `<div class="mrow ${once('mi-' + n, 'ob-anim')}"><span class="mico" style="background:rgba(255,255,255,.08);color:var(--fg)">${n[0]}</span><span class="t"><b>${esc(n)} <span class="pill new" style="height:18px;margin-left:4px">Just added</span></b><span>Installed from ${S.modSrc === 'cf' ? 'CurseForge' : 'Modrinth'}</span></span><button class="tog on"></button></div>`).join('')}
        <div class="mdrop">Drop .jar files here to add them to ${esc(p.name)}</div>
      </div></section>
    <section class="mlist frost getmods"><div class="mlist-h"><b style="font-family:var(--display);font-size:15px">Get more mods</b></div>
      <div style="padding:16px;display:flex;flex-direction:column;gap:12px;flex:1;min-height:0">
        <button class="gm-cta" data-a="browse">${ic('search', 20)}<span class="t"><b>Browse Modrinth and CurseForge</b><span>${modPool(p).length} mods made for ${p.ver} ${p.loader}</span></span>${ic('right', 18)}</button>
        <div class="bsec" style="padding:4px 0 0">Popular for ${p.ver}</div>
        <div class="scroll" style="flex:1;margin:0 -16px">${modPool(p).slice().sort((a, b) => dlNum(b.dl) - dlNum(a.dl)).slice(0, 5).map((m) => `<div class="mrow" style="cursor:pointer" data-a="browse" data-v="${esc(m.n)}"><span class="mico" style="background:${m.c}22;color:${m.c}">${m.n[0]}</span><span class="t"><b>${esc(m.n)}</b><span>${esc(m.d)}</span></span>${modBtn(m)}</div>`).join('')}</div>
      </div></section></div>`;
  else if (S.dTab === 'packs') body = `<div class="dbody ${once('db-' + p.id + S.dTab, 'ob-anim')}" style="grid-template-columns:minmax(0,1fr)"><section class="mlist frost"><div class="mlist-h"><b style="font-family:var(--display);font-size:15px">Resource packs</b><span class="pill">${p.packs}</span><div style="flex:1"></div><button class="btn sm" data-a="packfolder">${ic('folder', 14)}Open folder</button><button class="btn sm pri" data-a="packadd">${ic('plus', 14, 2.3)}Add packs</button></div>
    <div class="scroll" style="flex:1">${PackList(p)}</div></section></div>`;
  else body = `<div class="dbody ${once('db-' + p.id + S.dTab, 'ob-anim')}" style="grid-template-columns:minmax(0,1fr) minmax(0,1fr)">
    <section class="mlist frost"><div class="mlist-h"><b style="font-family:var(--display);font-size:15px">Game</b></div>
      <div class="kv"><span class="t"><b>Name</b><span>Shown on the profile row and in Playtime</span></span><input class="sel-in" id="pname" style="width:200px" value="${esc(p.name)}" data-in="dirty"></div>
      <div class="kv"><span class="t"><b>Version</b><span>Changing it keeps your worlds and settings</span></span><select class="sel-in" id="pver" data-in="dirty">${(p.vers || [p.ver, modern ? '1.8.9' : '1.21.11']).map((v) => `<option ${v === p.ver ? 'selected' : ''}>${v}</option>`).join('')}</select></div>
      <div class="kv"><span class="t"><b>Mod loader</b><span>${p.loader} is set up for you</span></span><span class="pill">${p.loader}</span></div>
      <div class="kv" style="grid-template-columns:1fr"><div class="slab"><label for="mem">Memory</label><output id="memo">${p.mem} GB</output><input id="mem" type="range" class="range" min="2" max="12" value="${p.mem}" style="--p:${((p.mem - 2) / 10) * 100}%" data-in="mem"></div><span style="font-size:12px;color:var(--faint)">${D.pcGb ? `Your PC has ${D.pcGb} GB. ` : ''}4 GB suits most 1.8.9 setups; 6 GB or more for shaders on 1.21.11.</span></div>
    </section>
    <section class="mlist frost"><div class="mlist-h"><b style="font-family:var(--display);font-size:15px">Advanced</b></div>
      <div class="kv"><span class="t"><b>Java</b><span>Sour Client picks the right Java for ${p.ver}</span></span><span class="pill">Automatic</span></div>
      <div class="kv"><span class="t"><b>Start in fullscreen</b><span>Opens the game in fullscreen</span></span><button class="tog ${p.full ? 'on' : ''}" data-a="pflag" data-v="full" aria-label="Start in fullscreen"></button></div>
      ${p.ver === '1.8.9' || p.ver === '1.21.11' ? `<div class="kv"><span class="t"><b>Run on ${jvLabel(p.ver)}</b><span>${jvHint(p.ver, p.ver === '1.8.9' ? p.ownMods || 0 : 0)}</span></span><button class="tog ${p.jnew ? 'on' : ''}" data-a="pflag" data-v="jnew" aria-label="Run on ${jvLabel(p.ver)}"></button></div>` : ''}
      ${GcCapRow(p)}
      <div class="kv"><span class="t"><b>Extra Java arguments</b><span>Optional</span></span><input class="sel-in" id="pargs" style="width:200px" placeholder="-XX:+UseG1GC" value="${esc(p.args || '')}" data-in="dirty"></div>
      <div class="kv"><span class="t"><b>Delete this profile</b><span>Removes its mods, worlds and screenshots from this PC</span></span><button class="btn sm danger" data-a="dlg" data-v="deleteProfile" data-x="${p.id}">${ic('trash', 14)}Delete</button></div>
    </section></div>`;
  return `<div data-key="detail-${p.id}" class="detail ${S.detailOut ? 'slideout' : once('detail-' + p.id, 'slidein')} ${S.browse && !S.browseOut ? 'browsing' : ''}">
    <div class="dhead"><button class="back" data-a="closedetail">${ic('left', 16, 2.2)}Profiles</button>
      ${im(pic(p, 1))}<div class="t"><h1>${esc(p.name)}</h1>${ver(p)}</div><div style="flex:1"></div>
      <div class="tabs">${[['mods', 'Mods'], ['packs', 'Resource packs'], ['settings', 'Settings']].map(([k, n]) => `<button class="${S.dTab === k ? 'on' : ''}" data-a="dtab" data-v="${k}">${n}</button>`).join('')}</div>
      <button class="btn pri" id="savebtn" data-a="savep" ${S.dirty ? '' : 'hidden'}>${ic('check', 15, 2.4)}Save changes</button>
      <button class="btn" data-a="pfolder" data-v="${p.id}">${ic('folder', 16)}Folder</button>
      <button class="btn" data-a="plogs" data-v="${p.id}" title="Opens this profile's logs folder with the newest log picked, ready to send">${ic('note', 16)}Logs</button>
      <button class="btn pri" data-a="playp" data-v="${p.id}">${ic('play', 15)}Play</button></div>
    ${body}${S.browse ? ModBrowse(p) : ''}</div>`;
}

/* ------------------------------------------------------------------ cosmetics */
function Cosmetics() {
  const tabs = [['wardrobe', 'Wardrobe', 'hanger'], ['cloak', 'Custom cloak', 'image'], ['skins', 'Skins', 'shirt']];
  const ccOpen = S.cosTab === 'cloak' && !S.ccClosing;
  return `<div data-key="pg-cos" class="page ${once('pg-cos', 'enter')} ${ccOpen ? 'cc-open' : ''}">
    <div class="phead" style="padding-top:18px"><h1>Cosmetics</h1>
      <div class="tabs">${tabs.map(([k, n, i]) => `<button class="${(S.cosTab === k) ? 'on' : ''}" data-a="costab" data-v="${k}">${ic(i, 15)}${n}${k === 'cloak' && !gold() ? ic('lock', 13) : ''}</button>`).join('')}</div>
      <div class="sp"></div><button class="btn" data-a="${window.sour ? 'openurl' : 'toast'}" data-v="${window.sour ? 'https://sourclient.com/store' : 'Opens the store on sourclient.com'}">Browse the store ${ic('ext', 14)}</button></div>
    ${S.cosTab === 'skins' ? Skins() : Wardrobe()}
    ${S.cosTab === 'cloak' || S.ccClosing ? CustomCloak() : ''}
  </div>`;
}
function catItems() {
  const q = S.cosQ.toLowerCase();
  return IT.filter((i) => (S.cosCat === 'all' || i.type === S.cosCat) && (!q || i.name.toLowerCase().includes(q)));
}
function Wardrobe() {
  if (S.cosState !== 'ok') return lockerEmpty();
  const cats = D.types, main = cats.filter((c) => c.main), more = cats.filter((c) => !c.main);
  const inMore = (chipMore ? cats.filter((c) => chipMore.includes(c.k)) : more).find((c) => c.k === S.cosCat);
  const items = catItems();
  const total = Object.values(D.owned).reduce((a, b) => a + b, 0);
  const card = (i) => { const worn = S.worn[i.type] === i.id; return `<button class="citem ${worn ? 'worn' : ''} ${S.focus === i.id ? 'focus' : ''}" data-a="wear" data-v="${i.id}">
      <span class="m ${i.type === 'cloak' ? 'cape' : 't-' + i.type}">${im(thumb(i.id), window.CARD_PIC && window.CARD_PIC(i.id) ? 'r3' : '', i.anim ? `data-anim="${esc(i.anim)}"` : '')}</span>${worn ? `<span class="badge">${ic('check', 13, 3)}</span>` : ''}${D.gold.includes(i.id) ? `<span class="gdot pill g" style="height:19px;padding:0 6px">${ic('crown', 11, 2.2)}</span>` : ''}
      <span class="nm">${esc(i.name)}</span></button>`; };
  let grid;
  if (S.cosCat === 'all' && !S.cosQ) grid = cats.map((c) => { const its = items.filter((i) => i.type === c.k); return its.length ? `<div class="cgroup">${c.name}<small>${D.owned[c.k]} owned</small></div>${its.map(card).join('')}` : ''; }).join('');
  else grid = items.map(card).join('') || `<div style="grid-column:1/-1;padding:40px;text-align:center;color:var(--faint)">No cosmetics match "${esc(S.cosQ)}".</div>`;
  return `<div class="${once('tab-wardrobe', 'ob-anim')} cos">
    <section class="clist frost">
      <div class="clist-h">
        <div class="search">${ic('search', 15)}<input id="cosq" class="field" data-in="cosQ" placeholder="Search ${total}" value="${esc(S.cosQ)}"></div>
        <div class="chips" data-fit>
          <button class="chip ${S.cosCat === 'all' ? 'on' : ''}" data-a="cat" data-v="all">All <small>${total}</small></button>
          ${cats.map((c) => `<button class="chip ${S.cosCat === c.k ? 'on' : ''}" data-a="cat" data-v="${c.k}" data-cc="${c.k}">${c.name} <small>${D.owned[c.k]}</small></button>`).join('')}
          <button class="chip ${inMore ? 'on' : ''}" data-a="menu" data-v="morecats" data-morechip>${inMore ? inMore.name + ' <small>' + D.owned[inMore.k] + '</small>' : 'More'}${ic('down', 14, 2.2)}</button>
        </div></div>
      <div class="scroll" data-sk="cos-${S.cosCat}" style="flex:1"><div class="cgrid">${grid}</div></div>
    </section>
    ${Editor()}
  </div>`;
}
function Editor() {
  const f = S.focus && BY[S.focus] ? BY[S.focus] : null;
  const o = f ? opts(f.id) : null;
  const worn = f && S.worn[f.type] === f.id;
  let tf = '', flt = 'drop-shadow(0 18px 24px rgba(0,0,0,.55))';
  if (o) {
    const crouch = o.pose === 'crouched' ? 16 : 0;
    tf = `translate(${o.lr * 1.4}px, ${-o.up * 1.4 + crouch}px) scale(${o.size * (1 + o.fb / 220)}) ${o.pose === 'flying' ? 'rotate(-7deg)' : ''} ${o.pose === 'crouched' ? 'scaleY(.92)' : ''}`;
    if (o.tint != null) flt = `hue-rotate(${o.tint}deg) saturate(1.15) ` + flt;
  }
  const inc = f && D.incompat[f.id];
  return `<section class="editor frost" style="position:relative">
    <div class="stage ${o && o.pose === 'flying' ? 'pose-fly' : ''}">
      <div class="floor"></div>
      ${window.LIVE_3D && window.LIVE_3D() ? `<div class="stage3d" id="wstage3d"></div><div class="seg v3views">${[['front', 'Front'], ['back', 'Back'], ['whole', 'Whole body']].map(([k, l]) => `<button class="${S.v3view === k ? 'on' : ''}" data-a="v3view" data-v="${k}">${l}</button>`).join('')}</div>` : f ? `<img class="figure img-in ${LOADED.has(figure(f.id)) ? 'ld' : ''}" id="figure" src="${figure(f.id)}" data-ld alt="" style="transform:${tf};filter:${flt}${f.type === 'cloak' ? ';max-width:52%;border-radius:6px' : ''}">` : '<span style="color:var(--faint)">Pick a cosmetic to see it here</span>'}
      ${o && f.type === 'wings' && o.pose !== 'standing' ? `<span class="posetag pill z">${o.pose === 'flying' ? 'Flying pose' : 'Crouched pose'}</span>` : ''}
    </div>
    <div class="slots">${D.types.map((t) => { const w = S.worn[t.k]; return `<button class="slot ${w ? 'has' : ''} ${t.k === 'cloak' ? 'cape' : ''}" data-a="slot" data-v="${t.k}" title="${t.slot}">${w ? im(thumb(w)) : ic('plus', 16)}</button>`; }).join('')}</div>
    <div class="slot-l">${D.types.map((t) => `<span>${t.slot === 'Wrist chain' ? 'Wrist' : t.slot}</span>`).join('')}</div>
    ${f ? `<div class="focus-bar">${im(thumb(f.id))}<span class="t"><b>${esc(f.name)}</b><span>${TY[f.type].slot}${worn ? ' · equipped' : ''}${D.gold.includes(f.id) ? ' · <span style="color:var(--gold)">Sour Gold</span>' : ''}</span>${inc ? `<span class="warn">${ic('alert', 12, 2.2)} Can't be worn with ${esc(inc)}</span>` : ''}</span>
      ${window.LIVE_NOFIT && window.LIVE_NOFIT(f) ? '' : `<button class="ibtn ${S.gear ? 'on' : ''}" style="${S.gear ? 'background:rgba(255,255,255,.1);color:var(--fg)' : ''}" data-a="gear" title="Settings for ${esc(f.name)}">${ic('gear', 19)}</button>`}
      ${worn ? `<button class="btn sm" data-a="unwear" data-v="${f.id}">Unequip</button>` : `<button class="btn sm pri" data-a="wear" data-v="${f.id}">Equip</button>`}</div>` : ''}
    ${f && S.gear ? Gear(f, o) : ''}
  </section>`;
}
function Gear(f, o) {
  const sl = (k, label, min, max, step, fmt) => `<div class="slab"><label for="g-${k}">${label}</label><output id="go-${k}">${fmt(o[k])}</output><input type="range" id="g-${k}" class="range" min="${min}" max="${max}" step="${step}" value="${o[k]}" style="--p:${((o[k] - min) / (max - min)) * 100}%" data-in="opt" data-k="${k}"></div>`;
  const tints = [[null, '#555'], [0, '#087815'], [60, '#2fb8c2'], [140, '#4a6cf0'], [200, '#c24ab8'], [250, '#e05252'], [300, '#e3b341']];
  return `<div class="gear-pop frost ${once('gear-' + f.id, 'in')}" style="right:12px;bottom:76px;background:rgba(12,12,13,.94)">
    <div class="pop-h"><span>${esc(f.name)}</span><button class="ibtn" style="width:28px;height:28px" data-a="gear">${ic('x', 15)}</button></div>
    ${f.type === 'wings' ? `<div style="display:flex;flex-direction:column;gap:8px"><span style="font-size:13px;color:var(--mute);font-weight:600">Pose</span><div class="seg">${['standing', 'flying', 'crouched'].map((p) => `<button class="${o.pose === p ? 'on' : ''}" data-a="pose" data-v="${p}">${p[0].toUpperCase() + p.slice(1)}</button>`).join('')}</div></div>` : ''}
    <div style="display:grid;grid-template-columns:1fr 1fr;gap:14px 16px">
      ${sl('size', 'Size', 0.6, 1.4, 0.05, (v) => (+v).toFixed(2))}${sl('up', 'Up / down', -20, 20, 1, (v) => v)}${sl('lr', 'Left / right', -20, 20, 1, (v) => v)}${sl('fb', 'Forward / back', -20, 20, 1, (v) => v)}
    </div>
    ${D.tintable.includes(f.id) ? `<div style="display:flex;flex-direction:column;gap:8px"><span style="font-size:13px;color:var(--mute);font-weight:600">Colour</span><div class="swatches">${tints.map(([v, c]) => `<button class="${o.tint === v ? 'on' : ''}" style="background:${v == null ? 'repeating-linear-gradient(45deg,#333 0 4px,#555 4px 8px)' : c}" data-a="tint" data-v="${v == null ? 'none' : v}" title="${v == null ? 'Original' : 'Tint'}"></button>`).join('')}</div></div>` : ''}
    <div style="display:flex;align-items:center;justify-content:space-between;font-size:12px;color:var(--faint)"><span style="display:flex;align-items:center;gap:6px">${ic('check', 13, 2.4)}Saved to your account</span><button class="btn sm ghost" data-a="optreset">Reset</button></div>
  </div>`;
}
const CC_PER = 10;
const CC_ZMIN = 50, CC_ZMAX = 300; // under 100% the image sits inside the cloak on its own average colour (cloakimg.rs frame_for_cape)
const ccImg = (i) => window.LIVE_CCIMG ? window.LIVE_CCIMG(i) : `a/cc/${D.cloaks[i]}.jpg`;
/* Every cloak is checked before others see it: a short verdict
   line under the controls says where this one stands. */
function Verdict() {
  if (S.ccCheck === 'none') return '';
  let v = { checking: ['spin', 'Checking your image', 'Usually takes a few seconds.'], good: ['ok', 'Approved', 'Everyone on Sour Client sees this cloak.'],
    review: ['wait', 'Waiting for review', 'Only you can see it until it’s approved.'] }[S.ccCheck || 'good'];
  if (S.ccCheck === 'live' && S.ccVerdict) v = S.ccVerdict;
  // NOT class "spin": .spin is the spinner itself, and on the verdict box it turned the whole box round.
  return `<div class="verdict ${v[0] === 'spin' ? 'busy' : v[0]}">${v[0] === 'spin' ? '<span class="spin" style="width:16px;height:16px;border-width:2px"></span>' : `<i>${ic(v[0] === 'ok' ? 'check' : 'clock', 12, 2.6)}</i>`}<span class="t"><b>${v[1]}</b><span>${v[2]}</span></span></div>`;
}
function CustomCloak() {
  const img = ccImg(S.ccSel);
  const on = S.ccOn && gold();
  const cls = S.ccClosing ? 'slideout' : once('cc', 'slidein');
  return `<div class="cc ${cls}">
    <div class="cc-head"><button class="back" data-a="ccback">${ic('left', 16, 2.2)}Wardrobe</button><h2>Custom cloak</h2><span class="pill g">${ic('crown', 11, 2.2)}Sour Gold</span><div class="sp"></div>
      <button class="btn sm" data-a="${window.sour ? 'ccfolder' : 'toast'}" data-v="Opens your cloak folder" ${on ? '' : 'disabled'}>${ic('folder', 15)}Open folder</button>
      <label class="cc-switch">Custom cloak <button class="tog ${on ? 'on' : ''}" data-a="cctog" aria-label="Custom cloak on or off"></button></label></div>
    <div class="cc-body ${on ? '' : 'off'}">
      ${on ? '' : `<div class="cc-off frost ${once('ccoff', 'in')}" style="background:rgba(12,12,13,.92)"><b>Custom cloak is off</b><span>Players see the cloak you have equipped in the Wardrobe. Turn this on to show your own image.</span><button class="btn pri" data-a="cctog">${ic('power', 15)}Turn on</button></div>`}
      <div class="cc-inner">
        <div class="cc-top">
          <div class="crop frost"><div class="crop-frame" id="crop" data-drag="crop"><img id="cropimg" src="${img}" alt="" draggable="false" style="${ccImgStyle()}"><div class="grid"></div></div><small>Drag the image to place it</small></div>
          <div class="cc-ctl frost"><div class="cc-ctl-h"><h3>Position</h3><button class="btn sm" data-a="ccreset" ${on ? '' : 'disabled'}>${ic('reset', 15)}Reset position</button></div>
            ${[['zoom', 'Zoom', CC_ZMIN, CC_ZMAX, '%'], ['x', 'Left / right', -100, 100, ''], ['y', 'Up / down', -100, 100, '']].map(([k, n, mn, mx, u]) => `<div class="slab"><label for="cc-${k}">${n}</label><output id="cco-${k}">${S.cc[k]}${u}</output><input type="range" class="range" id="cc-${k}" min="${mn}" max="${mx}" value="${S.cc[k]}" style="--p:${((S.cc[k] - mn) / (mx - mn)) * 100}%" data-in="cc" data-k="${k}" data-u="${u}"></div>`).join('')}
            <div style="margin-top:auto;font-size:12px;color:var(--faint);line-height:1.45">Cloaks are 10 by 16. Tall images fit best. Scroll on the image to zoom.</div></div>
          <div class="prev frost"><div class="prev-h"><b style="font-size:14px">Preview</b><div class="seg" style="width:120px">${['2d', '3d'].map((v) => `<button class="${S.ccView === v ? 'on' : ''}" data-a="ccview" data-v="${v}">${v.toUpperCase()}</button>`).join('')}</div></div>
            <div class="prev-b">${S.ccView === '2d' ? `<div class="flat2d"><figure><div class="tex" id="tex1" style="${ccTexStyle(img)}"></div><figcaption>Outside</figcaption></figure><figure><div class="tex back" id="tex2" style="${ccTexStyle(img)}"></div><figcaption>Inside</figcaption></figure></div>`
              : window.LIVE_CC3D && window.LIVE_CC3D() ? '<div class="stage3d" id="ccstage3d"></div>' : `${P3D(img)}<span class="hint" style="position:absolute;left:14px;bottom:12px;font-size:12px;color:var(--faint);display:flex;gap:6px;align-items:center">${ic('rotate', 13)}Drag to turn</span>`}</div></div>
        </div>
        <div class="cc-saved"><div class="cc-saved-h"><b>Your cloaks</b><span>${D.cloaks.length} saved</span><div class="sp"></div>
</div>
          <div class="ccgrid scroll" data-sk="ccgrid">
            <button class="cct add" data-a="${window.sour ? 'ccupload' : 'toast'}" data-v="Pick an image to add"><span style="display:flex;flex-direction:column;align-items:center;gap:4px;font-size:12px;font-weight:700">${ic('plus', 22, 2)}Add<small style="font-weight:600;color:var(--faint);font-size:11px">or drop one</small></span></button>
            ${D.cloaks.map((c, i) => `<div class="cct ${S.ccSel === i ? 'on' : ''}" data-flip="cct-${esc(D.cloakNames[i])}" role="button" tabindex="0" data-a="ccpick" data-v="${i}" title="${esc(D.cloakNames[i])}">${im(ccImg(i))}<span class="nm">${esc(D.cloakNames[i].replace(/\.[a-z]+$/i, ''))}</span><button class="del" data-a="dlg" data-v="deleteCloak" data-x="${i}" title="Delete">${ic('trash', 14)}</button></div>`).join('')}
          </div></div>
        <div class="cc-foot">${Verdict()}<button class="btn pri lgsave" style="margin-left:auto" data-a="ccsave" ${S.ccCheck === 'checking' ? 'disabled' : ''}>${S.ccCheck === 'checking' ? '<span class="spin" style="width:14px;height:14px;border-width:2px"></span>Checking' : `${ic('check', 15, 2.4)}Save cloak`}</button></div>
      </div>
    </div></div>`;
}
const ccImgStyle = () => `width:${S.cc.zoom}%;height:auto;min-height:${S.cc.zoom}%;transform:translate(calc(-50% + ${S.cc.x * 1.2}px), calc(-50% + ${S.cc.y * 1.2}px))`;
const ccTexStyle = (img) => `background-image:url(${img});background-size:${S.cc.zoom}% auto;background-position:calc(50% + ${S.cc.x * 0.9}px) calc(50% + ${S.cc.y * 0.9}px)`;
function P3D(img) {
  const sk = D.skins[0];
  const box = (w, h, d, x, y, z, c) => {
    const f = (st, sh) => `<i class="face" style="${st};background:${c};filter:brightness(${sh})"></i>`;
    return `<div class="b" style="left:${x}px;top:${y}px;width:${w}px;height:${h}px;transform:translateZ(${z}px)">`
      + f(`width:${w}px;height:${h}px;transform:translateZ(${d / 2}px)`, 1) + f(`width:${w}px;height:${h}px;transform:rotateY(180deg) translateZ(${d / 2}px)`, .8)
      + f(`left:${(w - d) / 2}px;width:${d}px;height:${h}px;transform:rotateY(90deg) translateZ(${w / 2}px)`, .66) + f(`left:${(w - d) / 2}px;width:${d}px;height:${h}px;transform:rotateY(-90deg) translateZ(${w / 2}px)`, .66)
      + f(`top:${(h - d) / 2}px;width:${w}px;height:${d}px;transform:rotateX(90deg) translateZ(${h / 2}px)`, 1.12) + '</div>';
  };
  return `<div style="transform:scale(1.25);perspective:900px"><div class="p3d" id="p3d" data-drag="rot" style="transform:rotateX(-8deg) rotateY(${S.ccRot}deg)">
    ${box(64, 64, 64, 48, 0, 0, '#5a3b26')}
    <img src="${sk.headUrl || 'a/head/NovaRunner.png'}" alt="" style="position:absolute;left:48px;top:0;width:64px;height:64px;transform:translateZ(32.5px);image-rendering:pixelated;backface-visibility:hidden">
    ${box(64, 96, 32, 48, 64, 0, sk.shirt)}${box(32, 96, 32, 16, 64, 0, sk.arm)}${box(32, 96, 32, 112, 64, 0, sk.arm)}
    ${box(32, 96, 32, 48, 160, 0, sk.pants)}${box(32, 96, 32, 80, 160, 0, sk.pants)}
    <div class="b" style="left:40px;top:62px;width:80px;height:128px;transform-origin:50% 0;transform:translateZ(-18px) rotateX(-10deg)">
      <i class="face" id="cape3d" style="width:80px;height:128px;transform:rotateY(180deg);${ccTexStyle(img)}"></i>
      <i class="face" style="width:80px;height:128px;background:#2a2a30"></i></div>
  </div></div>`;
}
/* Resource packs: the ones that are on, top first, then the folder as it is on disk - a
 * plain folder of packs is a folder row that opens, and every pack says which Minecraft versions it was made for.
 * While a profile reads its packs the first time, a bar shows how far it is. */
const PACK_DEMO = [['Sour PvP 16x', '', '1.6 - 1.8.9'], ['Faithful 32x', '', '1.6 - 1.8.9'], ['Bobby Overlay', '1.8 PvP', '1.6 - 1.8.9'], ['Default Dark UI', '1.8 PvP', '1.6 - 1.8.9'], ['Low Fire', '', '1.21.4'], ['Clear Glass', '', '1.6 - 1.8.9']];
function PackList(p) {
  const list = window.LIVE_PACKS ? window.LIVE_PACKS(p) : PACK_DEMO.slice(0, p.packs).map(([n, g, mc], i) => ({ name: (g ? g + '/' : '') + n, t: n, g, mc, other: mc !== '1.6 - 1.8.9', on: i < 2, order: i + 1, icon: null, d: '' }));
  if (window.LIVE_PACKS && !list.length) {
    const busy = window.PACKS_BUSY && window.PACKS_BUSY(p), pr = window.PACKS_PROG && window.PACKS_PROG(p);
    if (busy) {
      const f = pr && pr.total ? Math.min(1, pr.done / pr.total) : 0;
      return `<div class="pkread"><span class="spin" style="width:16px;height:16px"></span><div class="t"><b>Reading your packs</b><span>${pr && pr.total ? `${pr.done} of ${pr.total} checked` : 'Looking in the folder…'}</span></div>
        <div class="pkbar"><i style="width:${(f * 100).toFixed(1)}%"></i></div></div>`;
    }
    return `<div style="margin:14px 16px;padding:18px;border-radius:12px;border:1.5px dashed rgba(255,255,255,.12);text-align:center;color:var(--faint);font-size:12.5px">No resource packs yet. Add .zip packs to use them here.</div>`;
  }
  const row = (k, i, inFolder) => `<div class="mrow ${inFolder ? 'pkin' : ''}" data-pack="${esc(k.name)}" draggable="${k.on ? 'true' : 'false'}"><span style="color:var(--faint);cursor:${k.on ? 'grab' : 'default'};opacity:${k.on ? 1 : .35}">${ic('grip', 16)}</span>${k.icon ? `<span class="mico img"><img src="${k.icon}" style="image-rendering:pixelated" alt=""></span>` : `<span class="mico" style="background:hsl(${i * 50 + 120} 40% 22%);color:hsl(${i * 50 + 120} 60% 70%)">${esc((k.t || '?')[0])}</span>`}<span class="t"><b>${esc(k.t)}${k.mc ? ` <span class="pill pkver ${k.other ? 'warn' : ''}" ${tip(k.other ? 'Made for another version' : 'Made for this version', 'Minecraft ' + k.mc)}>${esc(k.mc)}</span>` : ''}</b><span>${k.on ? 'On, order ' + k.order : 'Off'}${k.on && k.g ? ' · in ' + esc(k.g) : ''}</span>${k.d ? `<small>${esc(k.d)}</small>` : ''}</span><button class="tog ${k.on ? 'on' : ''}" data-a="packon" data-v="${esc(k.name)}"></button></div>`;
  const on = list.filter((k) => k.on).sort((a, b) => a.order - b.order), off = list.filter((k) => !k.on);
  const groups = []; off.forEach((k) => { if (!k.g) return; let g = groups.find((x) => x.n === k.g); if (!g) groups.push(g = { n: k.g, items: [] }); g.items.push(k); });
  groups.sort((a, b) => a.n.localeCompare(b.n));
  S.pkOpen = S.pkOpen || {};
  let i = 0;
  return (on.length ? `<div class="pkh">On, top first</div>${on.map((k) => row(k, i++)).join('')}` : '')
    + (off.length ? `<div class="pkh">${on.length ? 'Off' : 'Your packs'}</div>` : '')
    + groups.map((g) => { const open = !!S.pkOpen[p.id + '/' + g.n], n = list.filter((k) => k.g === g.n).length, onN = n - g.items.length;
      return `<button class="mrow pkfold ${open ? 'open' : ''}" data-a="pkfold" data-v="${esc(g.n)}"><span class="pkchev">${ic('right', 15, 2.2)}</span><span class="mico pkfico">${ic('folder', 18)}</span><span class="t"><b>${esc(g.n)}</b><span>${n} ${n === 1 ? 'pack' : 'packs'}${onN ? `, ${onN} on` : ''}</span></span></button>${open ? g.items.map((k) => row(k, i++, true)).join('') : ''}`; }).join('')
    + off.filter((k) => !k.g).map((k) => row(k, i++)).join('');
}
function Skins() {
  const sk = D.skins[S.skinSel];
  const fig = (s, z) => { const slim = z > 1 || s.slim == null ? S.skinModel === 'slim' : s.slim, P = s.parts, bg = (u, c) => P ? `url(${u}) 0 0/100% 100% no-repeat` : c;
    return `<div class="mcfig" style="zoom:${z}"><img class="hd head" src="${s.headUrl || `a/head/${s.head}.png`}" alt=""><i class="al" style="background:${bg(P && (slim ? P.armRs : P.armR), s.arm)};${slim ? 'width:18px;justify-self:end' : ''}"></i><i class="bd" style="background:${bg(P && P.body, s.shirt)}"></i><i class="ar" style="background:${bg(P && (slim ? P.armLs : P.armL), s.arm)};${slim ? 'width:18px' : ''}"></i><div class="lg"><i style="background:${bg(P && P.legR, s.pants)}"></i><i style="background:${bg(P && P.legL, s.pants)};${P ? '' : 'filter:brightness(.85)'}"></i></div></div>`; };
  /* Laid out like the in-game Skins screen: copy-a-player above the saved skins on the left,
     the preview on the right with the arms pill on top and the name + Use bar under it. Every saved skin has its own
     delete button on hover, easier to find than the right-click menu. */
  const dirty = S.skinSel || (window.LIVE_SKINDIRTY && window.LIVE_SKINDIRTY()), busy = window.LIVE_SKINBUSY && window.LIVE_SKINBUSY();
  const arms = (s, i) => (i === S.skinSel ? S.skinModel === 'slim' : s.slim) ? 'Slim arms' : 'Classic arms';
  return `<div class="${once('tab-skins', 'ob-anim')} skins">
    <section class="clist frost sklist">
      <div class="skhead"><b>Copy a player's skin</b></div>
      <div class="skfind"><div class="search" style="flex:1">${ic('search', 15)}<input id="skincopy" class="field" placeholder="Type a Minecraft name" data-in="skinCopy" value="${esc(S.skinCopy)}"></div>
        <button class="btn" data-a="skincopy">${ic('copy', 15)}Copy</button>
        <button class="btn" data-a="${window.sour ? 'skinupload' : 'toast'}" data-v="Pick a 64 × 64 skin file">${ic('upload', 15)}Upload a skin</button></div>
      <div class="skhead"><b>Saved skins</b><span class="pill">${D.skins.length}</span><span class="skhint">Changes your Minecraft skin on every server and client</span></div>
      <div class="scroll" style="flex:1"><div class="skgrid">${D.skins.map((s, i) => `<div class="sk ${S.skinSel === i ? 'on' : ''}" role="button" tabindex="0" data-a="skinpick" data-v="${i}" data-ctx="skin" data-id="${i}">
          <span class="skfig">${fig(s, 0.62)}</span><span class="sknm"><b>${esc(s.n)}</b><span>${i === 0 ? 'Equipped' : 'Saved'} · ${arms(s, i)}</span></span>
          ${i === 0 ? `<span class="skok">${ic('check', 13, 3)}</span>` : `<button class="skdel" data-a="dlg" data-v="deleteSkin" data-x="${i}" title="Delete this skin">${ic('trash', 15)}</button>`}</div>`).join('')}
        <button class="sk add" data-a="${window.sour ? 'skinupload' : 'toast'}" data-v="Pick a skin file to save">${ic('plus', 24, 2)}<b>Add a skin</b></button></div></div>
    </section>
    <section class="skin-stage frost">
      <div class="sktop"><div class="seg" style="width:170px">${['classic', 'slim'].map((m) => `<button class="${S.skinModel === m ? 'on' : ''}" data-a="skinmodel" data-v="${m}">${m[0].toUpperCase() + m.slice(1)}</button>`).join('')}</div></div>
      ${window.LIVE_SK3D && window.LIVE_SK3D() && sk.src ? '<div class="stage3d" id="skstage3d" style="flex:1"></div>' : `<div class="stage" style="flex:1">${fig(sk, 1.9)}<div class="floor" style="bottom:9%"></div></div>`}
      <div class="skbar"><b>${esc(sk.n)}</b>${S.skinSel === 0 && window.LIVE_SKINREVERT && window.LIVE_SKINREVERT() ? `<button class="btn ghost" data-a="skinrevert" ${busy ? 'disabled' : ''} ${tip('Revert to original', 'Restores the skin this account had before you changed it here')}>${ic('reset', 15)}Revert to original</button>` : ''}${dirty ? `<button class="btn pri" data-a="skinapply" ${busy ? 'disabled' : ''}>${ic('check', 15, 2.4)}Use this skin</button>` : `<span class="btn skeq">${ic('check', 15, 2.4)}Equipped</span>`}</div>
    </section>
  </div>`;
}

/* ------------------------------------------------------------------ playtime, screenshots */
/* Hover tips. Any element with data-tip="title|detail" gets a small
   card above it; one delegated handler, rebuilt after every render. */
const DAYS = ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday'];
const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
const TODAY = window.sour ? (() => { const d = new Date(); d.setHours(0, 0, 0, 0); return d; })() : new Date(2026, 10, 8);  // Sunday: the example data's "today"
const dayName = (back) => { const d = new Date(TODAY); d.setDate(d.getDate() - back); return `${DAYS[(d.getDay() + 6) % 7]}, ${d.getDate()} ${MONTHS[d.getMonth()]}`; };
const frB = (n) => (window.LIVE_FRBADGE && window.LIVE_FRBADGE(n)) || null;
/* The Friends button's red number: things waiting on you (incoming requests + unread messages), never who is online. */
function frAlerts() {
  const sum = (a) => (a || []).reduce((t, x) => t + (x.unread || 0), 0);
  return (S.frReqs || []).length + sum(D.friends) + sum(S.grps)
    + ((window.LIVE_FR && window.LIVE_FR.strangerUnread && window.LIVE_FR.strangerUnread()) || 0);
}
/* Name colour by rank, matching the name mark: developer/staff/beta/Gold come with a colour; free players (green
   mark, no colour) get the mark's green, lifted so it reads on the dark panels. */
const FREE_GREEN = '#62B23A';
/* A name's rank: the developer badge says Developer, a beta tester's says Beta tester, both in the
   badge's own colour with the line under the name in that same colour; Sour Gold is gold (or the member's own name
   colour), and green is ONLY for free players. The badge's mark names the kind (friends.rs badge_of): maroon =
   developer, crimson = staff, teal = beta tester, green = free, anything else = Gold. A green badge on an account
   we know has Gold (it hides its plan from /players/query) stays gold. `tier` is the account's own, when known. */
const RANK_KIND = { maroon: ['dev', 'Developer'], crimson: ['staff', 'Staff'], teal: ['beta', 'Beta tester'] };
function rankOf(n, isGold, tier) {
  const b = frB(n), k = b && RANK_KIND[b.mark];
  if (k) return { kind: k[0], label: k[1], color: b.color || FREE_GREEN, sub: b.color || FREE_GREEN };
  if (tier === 'developer') return { kind: 'dev', label: 'Developer', color: '#B0303C', sub: '#B0303C' };
  if (isGold || (b && b.mark && b.mark !== 'green')) { const c = b && b.mark && b.mark !== 'green' && b.color ? b.color : 'var(--gold-hi)'; return { kind: 'gold', label: 'Sour Gold', color: c, sub: 'var(--gold-hi)' }; }
  return { kind: 'free', label: 'Free', color: FREE_GREEN, sub: 'var(--faint)' };
}
const nameCol = (n, gold) => rankOf(n, gold).color;
const frName = (n) => { const b = frB(n); return b ? `<b class="frn" style="color:${esc(b.color || FREE_GREEN)}"><img class="frmark" src="../next/media/marks/${esc(b.mark || 'green')}.png" alt="">${esc(n)}</b>` : `<b>${esc(n)}</b>`; };
const tip = (a, b) => `data-tip="${esc(a)}${b ? '|' + esc(b) : ''}"`;
const sessOf = (m) => Math.max(1, Math.round(m / 26));
/* All sessions: every session in the picked range, newest first, a header per day with that
 * day's total. Reached from the arrow on the Home card's Recent sessions and from the Playtime card. */
function AllSessions(L) {
  const all = L ? L.all : D.sessions.concat(D.sessions).map((x, i) => Object.assign({ day: dayName(Math.floor(i / 3)), m: 30 + i * 7 }, x));
  // The header is the time PLAYED that day (L.dayTotal: an overnight session counts toward both days), not the
  // sum of the sessions that started on it - that sum read 27 h on a day for a player.
  const days = []; all.forEach((x) => { let d = days[days.length - 1]; if (!d || d.day !== x.day) days.push(d = { day: x.day, rows: [], m: 0, t: x.t }); d.rows.push(x); d.m += x.m || 0; });
  if (L && L.dayTotal) days.forEach((d) => { if (d.t != null) d.m = L.dayTotal(d.t); });
  return `<div data-key="pg-ptall" class="page ${once('pg-ptall', 'enter')}"><div class="scroll" data-sk="ptall" style="height:100%">
    <div class="phead"><button class="btn sm ghost" data-a="ptallback">${ic('left', 15, 2.2)}Playtime</button><h1>All sessions</h1><span class="pill">${all.length}</span><div class="sp"></div><div class="seg" style="width:300px">${[['7', 'Last 7 days'], ['30', 'Last 30 days'], ['all', 'All time']].map(([k, n]) => `<button class="${S.ptRange === k ? 'on' : ''}" data-a="ptrange" data-v="${k}">${n}</button>`).join('')}</div></div>
    <div class="ptall">${days.length ? days.map((d) => `<section class="pt-card frost" style="gap:0"><div class="ptday"><b>${esc(d.day)}</b><span>${d.rows.length} ${d.rows.length === 1 ? 'session' : 'sessions'} · ${hm(Math.round(d.m))}</span></div>
      ${d.rows.map((x) => `<div class="srow"><span class="t"><b>${esc(x.srv)}</b><span>${esc(String(x.when).replace(/^.*, (?=\d\d:\d\d$)/, ''))} · ${esc(x.prof)}</span></span><b class="num" style="font-size:13px">${x.len}</b></div>`).join('')}</section>`).join('')
      : `<section class="pt-card frost"><p class="anote" style="margin:0">No sessions in this range yet.</p></section>`}</div>
  </div></div>`;
}
function Playtime() {
  const L = window.LIVE_PT ? window.LIVE_PT(S.ptRange) : null;
  if (S.ptAll) return AllSessions(L);
  const TS = L ? L.top : D.topServers, BP = L ? L.prof : D.byProfile, SE = L ? L.sessions : D.sessions;
  const max = Math.max(1, ...D.week.map((d) => d[1]));
  let seed = 7; const rnd = () => (seed = (seed * 9301 + 49297) % 233280) / 233280;
  const HW = 26;                                              // weeks shown: half a year fills the card at a readable size
  const mon = (back) => { const d = new Date(TODAY); d.setDate(d.getDate() - back); return d.getMonth(); };
  let lastM = -1;
  const heat = `<span></span>${['Mon', '', 'Wed', '', 'Fri', '', 'Sun'].map((d) => `<span class="hd">${d}</span>`).join('')}` + Array.from({ length: HW }, (_, w) => {
    const m0 = mon((HW - 1 - w) * 7 + 6), lab = m0 !== lastM && w < HW - 2 ? MONTHS[m0] : ''; lastM = m0;
    return `<span class="hm">${lab}</span>` + Array.from({ length: 7 }, (_, d) => { const v = rnd(), back = (HW - 1 - w) * 7 + ((TODAY.getDay() + 6) % 7 - d), H = L && back >= 0 ? L.heat(back) : null, m = H ? H.m : v < .18 ? 0 : Math.round(v * 240);
      if (back < 0) return '<i class="fut"></i>';
      return `<i style="background:${m ? `rgba(47,194,74,${(H ? .18 + .8 * Math.min(1, H.m / L.heatMax) : .18 + v * .8).toFixed(2)})` : 'rgba(255,255,255,.05)'}" ${tip(m ? hm(m) : 'Did not play', [back === 0 ? 'Today' : dayName(back)].concat(m ? (H ? H.tip.split(' · ').slice(1) : [`${sessOf(m)} session${sessOf(m) > 1 ? 's' : ''}`]) : []).join(' · '))}></i>`; }).join(''); }).join('');
  const tsum = TS.reduce((a, x) => a + x[1], 0) || 1, psum = BP.reduce((a, x) => a + x[1], 0) || 1;
  const tmax = (TS[0] || [0, 1])[1] || 1, pmax = (BP[0] || [0, 1])[1] || 1;
  return `<div data-key="pg-pt" class="page ${once('pg-pt', 'enter')}"><div class="scroll" data-sk="pt" style="height:100%">
    <div class="phead"><h1>Playtime</h1><div class="sp"></div><div class="seg" style="width:300px">${[['7', 'Last 7 days'], ['30', 'Last 30 days'], ['all', 'All time']].map(([k, n]) => `<button class="${S.ptRange === k ? 'on' : ''}" data-a="ptrange" data-v="${k}">${n}</button>`).join('')}</div></div>
    <div class="pt">
      <div style="display:flex;flex-direction:column;gap:16px;min-width:0">
        <div class="stat3">${(L ? L.stats : [['Played', '14h 02m', 'Was 19h 35m the week before'], ['Sessions', '45', 'Longest: 1h 48m on Friday'], ['Streak', '46 days', 'Since 24 Sep. Play today to keep it going.'], ['Average session', '19m', 'Up 3m on the week before']]).map(([a, b, h]) => `<div class="frost" ${tip(a, h)}><span>${a}</span><b class="num">${b}</b></div>`).join('')}</div>
        <section class="pt-card frost"><div style="display:flex;justify-content:space-between;align-items:baseline"><h3>${L ? L.dayTitle : 'By day'}</h3><span style="font-size:12.5px;color:var(--faint)">${L ? L.dayNote : '5h 33m less than the week before'}</span></div>
          <div class="bigbars${L && L.bars.length > 14 ? ' dense' : ''}" style="margin-top:12px">${L ? L.bars.map((b) => `<div ${tip(b.m ? hm(b.m) : 'Did not play', [b.t].concat(b.m ? b.h.split(' · ').slice(1) : []).join(' · '))}><i class="${b.on ? 'on' : ''}${b.m && b.m === L.barMax ? ' top' : ''}" style="height:${Math.max(4, (b.m / L.barMax) * 100)}%"><em>${b.m ? hm(b.m) : ''}</em></i><small>${b.l}</small></div>`).join('') : D.week.map(([d, m], i) => `<div ${tip(i === 6 ? 'Today' : dayName(6 - i), `${hm(m)} · ${sessOf(m)} session${sessOf(m) > 1 ? 's' : ''} · mostly Hypixel`)}><i class="${i === 6 ? 'on' : ''}" style="height:${Math.max(4, (m / max) * 100)}%"><em>${hm(m)}</em></i><small>${['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'][i]}</small></div>`).join('')}</div></section>
        <section class="pt-card frost"><div style="display:flex;justify-content:space-between;align-items:baseline"><h3>Last 6 months</h3><span class="legend">Less<i style="background:rgba(255,255,255,.05)"></i><i style="background:rgba(47,194,74,.3)"></i><i style="background:rgba(47,194,74,.55)"></i><i style="background:rgba(47,194,74,.8)"></i><i style="background:rgba(47,194,74,.98)"></i>More</span></div>
          <div class="heat" style="--hw:${HW}">${heat}</div>
          <div class="heatnote">${(L ? L.notes : [['Best day', 'Saturday, 7 Nov', '3h 41m on Hypixel'], ['Most active', 'Evenings', '7 to 10 pm'], ['Days played', '139 of 182', '76% of days'], ['Longest streak', '46 days', 'Still going']]).map(([a, b, c]) => `<div><b>${a}</b><span>${b}</span><small>${c}</small></div>`).join('')}</div></section>
      </div>
      <div style="display:flex;flex-direction:column;gap:16px">
        <section class="pt-card frost"><h3>Top servers</h3>${TS.map(([n, m]) => `<div class="hbar" ${tip(n, `${hm(m)} · ${Math.round((m / tsum) * 100)}% of your time`)}><b style="font-size:13px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${n}</b><i style="width:${(m / tmax) * 100}%"></i><span>${hm(m)}</span></div>`).join('')}</section>
        <section class="pt-card frost"><h3>By profile</h3>${BP.map(([n, m, mod]) => `<div class="hbar" ${tip(n, `${hm(m)} · ${Math.round((m / psum) * 100)}% of your time`)}><b style="font-size:13px">${n}</b><i style="width:${(m / pmax) * 100}%;background:${(L ? mod : n === 'Modern') ? 'var(--v1211)' : 'var(--zest)'}"></i><span>${hm(m)}</span></div>`).join('')}</section>
        <section class="pt-card frost" style="gap:0"><div style="display:flex;align-items:center;justify-content:space-between;margin-bottom:8px"><h3 style="margin:0">Recent sessions</h3><button class="btn sm ghost" data-a="ptall">All sessions${ic('right', 13, 2.4)}</button></div>${SE.map((s) => `<div class="srow"><span class="t"><b>${esc(s.srv)}</b><span>${s.when} · ${esc(s.prof)}</span></span><b class="num" style="font-size:13px">${s.len}</b></div>`).join('')}</section>
      </div></div></div></div>`;
}
const selN = (n) => `${n} selected`;
/* Screenshots: three views - Years, Months, All - and in All a zoom from a dense
   contact sheet to big tiles, with a heading per day (per month at the two smallest sizes). Folders: the first few
   are chips, the rest sit in a "More" list ordered by when each was last picked, and dragging there sets your own
   order. Select mode copies (the files, so a paste into a folder or a chat takes them all), saves to a folder or
   deletes, by click, drag across, shift-click for a run, or a whole day or month from its heading. */
let sfDragEnd = 0;
// After the next render, bring `sel` to the top of the list (Years -> a year's months, Months -> that month).
function shotJump(sel) { requestAnimationFrame(() => { const sc = win.querySelector('[data-sk="shots"]'), el = sc && sc.querySelector(sel); if (el) sc.scrollTop += el.getBoundingClientRect().top - sc.getBoundingClientRect().top - 70; }); }
// A zoom keeps the screenshot at the top of the view where it was.
function shotKeep(change) {
  const sc = win.querySelector('[data-sk="shots"]'), top = sc ? sc.getBoundingClientRect().top + 70 : 0;
  const first = sc && [...sc.querySelectorAll('.sgrid .shot')].find((n) => n.getBoundingClientRect().bottom > top);
  const id = first && first.dataset.id, off = first ? first.getBoundingClientRect().top - top : 0;
  change(); if (S.shotN) S.shotN = Math.max(S.shotN, shotPage()); render();
  if (!id || !sc) return;
  const el = sc.querySelector(`.sgrid .shot[data-id="${CSS.escape(id)}"]`); if (el) sc.scrollTop += el.getBoundingClientRect().top - top - off;
}
const SHOT_SZ = [92, 136, 196, 256, 360], SHOT_PAGE = [300, 160, 96, 60, 36], SHOT_PILLS = 3;
const FULLMONTHS = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];
const shotZ = () => (UIP.sz == null ? 3 : Math.max(0, Math.min(4, +UIP.sz)));
const shotPage = () => SHOT_PAGE[shotZ()];
// s[5] is the file time (live.js); the example data only has its label ("7 Nov, 21:14"), read against TODAY
function shotT(s) {
  if (typeof s[5] === 'number') return s[5];
  if (s._t) return s._t;
  const m = /^(\d+) (\w{3}), (\d\d):(\d\d)/.exec(s[2] || ''), mo = m ? MONTHS.indexOf(m[2]) : -1;
  if (!m || mo < 0) return (s._t = 0);
  const d = new Date(TODAY.getFullYear(), mo, +m[1], +m[3], +m[4]); if (d > new Date(TODAY.getTime() + 864e5)) d.setFullYear(d.getFullYear() - 1);
  return (s._t = d.getTime());
}
const shotList0 = () => D.shots.filter((s) => S.shotF === 'All' || s[1] === S.shotF);
function shotGroups(list, byMonth) {
  const out = []; const yr = TODAY.getFullYear();
  list.forEach((s) => {
    const d = new Date(shotT(s)), key = byMonth ? `m${d.getFullYear()}-${d.getMonth()}` : `d${d.getFullYear()}-${d.getMonth()}-${d.getDate()}`;
    let g = out[out.length - 1];
    if (!g || g.key !== key) {
      const label = !shotT(s) ? 'No date' : byMonth ? `${FULLMONTHS[d.getMonth()]} ${d.getFullYear()}`
        : `${DAYS[(d.getDay() + 6) % 7]} ${d.getDate()} ${FULLMONTHS[d.getMonth()]}${d.getFullYear() !== yr ? ' ' + d.getFullYear() : ''}`;
      out.push(g = { key, label, rows: [] });
    }
    g.rows.push(s);
  });
  return out;
}
// The folder order: the player's own once one has been dragged, else the one picked most recently first (frozen while the page
// is open, so picking a chip never moves the chips under the pointer).
function shotFolders() {
  const fs = (D.shotFolders || ['All', 'g', 'Modern', 'test', 'Quick Launch']).filter((f) => f !== 'All');
  if (UIP.sfm && Array.isArray(UIP.sfo)) { const o = UIP.sfo.filter((f) => fs.includes(f)); return o.concat(fs.filter((f) => !o.includes(f))); }
  const key = fs.slice().sort().join('|');
  if (!S.sfSnap || S.sfSnapK !== key) {
    S.sfSnapK = key;
    const last = UIP.sfl || {}, n = (f) => D.shots.filter((x) => x[1] === f).length;
    S.sfSnap = fs.slice().sort((a, b) => (last[b] || 0) - (last[a] || 0) || n(b) - n(a));
  }
  return S.sfSnap;
}
const shotCount = (f) => (f === 'All' ? D.shots.length : D.shots.filter((x) => x[1] === f).length);
function shotTile(s, sel) {
  return `<button class="shot ${sel && sel.includes(s[0]) ? 'sel' : ''}" data-flip="shot-${s[0]}" data-a="${sel ? 'noop' : 'shotview'}" data-v="${s[0]}" data-ctx="shot" data-id="${s[0]}">${im(shotSrc(s, 1))}<span>${esc(s[1])} · ${s[2]}</span><i class="shotck">${ic('check', 14, 3)}</i></button>`;
}
function Screenshots() {
  const fs = shotFolders(), list = shotList0(), view = S.shotSel ? 'all' : UIP.sv || 'all', z = shotZ();
  const sel = S.shotSel; // null = not selecting; else the ids picked
  const pills = fs.slice(0, SHOT_PILLS), more = fs.slice(SHOT_PILLS), moreOn = more.includes(S.shotF);
  const chip = (f) => `<button class="chip ${S.shotF === f ? 'on' : ''}" data-a="shotf" data-v="${esc(f)}">${esc(f)}<small>${shotCount(f)}</small></button>`;
  const folderRow = `<div class="chips shotfs">${chip('All')}${pills.map(chip).join('')}${fs.length > SHOT_PILLS || fs.length ? `<button class="chip ${moreOn ? 'on' : ''}" data-a="shotfmenu" ${tip('Folders', 'Every folder, in your order. Drag to reorder.')}>${moreOn ? esc(S.shotF) + `<small>${shotCount(S.shotF)}</small>` : more.length ? `More<small>${more.length}</small>` : 'Folders'}${ic('down', 13, 2.4)}</button>` : ''}</div>`;
  const zoom = view === 'all' ? `<div class="shotzoom" ${tip('Size', 'Ctrl + scroll works too')}><button class="ibtn" data-a="shotzoom2" data-v="-1" ${z === 0 ? 'disabled' : ''} aria-label="Smaller">${ic('minus', 15, 2.4)}</button><button class="ibtn" data-a="shotzoom2" data-v="1" ${z === 4 ? 'disabled' : ''} aria-label="Bigger">${ic('plus', 15, 2.4)}</button></div>` : '';
  const views = `<div class="seg shotviews">${[['years', 'Years'], ['months', 'Months'], ['all', 'All']].map(([k, n]) => `<button class="${view === k ? 'on' : ''}" data-a="shotv" data-v="${k}">${n}</button>`).join('')}</div>`;
  const head = sel
    ? `<span class="shotseln" id="shotseln">${selN(sel.length)}</span><button class="btn" data-a="shotselall">${list.length && list.every((s) => sel.includes(s[0])) ? 'Select none' : 'Select all'}</button>
       <button class="btn" data-a="shotcopymany" ${sel.length ? '' : 'disabled'} ${tip('Copy', 'Paste into a folder, Discord or a chat')}>${ic('copy', 15)}Copy</button>
       <button class="btn" data-a="shotexport" ${sel.length ? '' : 'disabled'} ${tip('Save to folder', 'Copies them into a folder you pick')}>${ic('download', 15)}Save to folder</button>
       <button class="btn danger" data-a="dlg" data-v="deleteShots" ${sel.length ? '' : 'disabled'}>${ic('trash', 15)}Delete</button><button class="btn" data-a="shotselx">Done</button>`
    : `${views}${zoom}<button class="btn" data-a="shotsel" ${tip('Select', 'Click, drag across, or shift-click a run')}>${ic('check', 15, 2.3)}Select</button><button class="btn" data-a="${window.sour ? 'shotaddfolder' : 'toast'}" data-v="Pick a folder to include">${ic('plus', 15, 2.3)}Add folder</button>`;
  let body;
  if (!list.length) body = `<div class="shotempty">No screenshots here yet. Press F2 in game to take one.</div>`;
  else if (view === 'years') {
    const ys = []; list.forEach((s) => { const y = new Date(shotT(s)).getFullYear(); let g = ys[ys.length - 1]; if (!g || g.y !== y) ys.push(g = { y, rows: [] }); g.rows.push(s); });
    body = `<div class="shotyears">${ys.map((g) => `<button class="shotcard big" data-a="shotyear" data-v="${g.y}">${im(shotSrc(g.rows[0], 0))}<span class="sc-t"><b>${g.y}</b><small>${g.rows.length} ${g.rows.length === 1 ? 'screenshot' : 'screenshots'}</small></span></button>`).join('')}</div>`;
  } else if (view === 'months') {
    const ms = shotGroups(list, true), byY = [];
    ms.forEach((m) => { const y = m.label.split(' ')[1] || ''; let g = byY[byY.length - 1]; if (!g || g.y !== y) byY.push(g = { y, ms: [] }); g.ms.push(m); });
    body = byY.map((g) => `<div class="shotyh" data-shoty="${esc(g.y)}"><b>${esc(g.y)}</b></div><div class="shotmonths">${g.ms.map((m) => `<button class="shotcard" data-a="shotmonth" data-v="${m.key}">${im(shotSrc(m.rows[0], 1))}<span class="sc-t"><b>${esc(m.label.split(' ')[0])}</b><small>${m.rows.length}</small></span></button>`).join('')}</div>`).join('');
  } else {
    const shown = list.slice(0, S.shotN || shotPage()), groups = shotGroups(shown, z <= 1), total = {};
    shotGroups(list, z <= 1).forEach((g) => (total[g.key] = g.rows.length)); // a heading counts its whole day, not just the part loaded
    body = `<div class="sgrid z${z} ${sel ? 'selecting' : ''}" style="--sz:${SHOT_SZ[z]}px">${groups.map((g) => {
      const all = sel && g.rows.every((s) => sel.includes(s[0]));
      return `<div class="sgh" data-shotg="${g.key}"><b>${esc(g.label)}</b><small>${total[g.key]}</small>${sel ? `<button class="btn sm ghost" data-a="shotselsec" data-v="${g.key}">${all ? 'Unselect' : 'Select'}</button>` : ''}</div>${g.rows.map((s) => shotTile(s, sel)).join('')}`;
    }).join('')}${list.length > shown.length ? `<div class="smore" data-key="smore">Showing ${shown.length} of ${list.length}</div>` : ''}</div>`;
  }
  return `<div data-key="pg-shots" class="page ${once('pg-shots', 'enter')}"><div class="scroll" data-sk="shots" style="height:100%">
    <div class="phead"><h1>Screenshots</h1><span class="pill">${D.shots.length}</span><div class="sp"></div>${head}</div>
    <div class="shotbar">${folderRow}</div>
    ${body}</div></div>`;
}

/* ------------------------------------------------------------------ settings */
/* Performance data. perfRows draws the example AND the last report from the body that is sent, so
   the page always shows every field. A new field in perfshare.rs `report` needs a row here. */
const PERF_EXAMPLE = { game: '1.8.9', client: '1.1.13', fps: { avg: 214, low1: 96, stutters: 7, minutes: 381 }, play: { lobbyMin: 100, gameMin: 315 },
  pc: { cpu: 'Intel Core i5-10400F', threads: 12, gpu: 'NVIDIA GeForce GTX 1650', driver: '4.6.0 NVIDIA 581.42', ramGb: 16, os: 'windows' },
  settings: { width: 1920, height: 1080, chunks: 8, shaders: false, vulkan: true }, memory: { usedMb: 2150, maxMb: 4096, pauses: 14, pauseMs: 210, longestMs: 38 },
  threadPct: { main: 92.4, chunks: 22.1, sound: 2.3, network: 0.6, other: 4.8 } };
const PERF_OS = { windows: 'Windows', macos: 'macOS', linux: 'Linux' };
const PERF_THREADS = [['main', 'Main'], ['chunks', 'chunk building'], ['server', 'singleplayer world'], ['sound', 'sound'], ['network', 'network'], ['other', 'other']];
const perfMin = (m) => (m >= 60 ? Math.floor(m / 60) + ' h ' : '') + (m % 60) + ' min';
function perfRows(r) {
  const f = r.fps || {}, p = r.play || {}, pc = r.pc || {}, s = r.settings || {}, m = r.memory || {}, t = r.threadPct;
  const gb = (mb) => (mb / 1024).toFixed(1).replace('.0', '');
  return [
    ['Performance', [['Average FPS', f.avg], ['1% low', f.low1], ['Stutters', f.stutters], ['Time measured', perfMin(f.minutes || 0)], ['Time played', perfMin(p.lobbyMin || 0) + ' in lobbies, ' + perfMin(p.gameMin || 0) + ' in games']]
      .concat(t ? [['Processor use', PERF_THREADS.filter(([k]) => t[k] != null).map(([k, n]) => n + ' ' + t[k] + '%').join(', ')]] : [])
      .concat([['Game memory', gb(m.usedMb || 0) + ' of ' + gb(m.maxMb || 0) + ' GB used'], ['Memory cleanup', m.pauses + ' pauses, ' + m.pauseMs + ' ms in total, longest ' + m.longestMs + ' ms']])],
    ['Your PC', [['Processor', pc.cpu + ', ' + pc.threads + ' threads'], ['Graphics card', pc.gpu], ['Graphics driver', pc.driver], ['Memory', pc.ramGb + ' GB'], ['System', PERF_OS[pc.os] || pc.os]]],
    ['Game', [['Version', r.game + ', Sour Client ' + r.client], ['Settings', s.width + ' x ' + s.height + ', ' + s.chunks + ' chunks, shaders ' + (s.shaders ? 'on' : 'off') + ', ' + (s.vulkan ? 'Vulkan' : 'OpenGL')]]],
  ];
}
const perfReport = (r) => perfRows(r).map(([h, rows]) => `<div class="sbox" style="flex:none"><div class="sbox-h" style="padding:4px 0 2px"><h3>${h}</h3></div>${rows.map(([k, v]) => `<div class="kv" style="padding:6px 0"><span style="color:var(--mute);font-size:13px">${k}</span><b style="font-size:13px;text-align:right">${esc(String(v))}</b></div>`).join('')}</div>`).join('');
const SETS = [['account', 'Account', 'users'], ['gold', 'Sour Gold', 'crown'], ['appearance', 'Appearance', 'image'], ['launcher', 'Launcher', 'monitor'], ['game', 'Game', 'play'], ['privacy', 'Privacy', 'shield'], ['notifications', 'Notifications', 'bell'], ['about', 'About', 'info']];
const tg = (k, label, hint) => `<div class="kv"><span class="t"><b>${label}</b><span>${hint}</span></span><button class="tog ${S.prefs[k] ? 'on' : ''}" data-a="pref" data-v="${k}" aria-label="${label}"></button></div>`;
function Settings() {
  const sec = S.setSec;
  let main = '';
  if (sec === 'account') main = `<div class="sbox frost"><div class="sbox-h"><h3>Accounts on this PC</h3><p>Switch from the account menu at the top right.</p></div>
    ${D.accounts.map((a) => `<div class="kv"><span style="display:flex;align-items:center;gap:12px">${head(a.n, 'acc-h')}<span class="t"><b>${a.n}${a.n === 'NovaRunner' ? ' <span class="pill z" style="height:18px">Playing as</span>' : ''}</b><span style="${a.gold ? 'color:var(--gold)' : ''}">${a.sub}</span></span></span><button class="btn sm ghost" data-a="dlg" data-v="signout" data-x="${a.n}">Sign out</button></div>`).join('')}
    <div style="padding:12px 18px 16px"><button class="btn" data-a="dlg" data-v="signin" data-x="add">${ic('plus', 15, 2.3)}Add account</button></div></div>
    <div class="sbox frost"><div class="sbox-h"><h3>Your sourclient.com account</h3><p>Linked to NovaRunner. Cosmetics, friends and playtime are saved to this account.</p></div><div style="padding:8px 18px 16px;display:flex;gap:8px"><button class="btn" data-a="${window.sour ? 'openurl' : 'toast'}" data-v="${window.sour ? 'https://sourclient.com/account' : 'Opens your account page'}">Account page ${ic('ext', 14)}</button></div></div>`;
  else if (sec === 'gold') main = gold() ? `<div class="sbox frost"><div class="sbox-h"><h3 style="color:var(--gold-hi);display:flex;gap:8px;align-items:center">${ic('crown', 18, 2)}Sour Gold, lifetime</h3><p>Your plan has no end date.</p></div>
      <div style="padding:10px 18px 16px">${perks()}</div><div style="padding:0 18px 16px;display:flex;gap:8px"><button class="btn" data-a="${window.sour ? 'openurl' : 'toast'}" data-v="${window.sour ? 'https://sourclient.com/account' : 'Opens your plan on sourclient.com'}">Manage plan ${ic('ext', 14)}</button></div></div>${codeBoxes()}`
    : `<div class="sbox frost"><div class="sbox-h"><h3>You're on the free plan</h3><p>Sour Gold adds the extras below. All game features are free.</p></div><div style="padding:10px 18px 16px">${perks()}</div><div style="padding:0 18px 16px;display:flex;gap:8px"><button class="btn gold" data-a="dlg" data-v="goldUpsell">${ic('crown', 15, 2)}Get Sour Gold</button></div></div>${codeBoxes()}`;
  else if (sec === 'appearance') { const lk = !gold(), GL = lk ? '<span class="pill g" style="margin-left:6px">Sour Gold</span>' : '';
    // The whole page is Sour Gold: free players see it, every control asks for Gold.
    const ACC = ['#087815', '#3FD7A0', '#9BE04A', '#33B9E0', '#7FA6FF', '#E0A63F', '#E05A8B'], own = !ACC.includes(String(S.accent).toUpperCase());
    main = `${lk ? `<div class="sbox frost lookgate"><span class="lg-t"><b>${ic('crown', 16, 2.1)}Make the launcher yours with Sour Gold</b><span>Custom backgrounds, glass and accent colours are part of Sour Gold.</span></span><button class="btn gold" data-a="dlg" data-v="goldUpsell">${ic('crown', 15, 2)}Get Sour Gold</button></div>` : ''}
    <div class="sbox frost ${lk ? 'locked' : ''}"><div class="sbox-h"><h3>Background${GL}</h3><p>Shown behind every page. Dimmed so text stays readable.</p></div>
      <div class="bgpick">${D.bgs.map((b) => `<button class="${S.bg === b.k ? 'on' : ''}" style="${b.k === 'night' ? 'background:radial-gradient(60% 70% at 70% 30%,#14391f,transparent 70%),#030504' : `background-image:url(a/bg/${b.k}.jpg)`}" data-a="bg" data-v="${b.k}"><span>${b.n}</span></button>`).join('')}</div>
      <div style="padding:0 18px 16px;display:flex;gap:8px;align-items:center"><button class="btn sm" data-a="${gold() ? 'toast' : 'dlg'}" data-v="${gold() ? 'Pick an image or a video' : 'goldUpsell'}">${gold() ? ic('upload', 14) : ic('lock', 14)}Use your own image or video</button></div></div>
    <div class="sbox frost ${lk ? 'locked' : ''}"><div class="sbox-h"><h3>Glass and light${GL}</h3><p>Changes apply straight away.</p></div>
      <div class="sliders">${[['frost', 'Glass darkness', 40, 100, '%'], ['fblur', 'Glass blur', 0, 60, 'px'], ['tint', 'Green tint', 0, 30, '%'], ['vig', 'Vignette', 0, 100, '%'], ['dim', 'Background dim', 0, 85, '%'], ['bgblur', 'Background blur', 0, 16, 'px']].map(([k, n, mn, mx, u]) => `<div class="slab"><label for="ap-${k}">${n}</label><output id="apo-${k}">${S[k]}${u}</output><input type="range" class="range" id="ap-${k}" min="${mn}" max="${mx}" value="${S[k]}" style="--p:${((S[k] - mn) / (mx - mn)) * 100}%" data-in="ap" data-k="${k}" data-u="${u}" ${lk ? 'disabled' : ''}></div>`).join('')}</div>
      <div style="padding:0 18px 16px"><button class="btn sm ghost" data-a="dlg" data-v="restore">${ic('reset', 14)}Restore defaults</button></div></div>
    <div class="sbox frost ${lk ? 'locked' : ''}"><div class="sbox-h"><h3>Accent colour${GL}</h3><p>Used for Play, selections, progress and the Sour Client mark.</p></div>
      <div style="padding:10px 18px 18px" class="swatches acc">${ACC.map((c) => `<button class="${String(S.accent).toUpperCase() === c ? 'on' : ''}" style="background:${c}" data-a="accent" data-v="${c}" title="${c}"></button>`).join('')}
        <span class="accsep"></span>
        ${lk ? `<button class="accown" data-a="accent" data-v="#087815" title="Pick any colour">${ic('plus', 16, 2.2)}</button>`
          : `<label class="accown ${own ? 'on' : ''}" title="Pick any colour" style="${own ? `background:${esc(S.accent)}` : ''}">${own ? '' : ic('plus', 16, 2.2)}<input type="color" value="${esc(own ? S.accent : '#2FC24A')}" data-in="accentc"></label>`}
        <span class="acclabel">${own ? `Your colour <b>${esc(String(S.accent).toUpperCase())}</b>` : 'Or pick any colour'}</span></div></div>`; }
  else if (sec === 'launcher') main = `<div class="sbox frost"><div class="sbox-h"><h3>Launcher</h3></div>
      ${tg('startup', 'Start with Windows', 'Open Sour Client when you sign in to Windows')}
      <div class="kv"><span class="t"><b>While you play</b><span>What the launcher does once the game opens</span></span><select class="sel-in" data-in="close">${['Keep open', 'Minimize launcher', 'Hide to system tray'].map((o) => `<option ${S.prefs.close === o ? 'selected' : ''}>${o}</option>`).join('')}</select></div>
      ${tg('autoupd', 'Update automatically', 'Install new launcher builds when Sour Client starts')}${tg('rpc', 'Discord status', 'Show your server and profile on Discord')}${railRow()}${discRows()}
      <div class="kv"><span class="t"><b>Version ${esc((window.LIVE_UPD || { ver: '1.1.13', next: '1.1.14', notes: ['Profile row along the bottom', 'Mods from Modrinth and CurseForge', 'Skins live inside Cosmetics'] }).ver)}</b><span>${S.hasUpdate ? esc((window.LIVE_UPD || { ver: '1.1.13', next: '1.1.14', notes: ['Profile row along the bottom', 'Mods from Modrinth and CurseForge', 'Skins live inside Cosmetics'] }).next) + ' is downloaded and ready' : 'You have the newest version'}</span></span><button class="btn sm" data-a="${S.hasUpdate ? 'dlg' : window.LIVE_UPD ? 'updcheck' : 'toast'}" data-v="${S.hasUpdate ? 'update' : 'Checked. You have the newest version'}">${S.hasUpdate ? 'Restart to update' : 'Check for updates'}</button></div>
      ${window.LIVE_CL && window.LIVE_CL.has() ? `<div class="kv"><span class="t"><b>Changelog</b><span>What changed in every version</span></span><button class="btn sm" data-a="changelog">${ic('list', 14)}Open</button></div>` : ''}</div>`;
  else if (sec === 'game') main = `<div class="sbox frost"><div class="sbox-h"><h3>Every profile</h3><p>Each profile can change memory and window size on its Settings tab.</p></div>
      <div class="kv" style="grid-template-columns:1fr"><div class="slab"><label for="dmem">Default memory for new profiles</label><output id="dmemo">4 GB</output><input id="dmem" type="range" class="range" min="2" max="12" value="4" style="--p:20%" data-in="dmem"></div></div>
      ${tg('multi', 'Run more than one game', 'Lets you open two profiles at once')}${tg('verify', 'Check files before launch', 'Checks game files before Minecraft starts')}${tg('repair', 'Repair broken files', 'Re-downloads files that fail the check')}${tg('console', 'Show the game log', 'Opens a live log window beside the game')}</div>
    <div class="sbox frost"><div class="sbox-h"><h3>Mods</h3><p>Updates mods from Modrinth and CurseForge, including ones you added yourself. Each profile can change this on its Mods tab.</p></div>
      <div class="kv"><span class="t"><b>Mod updates</b><span>${S.prefs.modUpd === 'auto' ? 'Installs updates for that profile’s version before you play' : S.prefs.modUpd === 'ask' ? 'Shows a list before you play so you can pick' : 'Only when you press Update'}</span></span><div class="seg" style="padding:2px">${[['auto', 'Automatic'], ['ask', 'Ask me'], ['off', 'Off']].map(([k, n]) => `<button class="${S.prefs.modUpd === k ? 'on' : ''}" style="padding:4px 10px" data-a="modupd" data-v="${k}">${n}</button>`).join('')}</div></div>
      ${tg('modFix', 'Fix broken mods', 'Re-downloads damaged files, removes duplicates, adds missing dependencies and disables a mod that crashed the game')}${tg('modBackup', 'Back up before changing a mod', 'Old files are kept in the profile’s Backups folder for 30 days')}</div>`;
  else if (sec === 'privacy') main = `<div class="sbox frost"><div class="sbox-h"><h3>Your public profile</h3><p>sourclient.com has a players page. You choose whether you are on it and what it shows.</p></div>
      ${[['on', 'Appear on the players page', 'Others can look you up by name'], ['playtime', 'Playtime', 'Hours you have played'], ['plan', 'Plan', 'Free or Sour Gold'], ['cosmetics', 'Cosmetics', 'What you own and wear'], ['joined', 'Join date', 'When you first played']].map(([k, n, h]) => `<div class="kv"><span class="t"><b>${n}</b><span>${h}</span></span><button class="tog ${S.pub[k] ? 'on' : ''}" data-a="pub" data-v="${k}"></button></div>`).join('')}</div>`;
  else if (sec === 'notifications') main = `<div class="sbox frost"><div class="sbox-h"><h3>Notifications</h3></div>${tg('nfReq', 'Friend requests', 'When someone adds you')}${tg('nfOnline', 'Friends come online', 'Only friends you have starred')}${tg('nfMsg', 'Messages', 'New chats while the launcher is open')}${tg('nfUpd', 'Updates', 'When a new version is ready')}${tg('nfSound', 'Sounds', 'Play a sound with each one')}</div>`;
  else main = `<div class="sbox frost"><div class="sbox-h"><h3>Sour Client ${esc((window.LIVE_UPD && window.LIVE_UPD.ver) || '1.1.13')}</h3><p>Launcher, 1.8.9 client and 1.21.11 client.</p></div>
      <div class="kv"><span class="t"><b>About Sour Client</b><span>Build, channel and the legal pages</span></span><button class="btn sm" data-a="dlg" data-v="about">${ic('info', 14)}About</button></div>
      <div class="kv"><span class="t"><b>Welcome tour</b><span>A short tour of the launcher</span></span><button class="btn sm" data-a="tour">${ic('play', 12)}Replay tour</button></div>
      <div class="kv"><span class="t"><b>Setup guide</b><span>Run sign-in, terms, public profile and imports again</span></span><button class="btn sm" data-a="ob">Open setup guide</button></div>
      <div class="kv"><span class="t"><b>Legal</b><span>Terms of Use, Privacy Policy and third party notices</span></span><span style="display:flex;gap:6px"><button class="btn sm ghost" data-a="toast" data-v="Opens Terms of Use">Terms</button><button class="btn sm ghost" data-a="toast" data-v="Opens Privacy Policy">Privacy</button><button class="btn sm ghost" data-a="toast" data-v="Opens third party notices">Third party</button></span></div></div>`;
  if (window.LIVE_SET && window.LIVE_SET[sec]) main = window.LIVE_SET[sec](main);
  return `<div data-key="pg-set" class="page ${once('pg-set', 'enter')}"><div class="phead" style="padding-top:18px"><h1>Settings</h1></div>
    <div class="set"><nav class="set-nav frost">${SETS.map(([k, n, i]) => `<button class="${sec === k ? 'on' : ''}" data-a="setsec" data-v="${k}">${ic(i, 17)}${n}${k === 'gold' && gold() ? '<span class="pill g" style="margin-left:auto;height:18px">' + (window.LIVE_SET ? window.LIVE_SET.goldPill() : 'Lifetime') + '</span>' : ''}</button>`).join('')}</nav>
      <div class="scroll" data-sk="set-${sec}" style="min-height:0"><div class="set-main ${once('set-' + sec, 'ob-anim')}">${main}</div></div></div></div>`;
}
/* Settings > Launcher: what the bottom bar shows. Same switch as the Profiles page's sort menu. */
const railRow = () => `<div class="kv"><span class="t"><b>Profiles on the bottom bar</b><span>${UIP.rail === 'pinned' ? 'Only the profiles you pin' : 'Your pinned profiles, then the ones you played last'}</span></span><div class="seg" style="padding:2px">${[['both', 'Pinned and recent'], ['pinned', 'Pinned only']].map(([k, n]) => `<button class="${UIP.rail === k ? 'on' : ''}" style="padding:4px 10px" data-a="prail" data-v="${k}">${n}</button>`).join('')}</div></div>`;
/* Settings > Launcher > Discover. id="set-discover" is where Discover's gear lands. */
const discRows = () => `<div class="kv ${UIP.dm === 'dropdown' ? 'dim' : ''}"><span class="t"><b>Adding mods in Discover</b><span>${UIP.dk === 'each' ? 'Discover shows mods for all your profiles, and you pick profiles when you add one' : 'Discover shows mods for your default profiles, and adds to all of them'}</span></span><div class="seg" style="padding:2px">${[['def', 'Default profiles'], ['each', 'Choose each time']].map(([k, n]) => `<button class="${(UIP.dk || 'def') === k ? 'on' : ''}" style="padding:4px 10px" data-a="dkset" data-v="${k}">${n}</button>`).join('')}</div></div>
  <div class="kv" id="set-discover"><span class="t"><b>Picking profiles in Discover</b><span>${UIP.dm === 'dropdown' ? 'One profile at a time, from a menu at the top' : 'A screen first, where you tick one or more profiles'}</span></span><div class="seg" style="padding:2px">${[['screen', 'Pick screen'], ['dropdown', 'Menu at the top']].map(([k, n]) => `<button class="${UIP.dm === k ? 'on' : ''}" style="padding:4px 10px" data-a="discmode" data-v="${k}">${n}</button>`).join('')}</div></div>
  <div class="kv ${UIP.dm === 'dropdown' ? 'dim' : ''}"><span class="t"><b>Ticked to start with</b><span>${{ play: 'The profile Play starts', last: 'The ones you picked last time', none: 'None' }[UIP.dt] || ''}</span></span><div class="seg" style="padding:2px">${[['play', 'Play’s profile'], ['last', 'Last pick'], ['none', 'None']].map(([k, n]) => `<button class="${UIP.dt === k ? 'on' : ''}" style="padding:4px 10px" data-a="disctdef" data-v="${k}">${n}</button>`).join('')}</div></div>`;
const PERKS = [['image', 'Upload your own cloak'], ['move', 'Arrange your home page'], ['monitor', 'Any background, or your own'], ['wand', 'Accent colours'], ['crown', 'Gold name in the launcher and in game'], ['spark', 'Gold-only cosmetics']];
const perks = () => `<div class="perks">${PERKS.map(([i, t]) => `<div>${ic(i, 16)}<span>${t}</span></div>`).join('')}</div>`;
const codeBoxes = () => codeBoxes2();

/* ------------------------------------------------------------------ menus */
function Menu() {
  const m = S.menu; if (!m) return '';
  const st = `left:${m.x}px;top:${m.y}px;${m.up ? 'transform-origin:bottom left;' : ''}${m.w ? 'width:' + m.w + 'px;' : ''}`;
  let h = '';
  if (m.type === 'account') h = `${D.accounts.map((a) => `<button class="macct" data-a="${a.n === ME().n ? 'closemenu' : 'switchacct'}" data-v="${a.n}">${head(a.n)}<span class="t">${(() => { const r = rankOf(a.n, a.gold, a.tier); return `<b style="color:${r.color}">${esc(a.n)}</b><span style="color:${r.sub}">${r.label}</span>`; })()}</span>${a.n === ME().n ? `<span style="color:var(--zest-txt)">${ic('check', 16, 2.4)}</span>` : ''}</button>`).join('')}
    <button class="mi" data-a="dlg" data-v="signin" data-x="add">${ic('plus', 17)}Add account</button><div class="msep"></div>
    <button class="mi" data-a="go" data-v="settings">${ic('gear', 17)}Settings</button><div class="msep"></div>
    <button class="mi red" data-a="dlg" data-v="signout" data-x="${esc(ME().n)}">${ic('logout', 17)}Sign out of ${esc(ME().n)}</button><button class="mi" data-a="${window.sour ? 'quit' : 'toast'}" data-v="Sour Client would close here">${ic('power', 17)}Quit Sour Client</button>`;
  else if (m.type === 'notifs' && window.LIVE_NT) { const nt = window.LIVE_NT(); h = `<div style="display:flex;justify-content:space-between;align-items:center;padding:8px 10px 6px"><b style="font-family:var(--display);font-size:15px">Notifications</b><span style="display:flex;gap:2px">${nt.items.length ? '<button class="btn sm ghost" data-a="ntclearnow">Clear all</button>' : ''}<button class="ibtn" style="width:32px;height:32px" data-a="go" data-v="settings:notifications" title="Notification settings">${ic('gear', 16)}</button></span></div>
    ${nt.items.length ? `<div style="max-height:420px;overflow-y:auto">${nt.items.map((n) => `<div class="notif" data-a="ntread" data-v="${esc(n.id)}" style="cursor:${n.link ? 'pointer' : 'default'}"><span class="dlg-ico${n.type === 'creator' ? ' gold' : ''}" style="width:34px;height:34px;border-radius:9px;flex-shrink:0">${ic(n.icon, 16)}</span><div class="t" style="flex:1;min-width:0"><b>${esc(n.title)}</b>${n.body ? `<span style="color:var(--mute)">${esc(n.body)}</span>` : ''}<span>${esc(n.ago)}</span></div><button class="nt-x" data-a="ntdel" data-v="${esc(n.id)}" title="Clear">${ic('x', 13)}</button></div>`).join('')}</div>` : `<div style="padding:22px 12px 26px;text-align:center;color:var(--faint);font-size:13px">${nt.error ? 'Notifications could not be loaded. Try again later.' : 'No notifications yet. Friend requests, creator news and announcements show here.'}</div>`}`; }
  else if (m.type === 'notifs') h = `<div style="display:flex;justify-content:space-between;align-items:center;padding:8px 10px 6px"><b style="font-family:var(--display);font-size:15px">Notifications</b><span style="display:flex;gap:2px"><button class="btn sm ghost" data-a="closemenu">Clear all</button><button class="ibtn" style="width:32px;height:32px" data-a="go" data-v="settings:notifications" title="Notification settings">${ic('gear', 16)}</button></span></div>
    <div class="notif">${head('mossy_rook')}<div class="t" style="flex:1"><b>mossy_rook wants to be friends</b><span>4 minutes ago</span><span style="display:flex;gap:6px;margin-top:6px"><button class="btn sm pri" data-a="toast" data-v="You and mossy_rook are friends">Accept</button><button class="btn sm ghost" data-a="closemenu">Ignore</button></span></div></div>
    <div class="notif"><span class="dlg-ico" style="width:34px;height:34px;border-radius:9px">${ic('download', 16)}</span><div class="t"><b>Sour Client 1.1.14 is ready</b><span>Restart when you are done playing</span></div></div>
    <div class="notif">${head('pixelfox')}<div class="t"><b>pixelfox: did the texture mixer work?</b><span>1 hour ago</span></div></div>
    <div class="notif"><span class="dlg-ico gold" style="width:34px;height:34px;border-radius:9px">${ic('spark', 16)}</span><div class="t"><b>Guardian Bear wings are in the store</b><span>Yesterday</span></div></div>`;
  else if (m.type === 'prof') { const p = prof(m.id); h = `<div style="padding:6px 10px 8px;display:flex;flex-direction:column;gap:3px"><b style="font-family:var(--display)">${esc(p.name)}</b>${ver(p)}</div>
    <button class="mi" data-a="playp" data-v="${p.id}">${ic('play', 16)}Play</button><button class="mi" data-a="open" data-v="${p.id}">${ic('right', 17)}Open</button><button class="mi" data-a="psettings" data-v="${p.id}">${ic('gear', 17)}Settings</button><button class="mi" data-a="pin" data-v="${p.id}">${ic('pin', 16)}${pinned(p.id) ? 'Unpin' : 'Pin to the bottom bar'}</button><div class="msep"></div>
    <button class="mi" data-a="dlg" data-v="rename" data-x="${p.id}">${ic('pencil', 17)}Rename<kbd>F2</kbd></button><button class="mi" data-a="dlg" data-v="changePic" data-x="${p.id}">${ic('image', 17)}Change picture</button>
    <button class="mi" data-a="${window.sour ? 'pdup' : 'toast'}" data-v="${window.sour ? p.id : 'Made a copy of ' + esc(p.name)}">${ic('copy', 17)}Duplicate</button><button class="mi" data-a="${window.sour ? 'pfolder' : 'toast'}" data-v="${window.sour ? p.id : 'Opens the ' + esc(p.name) + ' folder'}">${ic('folder', 17)}Open folder</button><button class="mi" data-a="${window.sour ? 'plogs' : 'toast'}" data-v="${window.sour ? p.id : 'Opens the ' + esc(p.name) + ' logs folder'}">${ic('note', 17)}Open logs folder</button>
    <button class="mi" data-a="${window.sour ? 'pexport' : 'toast'}" data-v="${window.sour ? p.id : 'Saved ' + esc(p.name) + '.zip to Downloads'}">${ic('upload', 17)}Export to share</button><div class="msep"></div>
    <button class="mi red" data-a="dlg" data-v="deleteProfile" data-x="${p.id}">${ic('trash', 17)}Delete<kbd>Del</kbd></button>`; }
  else if (m.type === 'allprof') h = `<div style="display:flex;justify-content:space-between;align-items:center;padding:6px 8px 10px"><b style="font-family:var(--display);font-size:15px">Pick a profile</b><button class="btn sm ghost" data-a="go" data-v="profiles">Manage ${ic('right', 14)}</button></div>
    <div class="apgrid">${[...PR().filter((p) => pinned(p.id)), ...PR().filter((p) => !pinned(p.id))].map((p) => `<div class="apwrap" data-flip="ap-${p.id}"><button class="pcard ${S.sel === p.id ? 'on' : ''}" style="width:100%" data-a="pick" data-v="${p.id}" data-ctx="prof" data-id="${p.id}">${im(pic(p, 1))}<span class="t"><b>${esc(p.name)}</b>${ver(p)}</span></button><button class="pinb ${pinned(p.id) ? 'on' : ''}" data-a="pin" data-v="${p.id}" title="${pinned(p.id) ? 'Unpin' : 'Pin to the bottom bar'}">${ic('pin', 14, 2.2)}</button></div>`).join('')}
      <button class="pcard" style="width:auto;justify-content:center;color:var(--mute)" data-a="dlg" data-v="newProfile">${ic('plus', 18, 2.3)}<b style="font-family:var(--display)">New profile</b></button></div>`;
  else if (m.type === 'discprof') h = `<div class="mhead">Install mods to</div><div class="dplist">${profSorted(PR()).map((p) => `<button class="mi dpi ${S.discP === p.id ? 'on' : ''}" data-a="discto" data-v="${p.id}">${im(pic(p, 1))}<span class="t"><b>${esc(p.name)}</b>${ver(p)}</span>${S.discP === p.id ? `<span style="margin-left:auto;color:var(--zest-txt)">${ic('check', 15, 2.4)}</span>` : ''}</button>`).join('')}</div>`;
  else if (m.type === 'proflay') { const chk = (on) => on ? `<span style="margin-left:auto;color:var(--zest-txt)">${ic('check', 15, 2.4)}</span>` : '';
    h = `<div class="mhead">Sort</div>${PSORT.map(([k, l]) => `<button class="mi" data-a="psort" data-v="${k}">${l}${chk(UIP.ps === k)}</button>`).join('')}<div class="msep"></div>
      <div class="mhead">Group</div>${PGROUP.map(([k, l]) => `<button class="mi" data-a="pgroup" data-v="${k}">${l}${chk(UIP.pg === k)}</button>`).join('')}<div class="msep"></div>
      <div class="mhead">Bottom bar</div>${[['both', 'Pinned, then recent'], ['pinned', 'Pinned only']].map(([k, l]) => `<button class="mi" data-a="prail" data-v="${k}">${l}${chk(UIP.rail === k)}</button>`).join('')}`; }
  else if (m.type === 'report') h = `<button class="mi" data-a="dlg" data-v="report">${ic('cape', 17)}Report a cape…</button><button class="mi" data-a="dlg" data-v="reportPick">${ic('chat', 17)}Report a chat…</button>`;
  else if (m.type === 'mod') { const r = pmods(prof(S.detail || 'g')).find((x) => x.n === m.id) || {}; h = `<button class="mi" data-a="modvers" data-v="${esc(m.id)}">${ic('layers', 17)}Versions…</button><button class="mi" data-a="modpin" data-v="${esc(m.id)}">${ic('pin', 16)}${r.pin ? 'Let it update again' : 'Keep this version'}</button>${!window.sour ? `<button class="mi" data-a="toast" data-v="Opens ${esc(m.id)} on modrinth.com">${ic('ext', 16)}View on Modrinth</button>` : r.site ? `<button class="mi" data-a="modview" data-v="${esc(m.id)}">${ic('search', 16)}View in Get mods</button>` : ''}<button class="mi" data-a="${window.sour ? 'modsfolder' : 'toast'}" data-v="Opens the mods folder">${ic('folder', 16)}Show the file</button><div class="msep"></div><button class="mi red" data-a="dlg" data-v="removeMod" data-x="${esc(m.id)}">${ic('trash', 16)}Remove</button>`; }
  else if (m.type === 'shotfolders') { const fs = shotFolders();
    h = `<div class="mhead" style="display:flex;justify-content:space-between;align-items:center">${UIP.sfm ? 'Your order' : 'Last picked first'}${UIP.sfm ? `<button class="btn sm ghost" data-a="shotfreset" style="height:24px;padding:0 8px">Sort by last picked</button>` : ''}</div>
      <div class="sflist">${fs.map((f) => `<div class="mi sfrow ${S.shotF === f ? 'on' : ''}" role="button" data-a="shotf" data-v="${esc(f)}" data-sf="${esc(f)}"><span class="sfgrip" ${tip('Drag to reorder')}>${ic('grip', 15)}</span><span class="sfn">${esc(f)}</span><kbd>${shotCount(f)}</kbd><span class="x" data-a="dlg" data-v="rmShotFolder" data-x="${esc(f)}" title="Take this folder off">${ic('x', 12, 2.4)}</span></div>`).join('')}</div>
      <div class="msep"></div><button class="mi" data-a="${window.sour ? 'shotaddfolder' : 'toast'}" data-v="Pick a folder to include">${ic('plus', 16, 2.2)}Add folder</button>`; }
  else if (m.type === 'morecats') h = D.types.filter((c) => (chipMore ? chipMore.includes(c.k) : !c.main)).map((c) => `<button class="mi" data-a="cat" data-v="${c.k}">${c.name}<kbd>${D.owned[c.k]}</kbd></button>`).join('');
  else if (m.type === 'shot') h = `<button class="mi" data-a="shotview" data-v="${m.id}">${ic('eye', 17)}View</button><button class="mi" data-a="shotsel" data-v="${m.id}">${ic('check', 17)}${S.shotSel && S.shotSel.includes(m.id) ? 'Unselect' : 'Select'}</button><button class="mi" data-a="${window.sour ? 'shotcopy' : 'toast'}" data-v="${window.sour ? m.id : 'Image copied'}">${ic('copy', 17)}Copy image</button><button class="mi" data-a="${window.sour ? 'shotreveal' : 'toast'}" data-v="${window.sour ? m.id : 'Opens the screenshots folder'}">${ic('folder', 17)}Show in folder</button><button class="mi" data-a="${window.sour ? 'shotopen' : 'toast'}" data-v="${window.sour ? m.id : 'Opens in your photo viewer'}">${ic('ext', 17)}Open in photo viewer</button><div class="msep"></div><button class="mi" data-a="${window.sour ? 'shotcopytrash' : 'toast'}" data-v="${window.sour ? m.id : 'Copied and moved to the Recycle Bin'}" ${tip('Copy & delete', 'Copies the image, then moves the file to the Recycle Bin')}>${ic('copy', 17)}Copy & delete</button><button class="mi red" data-a="dlg" data-v="deleteShot" data-x="${m.id}">${ic('trash', 17)}Delete</button>`;
  else if (m.type === 'frrow') {
    // right-click on a friend, chat or group in the friends list
    const id = String(m.id || ''), g = id.startsWith('g:') ? grp(id.slice(2)) : null, n = g ? '' : id.slice(2);
    const fr = !g && D.friends.some((f) => f.n === n), mute = isMuted(g ? 'g:' + g.id : 'n:' + n), x = (op) => `data-a="frx" data-v="${op}|${esc(id)}"`;
    h = `<button class="mi" ${x('open')}>${ic('chat', 16)}Open chat</button>${!g && window.LIVE_FR ? `<button class="mi" ${x('profile')}>${ic('ext', 16)}View profile</button>` : ''}<button class="mi" ${x('mute')}>${ic(mute ? 'bell' : 'belloff', 16)}${mute ? 'Unmute' : 'Mute'}</button><div class="msep"></div>`
      + (g ? `<button class="mi red" ${x('report')}>${ic('flag', 16)}Report someone…</button><button class="mi red" ${x('leave')}>${ic('logout', 16)}Leave group</button>${g.owner === ME().n ? `<button class="mi red" ${x('delete')}>${ic('trash', 16)}Delete group</button>` : ''}`
        : `${fr ? `<button class="mi" ${x('remove')}>${ic('x', 16)}Remove friend</button>` : `${frPending(n) ? '' : `<button class="mi" ${x('add')}>${ic('userplus', 16)}Add friend</button>`}<button class="mi" ${x('close')}>${ic('trash', 16)}Delete chat</button>`}<button class="mi red" ${x('block')}>${ic('lock', 16)}Block</button><button class="mi red" ${x('report')}>${ic('flag', 16)}Report chat…</button>`);
  }
  else if (m.type === 'skin') h = `<button class="mi" data-a="skinpick" data-v="${m.id}">${ic('check', 17)}Use this skin</button>${window.sour ? `<button class="mi" data-a="skinfolder">${ic('folder', 17)}Show in folder</button>` : `<button class="mi" data-a="toast" data-v="Skin file saved to Downloads">${ic('download', 17)}Download file</button>`}${window.sour && +m.id === 0 ? '' : `<div class="msep"></div><button class="mi red" data-a="dlg" data-v="deleteSkin" data-x="${m.id}">${ic('trash', 17)}Delete</button>`}`;
  return `<div class="menu ${once('menu-' + m.type + (m.id || ''), 'in')}" style="${st}" data-menu data-key="menu-${m.type}${m.id || ''}">${h}</div>`;
}

/* ------------------------------------------------------------------ dialogs */
function dlgFrame(body, foot, w = 460, extra = '') { return `<div class="scrim ${S.closing ? 'out' : once('scrim', 'in')}" data-a="dlgclose"></div><div class="dlg ${S.closing ? 'out' : once('dlg-' + S.dialog.type, 'in')}" data-key="dlg-${S.dialog.type}" style="width:${w}px" role="dialog" aria-modal="true">${extra}<button class="dlg-x" data-a="dlgclose" title="Close">${ic('x', 17)}</button><div class="dlg-b">${body}</div>${foot ? `<div class="dlg-f">${foot}</div>` : ''}</div>`; }
const B = (cls, label, a, v = '', x = '') => `<button class="btn ${cls}" data-a="${a}" ${v ? `data-v="${v}"` : ''} ${x ? `data-x="${x}"` : ''}>${label}</button>`;
const cancel = B('ghost', 'Cancel', 'dlgclose');
/* ------------------------------------------------------------------ mods
   Modrinth and CurseForge, with each mod's icon and real filters, plus mods that update and fix themselves.
   The example data is a Modrinth snapshot (mods.js). CurseForge needs an API key, so in the example data a mod
   marked cf is "also on CurseForge". */
const MODS = window.MODS || { '1.8.9': [], '1.21.11': [] };
const MOD_TOTAL = { '1.8.9': 723, '1.21.11': 18379 };   // Modrinth's hit counts for these filters when mods.js was taken
const mByName = (n) => (window.MODS_INST || []).find((m) => m.n === n) || MODS['1.8.9'].concat(MODS['1.21.11']).find((m) => m.n === n);
const modIco = (m, s = 40) => m && m.icon ? `<span class="mico img" style="width:${s}px;height:${s}px">${im(m.icon)}</span>`
  : `<span class="mico" style="width:${s}px;height:${s}px;background:${(m && m.c) || '#888'}22;color:${(m && m.c) || '#ccc'}">${((m && m.n) || '?')[0]}</span>`;
const fmtDate = (s) => { const d = new Date(s + 'T00:00:00'); const days = Math.round((TODAY - d) / 864e5); return days <= 0 ? 'Today' : days === 1 ? 'Yesterday' : days < 14 ? days + ' days ago' : days < 60 ? Math.round(days / 7) + ' weeks ago' : days < 700 ? Math.round(days / 30) + ' months ago' : Math.round(days / 365) + ' years ago'; };
const cleanLog = (l) => l.replace(/\*\*|`|__/g, '').replace(/https?:\/\/\S+/g, '').trim();
const envOf = (m) => (m.server === 'required' ? 'Game and server' : m.server === 'optional' ? 'Your game, servers optional' : 'Your game only');

/* each profile's installed mods: real versions, with an older one installed where an update is waiting */
const INST0 = {
  '1.8.9': [['SkyHanni', 1], ['NotEnoughUpdates', 0], ['SkyblockAddons', 1], ['Chatting', 0], ['VanillaHUD', 0], ['Hytils Reborn', 1], ['ReplayMod', 0]],
  '1.21.11': [['Zoomify', 1], ['AppleSkin', 0], ["Xaero's Minimap", 1], ['Chat Heads', 0], ['Continuity', 0]],
};
/* mods that come with Sour Client (registry 'bundled'): a switch is GLOBAL for every profile on that version,
   libraries follow whatever needs them and have no switch (Rust e31080b18) */
const BUND = {
  '1.21.11': [['Sodium'], ['Iris Shaders'], ['Lithium'], ['ImmediatelyFast'], ['FerriteCore'], ['Sodium Extra'], ['Dynamic FPS'], ['Mod Menu'],
    ['Entity Culling', 'tr7zze', 'a/mi/entityculling.webp', '1.9.4'], ['BadOptimizations', 'thosea', null, '2.3.1', true]],
};
const BUND_LIB = { '1.21.11': [['Fabric API'], ['Cloth Config API'], ['YetAnotherConfigLib', 'isxander', null, '3.8.1'], ['Fabric Language Kotlin', 'FabricMC', null, '1.13.7']] };
const bundRow = (ver, [n, a, icon, v, offByDefault]) => { const m = (MODS[ver] || []).find((x) => x.n === n);
  return { n, a: m ? m.a : a, m: m || { n, icon, c: '#7c8a80' }, v: m ? latest(m).v : v, off0: !!offByDefault }; };
const isBund = (p, n) => [...(BUND[p.ver] || []), ...(BUND_LIB[p.ver] || [])].some((b) => b[0] === n);
const bundOn = (ver, r) => { S.bund = S.bund || {}; const k = ver + ':' + r.n; return S.bund[k] != null ? S.bund[k] : !r.off0; };
function pmods(p) {
  if (window.LIVE_PM) return window.LIVE_PM(p);
  S.pm = S.pm || {};
  if (!S.pm[p.id]) S.pm[p.id] = (INST0[p.ver] || []).map(([n, old]) => { const m = mByName(n); return { n, v: m.versions[Math.min(old, m.versions.length - 1)].v, on: true, pin: false }; }).filter((x) => mByName(x.n));
  return S.pm[p.id];
}
const latest = (m) => m.versions[0];
const hasUpd = (r) => { const m = mByName(r.n); return m && !r.pin && r.v !== latest(m).v; };
const isInst = (p, n) => pmods(p).some((r) => r.n === n) || isBund(p, n);
const modAuto = (p) => (S.modAutoP && S.modAutoP[p.id] != null ? S.modAutoP[p.id] : S.prefs.modUpd);

function modsFilter(p) {
  const q = S.modQ.toLowerCase(), f = S.mb;
  const src = cfOut() ? 'mr' : f.src;
  let list = (MODS[p.ver] || []).filter((m) => (src !== 'cf' || m.cf) && (f.cat === 'all' || m.cats.includes(f.cat))
    && (f.env === 'any' || (f.env === 'client' ? m.server === 'unsupported' : m.server !== 'unsupported'))
    // The smart filter: by default only mods you can actually add. Each kind has its own switch.
    && (!f.hideClash || !m.clash) && (!f.hideInst || !discFits(m).every((id) => isInst(prof(id), m.n)))
    && (!f.hideBund || !discFits(m).every((id) => isBund(prof(id), m.n))) && (!f.hideNodl || !m.nodl)
    && (!f.hideSrv || m.client !== 'unsupported')
    && (!q || (m.n + ' ' + m.d + ' ' + m.a + ' ' + m.cats.join(' ')).toLowerCase().includes(q)));
  const by = { dl: (a, b) => b.dln - a.dln, fol: (a, b) => parseFloat(b.fol) * (/M/.test(b.fol) ? 1e6 : 1e3) - parseFloat(a.fol) * (/M/.test(a.fol) ? 1e6 : 1e3), upd: (a, b) => b.upd.localeCompare(a.upd), az: (a, b) => a.n.localeCompare(b.n) }[f.sort];
  return by ? list.slice().sort(by) : list;
}
const srcTags = (m) => (S.mb.src === 'cf' ? srcTag('cf') : srcTag('mr') + (m.cf && S.mb.src === 'all' && !cfOut() ? srcTag('cf') : ''));
function addBtn(p, m, big) {
  const st = S.inst[m.n], ids = discFits(m), have = ids.filter((id) => isInst(prof(id), m.n)), inst = ids.length > 0 && have.length === ids.length;
  if (ids.every((id) => isBund(prof(id), m.n))) return `<span class="pill" ${big ? 'style="height:38px;padding:0 14px;justify-content:center"' : ''}>${ic('lock', 12)}Comes with Sour Client</span>`;
  if (st === 'wait') return `<button class="btn ${big ? '' : 'sm'}" data-a="dlg" data-v="cfWait" data-x="${esc(m.n)}" ${tip('Waiting for the file', 'Click if the download doesn’t start')}><span class="spin" style="width:13px;height:13px;border-width:2px"></span>Waiting for the file</button>`;
  if (m.nodl && S.mb.src === 'cf' && !inst && st !== 'done') return `<button class="btn ${big ? '' : 'sm'}" data-a="dlg" data-v="cfManual" data-x="${esc(m.n)}" ${tip('Download on CurseForge', 'This mod can only be downloaded from the CurseForge website')}>${ic('ext', 14)}${big ? 'Download on CurseForge' : 'On CurseForge'}</button>`;
  // Installed: under the pointer it turns into Remove.
  if (inst || (st === 'done' && !have.length)) return `<button class="btn ${big ? '' : 'sm'} instrm" data-a="discrm" data-v="${esc(m.n)}" ${big ? 'style="height:38px"' : ''}><span class="ir-a">${ic('check', 12, 2.6)}Installed</span><span class="ir-b">${ic('trash', 13)}Remove</span></button>`;
  if (st === 'err') return `<button class="btn ${big ? '' : 'sm'} danger" data-a="modadd" data-v="${esc(m.n)}">${ic('reset', 14)}Try again</button>`;
  if (st && st !== 'done') { const pr = (S.instP || {})[m.n]; return `<span class="btn ${big ? '' : 'sm'}" style="pointer-events:none"><span class="spin" style="width:13px;height:13px;border-width:2px"></span>Adding${pr ? ' ' + pr.done + ' of ' + pr.total : ''}</span>`; }
  if (discEach() && ids.length > 1) return `<button class="btn ${big ? '' : 'sm'} ${m.clash ? '' : 'pri'}" data-a="discinto" data-v="${esc(m.n)}">${ic('download', 14)}${big ? 'Add to profiles…' : 'Add…'}</button>`;
  const left = ids.length - have.length;
  const label = have.length ? (big ? `Add to the other ${left}` : `Add to ${left} more`) : big ? 'Add to ' + (ids.length === 1 ? esc(prof(ids[0]).name) : ids.length + ' profiles') : 'Add';
  return `<button class="btn ${big ? '' : 'sm'} ${m.clash ? '' : 'pri'}" data-a="modadd" data-v="${esc(m.n)}">${ic('download', 14)}${label}</button>`;
}
// With several profiles ticked the counts would be one profile's catalogue, so none are shown.
const mbN = (c, loaded) => { if (S.page === 'discover' && discMulti()) return ''; const n = window.LIVE_MBCOUNT ? window.LIVE_MBCOUNT(c) : loaded; return n == null ? '' : n.toLocaleString(); };
/* Discover's target: the profile picked there, else the one Play starts. */
const discProf = () => (S.discP && D.profiles.find((x) => x.id === S.discP)) || D.profiles.find((x) => x.id === S.sel) || D.profiles[0] || null;
/* Discover's profiles. By default it opens on a screen where you tick one or more profiles; with more
   than one, the search runs for each version + loader and every mod says which of them it fits (live.js). Settings >
   Launcher can bring back the single "Install to" dropdown instead. */
const discMulti = () => S.page === 'discover' && UIP.dm !== 'dropdown' && (S.discPs || []).length > 1;
/* The first visit asks how to work. 'def' = default profiles (the pick screen, results
   filtered to them); 'each' = no pick first, results cover every profile, and Add asks which profiles (discInto). */
const discEach = () => S.page === 'discover' && UIP.dm !== 'dropdown' && (UIP.dk === 'each' || !discPicked().length);
// The default profiles picked before, minus deleted ones. None yet = Discover works like 'each': Add asks.
const discPicked = () => (UIP.dl || []).filter((id) => PR().some((p) => p.id === id));
const discTicked = () => (discMulti() ? S.discPs : [S.detail]).filter((id) => D.profiles.some((p) => p.id === id));
// The ticked profiles a mod fits. A search that did not say (the sample data) fits them all.
const discFits = (m) => { const t = discTicked(); return discMulti() && m.fits ? t.filter((id) => m.fits.includes(id)) : t; };
function discStart() {
  const ids = PR().map((p) => p.id);
  if (UIP.dt === 'none') return [];
  if (UIP.dt === 'last') { const l = (UIP.dl || []).filter((id) => ids.includes(id)); if (l.length) return l; }
  const t = discProf(); return t ? [t.id] : [];
}
function discEnter() {
  const t = discProf(); if (!t) return;
  S.inst = {};
  if (UIP.dm === 'dropdown') { S.discPs = [t.id]; discBrowse(); return; }
  if (UIP.dk !== 'each' && discPicked().length) { S.discPs = discPicked(); discBrowse(); return; }
  S.discPs = discAll(); discBrowse();
  if (UIP.dk === 'each' || UIP.da) return;
  // Asked on the first visit only: closed without a pick, the next question is on Add (discInto).
  UIP.da = 1; saveUIP();
  if (!UIP.dk) { S.dkSel = 'def'; openDlg('discMode'); return; }
  const start = discStart();
  S.discSel = start.length ? start : [t.id]; openDlg('discPick');
}
const discAll = () => profSorted(PR()).map((p) => p.id);
function discBrowse() {
  const id = S.discPs[0]; S.detail = id; S.discP = id; S.browse = true; S.modPick = null;
  setTimeout(() => { if (S.page === 'discover') { ACT.browse(); render(); } }, 0);
}
// A page's own settings: the gear opens Settings on the section that holds them.
const setGear = (to, title) => `<button class="ibtn pgear" data-a="setgo" data-v="${to}" title="${esc(title)}">${ic('gear', 18)}</button>`;
function Discover() {
  const p = discProf();
  if (!p) return `<div data-key="pg-discover" class="page ${once('pg-discover', 'enter')}"><div class="phead"><h1>Discover</h1></div><p class="pnone">Make a profile first, then pick mods for it here.</p></div>`;
  return `<div data-key="pg-discover" class="page disc ${once('pg-discover', 'enter')}">${S.browse ? ModBrowse(p, true) : ''}</div>`;
}
function ModBrowse(p, disc) {
  const all = MODS[p.ver] || [], list = mbBusy() ? [] : modsFilter(p), f = S.mb;
  // The counts are the WHOLE catalogue for this search, not the page loaded so far. live.js keeps S.mbTotal (this
  // search's total) and the per-category totals behind LIVE_MBCOUNT; the file-opened mock falls back to its fixed
  // totals.
  const tot = window.sour ? (S.mbTotal != null ? S.mbTotal : null) : (f.cat === 'all' && !S.modQ ? MOD_TOTAL[p.ver] : null);
  // The smart filter is on by default now, so the header keeps the catalogue's total and says how many of the loaded
  // ones it hid; only a filter the search itself cannot do (Runs on, Hide mods I have) falls back to the loaded count.
  const localF = f.hideInst || f.env !== 'any';
  const hdrN = tot != null && !localF ? tot : list.length;
  const hid = mbBusy() ? 0 : all.length - list.length;
  const tk = disc ? discTicked() : [p.id], kinds = [...new Set(tk.map((id) => prof(id).ver + ' ' + prof(id).loader))];
  const pick = S.modPick && all.find((m) => m.n === S.modPick);
  const cats0 = [...new Set(all.flatMap((m) => m.cats))].sort(), cats = window.LIVE_MBCATS ? window.LIVE_MBCATS(cats0) : cats0;
  const srcName = f.src === 'cf' ? 'CurseForge' : f.src === 'all' ? 'Modrinth and CurseForge' : 'Modrinth';
  const added = Object.keys(S.inst).filter((k) => S.inst[k] === 'done').length;
  const tgl = (k, label) => `<button class="bchk" data-a="mbflip" data-v="${k}"><span class="cbox ${f[k] ? 'on' : ''}">${f[k] ? ic('check', 13, 3) : ''}</span>${label}</button>`;
  const head = disc
    ? `<div class="dhead disc-h"><div class="t"><h1>Discover</h1><span style="font-size:12.5px;color:var(--faint)">Mods from Modrinth and CurseForge. Only ones made for ${kinds.map(esc).join(' or ')} are shown.</span></div><div style="flex:1"></div>
      ${added ? `<span class="pill z" style="height:30px;padding:0 12px">${ic('check', 12, 2.6)}${added} added${tk.length === 1 ? ' to ' + esc(p.name) : ''}</span>` : ''}
      ${UIP.dm === 'dropdown'
        ? `<span class="disc-to">Install to</span><button class="disc-pick ${S.menu && S.menu.type === 'discprof' ? 'open' : ''}" data-a="menu" data-v="discprof" title="Mods you add go into this profile">${im(pic(p, 1))}<span class="t"><b>${esc(p.name)}</b>${ver(p)}</span>${ic('down', 15, 2.2)}</button>`
        : discEach() ? `<button class="disc-pick disc-set" data-a="discmodeopen" title="Change how Discover works"><span class="t"><b>All profiles</b><span style="font-size:11.5px;color:var(--faint)">You choose when adding</span></span><span class="dps-chg">Change</span></button>`
        : `<button class="disc-pick disc-set" data-a="discchange" title="Pick other profiles"><span class="dps-pics">${tk.slice(0, 3).map((id) => im(pic(prof(id), 1))).join('')}</span><span class="t"><b>${tk.length === 1 ? esc(p.name) : tk.length + ' profiles'}</b>${tk.length === 1 ? ver(p) : ''}</span><span class="dps-chg">Change</span></button>`}
      ${tk.length === 1 ? `<button class="btn" data-a="${window.sour ? 'modfiles' : 'toast'}" data-v="Pick .jar files to add">${ic('upload', 15)}Add from a file</button>` : ''}${setGear('launcher:discover', 'Discover settings')}</div>`
    : `<div class="dhead"><button class="back" data-a="browseclose">${ic('left', 16, 2.2)}${esc(p.name)}</button>
      <div class="t"><h1>Get mods</h1><span style="display:flex;gap:8px;align-items:center">${ver(p)}<span style="font-size:12.5px;color:var(--faint)">Only mods made for ${p.ver} ${p.loader} are shown</span></span></div><div style="flex:1"></div>
      ${added ? `<span class="pill z" style="height:30px;padding:0 12px">${ic('check', 12, 2.6)}${added} added this time</span>` : ''}
      <button class="btn" data-a="${window.sour ? 'modfiles' : 'toast'}" data-v="Pick .jar files to add">${ic('upload', 15)}Add from a file</button>
      <button class="btn pri" data-a="browseclose">${ic('check', 15, 2.4)}Done</button></div>`;
  return `<div data-key="browse-${disc ? 'disc' : p.id}" class="browse ${disc ? 'disc-b' : ''} ${S.browseOut ? 'slideout' : disc ? '' : once('browse-' + p.id, 'slidein')}">
    ${head}
    <div class="bbody ${pick ? 'has-pick' : ''}">
      <aside class="bside frost"><div class="bside-in scroll" data-sk="bside">
        <div class="search">${ic('search', 16)}<input id="modq" class="field" data-in="modQ" placeholder="Search ${srcName}" value="${esc(S.modQ)}"></div>
        <div class="bsec">From</div>
        <div class="srcs">${[['mr', 'Modrinth'], ['cf', 'CurseForge'], ['all', 'Both']].map(([k, n]) => `<button class="${k} ${f.src === k ? 'on' : ''} ${k === 'cf' && cfOut() ? 'down' : ''}" data-a="mbset" data-v="src" data-x="${k}"><span class="smk">${k === 'all' ? srcMark('mr', 15) + srcMark('cf', 15) : srcMark(k, 18)}</span><span>${n}</span><small>${k === 'cf' && cfOut() ? (S.mbNet === 'cfbusy' ? 'Busy' : 'Not answering') : (window.MB_SRC && !(disc && tk.length > 1) && window.MB_SRC[k] != null ? Number(window.MB_SRC[k]).toLocaleString() : '')}</small></button>`).join('')}</div>
        <div class="bsec">Category</div>
        <div class="bcats"><button class="${f.cat === 'all' ? 'on' : ''}" data-a="mbset" data-v="cat" data-x="all">${ic('grid', 16)}<span>All</span><small>${mbN('all', all.length)}</small></button>
          ${cats.map((c) => `<button class="${f.cat === c ? 'on' : ''}" data-a="mbset" data-v="cat" data-x="${c}">${ic(MB_ICO[c] || 'puzzle', 16)}<span>${c}</span><small>${mbN(c, all.filter((m) => m.cats.includes(c)).length)}</small></button>`).join('')}</div>
        <div class="bsec">Runs on</div>
        <div class="seg fit">${[['any', 'Any'], ['client', 'Your game'], ['server', 'Needs server']].map(([k, n]) => `<button class="${f.env === k ? 'on' : ''}" data-a="mbset" data-v="env" data-x="${k}">${n}</button>`).join('')}</div>
        <div class="bsec">Show</div>
        ${tgl('hideBund', 'Hide mods Sour Client comes with')}${tgl('hideClash', 'Hide mods that clash with Sour Client')}${tgl('hideNodl', 'Hide mods only CurseForge’s site can download')}${tgl('hideSrv', 'Hide server-only mods')}${tgl('hideInst', 'Hide mods I have')}
        <div class="bnote">${ic('shield', 15)}<span>Mods that clash with Sour Client or your other mods show a warning before they’re added.</span></div>
      </div></aside>
      <section class="bres">
        <div class="bres-h"><b>${S.mbNet === 'loading' ? 'Searching ' + srcName : S.mbNet === 'offline' ? 'Offline' : hdrN === 1 ? '1 mod' : `${hdrN.toLocaleString()} mods`}${f.cat !== 'all' ? ' in ' + f.cat : ''}</b>${hid > 0 ? `<span class="bres-hid" ${tip('Hidden by the Show switches', 'Mods that can’t be added or are already installed. Turn a switch off to show them.')}>${hid} hidden</span>` : ''}<div style="flex:1"></div>
          <span style="font-size:12.5px;color:var(--faint)">Sort</span><div class="seg" style="padding:2px">${[['rel', 'Relevance'], ['dl', 'Downloads'], ['fol', 'Followers'], ['upd', 'Updated'], ['az', 'A to Z']].map(([k, n]) => `<button class="${f.sort === k ? 'on' : ''}" style="padding:4px 10px" data-a="mbset" data-v="sort" data-x="${k}">${n}</button>`).join('')}</div></div>
        ${cfOut() ? mbCfDown() : ''}<div class="scroll" data-sk="bres" style="flex:1"><div class="bgrid">${list.map((m) => { const r = pmods(p).find((x) => x.n === m.n);
          // A bundled mod's tag sits bottom-left, shaped like the category tags, not in the Add slot.
          const fits = discFits(m), bund = fits.every((id) => isBund(prof(id), m.n)), tags = `<span class="tags">${m.cats.slice(0, 2).map((c) => `<i>${c}</i>`).join('')}</span>`;
          // Several profiles ticked: which of them this mod fits.
          // It sits on the bottom row with the tags, so it lines up on every card instead of wrapping with the stats.
          const fitB = disc && tk.length > 1 ? `<span class="fitb ${fits.length === tk.length ? 'all' : ''}" ${tip('Fits ' + (fits.length === tk.length ? 'all of them' : fits.length + ' of ' + tk.length), fits.map((id) => prof(id).name).join(', '))}>${ic('layers', 12)}${fits.length === tk.length ? 'Fits all' : `Fits ${fits.length} of ${tk.length}`}</span>` : '';
          return `<div data-flip="mc-${esc(m.n)}" class="mcard frost ${S.modPick === m.n ? 'on' : ''}" role="button" tabindex="0" data-a="modpick" data-v="${esc(m.n)}">
            <div class="mc-top">${modIco(m, 48)}<span class="t"><b>${esc(m.n)}</b><span>by ${esc(m.a)}</span></span>${bund ? '' : addBtn(p, m)}</div>
            <p>${esc(m.d)}</p>
            ${S.inst[m.n] === 'err' ? `<div class="clash err">${ic('alert', 13)}The download didn’t finish</div>` : m.clash ? `<div class="clash">${ic('alert', 13)}${esc(m.clash)}</div>` : r && hasUpd(r) ? `<div class="clash" style="color:var(--zest-txt)">${ic('download', 13)}Update ready: ${esc(r.v)} to ${esc(latest(m).v)}</div>` : ''}
            <div class="mc-f"><span ${tip('Downloads')}>${ic('download', 13)}${m.dl}</span><span ${tip('Followers')}>${ic('star', 13)}${m.fol}</span><span ${tip('Last updated', m.upd)}>${ic('clock', 13)}${fmtDate(m.upd)}</span>${srcTags(m)}${bund || fitB ? '' : tags}</div>${bund || fitB ? `<div class="mc-b">${fitB}${bund ? `<span class="mc-bund">${ic('lock', 11, 2.2)}Comes with Sour Client</span>` : ''}${tags}</div>` : ''}</div>`; }).join('')
          || (mbBusy() ? mbState(S.mbNet, srcName) : '') || `<div class="bempty">${ic('search', 26)}<b>Nothing found</b><span>Try another word, clear a filter, or look in ${f.src === 'mr' ? 'CurseForge' : 'Modrinth'} too.</span><button class="btn sm" data-a="mbreset">Clear filters</button></div>`}</div>
          ${list.length && tot != null && (!window.sour || all.length < tot) ? `<div class="bmore"><span>Showing ${all.length.toLocaleString()} of ${tot.toLocaleString()}</span><button class="btn sm" data-a="${window.sour ? 'mbmore' : 'toast'}" data-v="Loads the next 20 from ${srcName}">${S.mbMore ? 'Loading…' : 'Load more'}</button></div>` : ''}</div>
      </section>
      ${pick ? ModPick(p, pick) : ''}
    </div></div>`;
}
const MB_ICO = { Performance: 'zap', Utility: 'sliders', Visual: 'eye', Social: 'chat', Management: 'layers', Library: 'puzzle', Adventure: 'spark', Minigame: 'play', Equipment: 'shield', Storage: 'folder', 'Game mechanics': 'gear', Maps: 'image', Food: 'spark', Mobs: 'users', Technology: 'code' };
function ModPick(p, m) {
  const tab = S.pickTab || 'about', v0 = latest(m), deps = v0.deps;
  let body = '';
  if (tab === 'about') body = `<p style="margin:0;color:#d6dcd7;font-size:13.5px;line-height:1.55">${esc(m.d)}</p>
    ${deps ? `<div class="bp-note">${ic('puzzle', 15)}<span>Needs ${deps} other ${deps === 1 ? 'mod' : 'mods'} to run. Sour Client adds ${deps === 1 ? 'it' : 'them'} with it.</span></div>` : ''}
    ${OPT_DEPS[m.n] ? `<div class="bp-note">${ic('plus', 15)}<span>Works even better with ${OPT_DEPS[m.n].map(esc).join(', ')}. It’s optional, so add it if you want it.</span></div>` : ''}
    <div class="kvs">${[['Downloads', m.dl], [S.mb.src === 'cf' ? 'Likes' : 'Followers', m.fol], ['Updated', fmtDate(m.upd)], ['Newest', esc(v0.v)], ['Runs on', S.mb.src === 'cf' ? '' : envOf(m)], ['From', srcTags(m)], ['Licence', S.mb.src === 'cf' ? '' : esc(m.lic || 'Unknown')]].filter(([a, b]) => b && b !== '0').map(([a, b]) => `<div><span>${a}</span><b>${b}</b></div>`).join('')}</div>
    <div class="chips">${m.cats.map((c) => `<span class="pill">${c}</span>`).join('')}</div>`;
  else if (tab === 'versions') body = `<div class="vlist">${m.versions.map((v, i) => `<div class="vrow"><span class="t"><b>${esc(v.v)}</b><span>${fmtDate(v.d)} · ${v.mb} MB${v.deps ? ' · needs ' + v.deps : ''}</span></span>${v.ch !== 'release' ? `<span class="pill" style="color:#e8b75a">${v.ch === 'beta' ? 'Beta' : 'Alpha'}</span>` : i === 0 ? '<span class="pill z">Newest</span>' : ''}
      <button class="btn sm ${i ? 'ghost' : ''}" data-a="modaddv" data-v="${esc(m.n)}" data-x="${esc(v.v)}">Add</button></div>`).join('')}</div>`;
  else body = `<div class="clog">${m.versions.slice(0, 4).map((v) => `<div><b>${esc(v.v)}</b><span>${fmtDate(v.d)}</span><ul>${(v.log.map(cleanLog).filter(Boolean).slice(0, 4).map((l) => `<li>${esc(l)}</li>`).join('')) || '<li>No notes for this version.</li>'}</ul></div>`).join('')}</div>`;
  return `<aside class="bpick frost ${once('pick-' + m.n, 'ob-anim')}"><div class="bp-h">${modIco(m, 56)}
      <span class="t"><b>${esc(m.n)}</b><span>by ${esc(m.a)}</span></span><button class="ibtn" data-a="modpick" data-v="" title="Close">${ic('x', 17)}</button></div>
    ${addBtn(p, m, true)}
    ${S.inst[m.n] === 'err' ? `<div class="clash err">${ic('alert', 13)}The download didn’t finish. Try again or pick another version.</div>` : ''}
    ${S.inst[m.n] === 'busy' && (S.instP || {})[m.n] ? (() => { const pr = S.instP[m.n]; return `<div class="iprog"><div class="track"><i style="width:${Math.round((pr.done - 0.5) / pr.total * 100)}%"></i></div><span>${pr.current === m.n ? 'Now adding ' + esc(m.n) + ' itself' : 'Getting ' + esc(pr.current) + ' first. ' + esc(m.n) + ' needs it'}</span></div>`; })() : ''}
    ${m.clash ? `<div class="clash">${ic('alert', 13)}${esc(m.clash)}</div>` : ''}
    <div class="tabs" style="align-self:stretch">${[['about', 'About'], ['versions', 'Versions'], ['log', 'Changelog']].map(([k, n]) => `<button style="flex:1;justify-content:center" class="${tab === k ? 'on' : ''}" data-a="picktab" data-v="${k}">${n}</button>`).join('')}</div>
    <div class="${once('pt-' + m.n + tab, 'ob-anim')}" style="display:flex;flex-direction:column;gap:12px">${body}</div>
    <button class="btn sm ghost" data-a="modpage" data-v="${esc(m.n)}">View on ${S.mb.src === 'cf' ? 'CurseForge' : 'Modrinth'} ${ic('ext', 13)}</button></aside>`;
}

/* --- the profile's Mods tab: installed list with updates, auto-update, auto-fix */
function ModsTab(p) {
  const net = (S.modNet || {})[p.id], rows = pmods(p), ups = net ? [] : rows.filter(hasUpd), auto = modAuto(p);
  // Mock page only: the live list comes from the launcher, and these leftover "Just added" rows outlived a Remove
  // there, drawn under the Comes with Sour Client header until the page was left.
  const extra = window.LIVE_PM ? [] : Object.keys(S.inst).filter((k) => S.inst[k] === 'done' && !rows.some((r) => r.n === k));
  const fixed = S.modFixed && S.modFixed[p.id];
  const bund = (BUND[p.ver] || []).map((b) => bundRow(p.ver, b)), libs = (BUND_LIB[p.ver] || []).map((b) => bundRow(p.ver, b));
  const row = (r) => { const m = mByName(r.n), up = !net && hasUpd(r);
    return `<div class="mrow ${r.on ? '' : 'off'}" data-ctx="mod" data-id="${esc(r.n)}">${modIco(m)}<span class="t"><b>${esc(r.n)}${r.pin ? ` <span class="pill" style="height:18px;margin-left:4px" ${tip('Kept on this version', 'Won’t update until you unpin it')}>${ic('pin', 11)}${esc(r.v)}</span>` : ''}</b><span>${esc(m.a)} · ${esc(r.v)}</span><small>${r.unknown ? 'Not found on Modrinth or CurseForge. It stays on the version you added.' : `${r.file ? '<span style="margin-right:6px">Added from a file, found on</span>' : ''}${srcTag(r.src || 'mr')}${m.cf && r.src !== 'cf' ? srcTag('cf') : ''}`}</small></span>
      ${up ? `<button class="btn sm upbtn" data-a="modup" data-v="${esc(r.n)}" ${tip('Update ' + r.n, r.v + ' to ' + latest(m).v)}>${ic('download', 13)}${esc(latest(m).v.length > 12 ? 'Update' : latest(m).v)}</button>` : ''}
      <button class="tog ${r.on ? 'on' : ''}" data-a="modon" data-v="${esc(r.n)}" title="Turn on or off"></button>
      <button class="ibtn" style="width:32px;height:32px" data-a="modmenu" data-v="${esc(r.n)}" title="More">${ic('dots', 17)}</button></div>`; };
  return `<div class="dbody ${once('db-' + p.id + 'mods', 'ob-anim')}">
    <section class="mlist frost"><div class="mlist-h"><b style="font-family:var(--display);font-size:15px">Installed</b><span class="pill">${rows.length + extra.length + (window.LIVE_PM ? 1 : 2) + bund.length + libs.length + ((S.hand || {})[p.id] || []).length}</span><div style="flex:1"></div>
      ${net === 'offline' ? `<span class="pill warn" ${tip("Can't check for updates", 'Modrinth and CurseForge are not responding')}>${ic('alert', 12)}Not checked</span>` : net === 'checking' ? `<span class="pill"><span class="spin" style="width:11px;height:11px;border-width:2px"></span>Checking</span>` : ups.length ? `<button class="btn sm pri" data-a="dlg" data-v="modUpdates" data-x="${p.id}">${ic('download', 14)}Update all ${ups.length}</button>` : `<span class="pill z">${ic('check', 12, 2.6)}All up to date</span>`}
      <button class="btn sm diag" data-a="moddiag" ${tip('Check for issues', 'Checks for damaged files, duplicates and missing mods')}>${ic('wand', 14)}Check for issues</button>
      <button class="btn sm ghost" data-a="modcheck" ${tip('Check again', 'Rescans the mods folder and checks Modrinth and CurseForge for updates')}>${ic('reset', 14)}</button>
      <button class="btn sm" data-a="modfiles">${ic('plus', 14, 2.3)}Add files</button></div>
      <div class="mstat"><span class="${auto === 'auto' ? 'ok' : ''}">${ic(auto === 'auto' ? 'zap' : 'clock', 14)}${auto === 'auto' ? 'Updates install automatically before you play' : auto === 'ask' ? 'You’re asked before mods update' : 'Mods only update when you press Update'}</span>
        <span style="margin-left:auto">${S.modAutoP && S.modAutoP[p.id] != null ? `<button class="btn sm ghost" style="height:26px" data-a="modautoclr" ${tip('Use Settings again', 'Uses the setting in Settings > Game > Mods')}>${ic('reset', 13)}Use Settings</button>` : `<span class="pill" ${tip('Same as Settings', 'Pick one to override it for this profile')}>Same as Settings</span>`}</span><div class="seg" style="padding:2px">${[['auto', 'Automatic'], ['ask', 'Ask me'], ['off', 'Off']].map(([k, n]) => `<button class="${auto === k ? 'on' : ''}" style="padding:3px 9px;font-size:12px" data-a="modautop" data-v="${k}">${n}</button>`).join('')}</div></div>
      ${net === 'offline' ? `<div class="bwarn mnet ${once('mnet-' + p.id, 'ob-anim')}">${ic('globe', 16)}<span class="t"><b>Can't reach Modrinth or CurseForge</b><span>Updates weren't checked. Your mods still work, and Play still starts ${esc(p.name)} with the ones it has.</span></span><button class="btn sm" data-a="modcheckretry">${ic('reset', 14)}Try again</button></div>` : ''}
      ${fixed ? `<div class="mfix ${once('mfix-' + p.id, 'ob-anim')}">${ic('wand', 16)}<span class="t"><b>Sour Client fixed ${fixed.length} things before ${esc(p.name)} started</b><span>${fixed.map((x) => esc(x[0])).join(' · ')}</span></span><button class="btn sm ghost" data-a="dlg" data-v="modFixed" data-x="${p.id}">Details</button></div>` : ''}
      <div class="scroll inst" data-sk="inst" style="flex:1">
        <div class="mrow">${modIco({ n: 'S', c: '#2FC24A', icon: markSrc() })}<span class="t"><b>Sour Client Core</b><span>Sour Client · ${esc(window.LIVE_CORE ? window.LIVE_CORE(p) : '1.1.13')}</span><small>Part of Sour Client, updates with the launcher</small></span><span class="pill">${ic('lock', 12)}Always on</span></div>
        ${rows.map(row).join('')}
        ${bund.length ? `<div class="bsec" style="padding:14px 16px 4px">Comes with Sour Client<span style="font-weight:400;color:var(--faint)"> · switches apply to all ${p.ver} profiles</span></div>
        ${bund.map((r) => { const on = bundOn(p.ver, r); return `<div class="mrow ${on ? '' : 'off'}">${modIco(r.m)}<span class="t"><b>${esc(r.n)}</b><span>${esc(r.a)}${r.v ? ' · ' + esc(r.v) : ''}</span><small>${on ? 'Updates with Sour Client' : 'Off in every ' + p.ver + ' profile'}</small></span><button class="tog ${on ? 'on' : ''}" data-a="bundon" data-v="${esc(r.n)}" ${tip(on ? 'Turn off' : 'Turn on', 'For all ' + p.ver + ' profiles')}></button></div>`; }).join('')}
        ${libs.length ? `<button class="mrow libs" data-a="libflip"><span class="mico" style="width:40px;height:40px;background:rgba(255,255,255,.05);color:var(--faint)">${ic('layers', 18)}</span><span class="t"><b>Libraries (${libs.length})</b><span>${S.libOpen ? 'Required by other mods. Added and removed with them.' : libs.map((r) => esc(r.n)).join(', ')}</span></span><span style="display:inline-flex;transition:transform .2s;${S.libOpen ? 'transform:rotate(180deg)' : ''}">${ic('down', 16)}</span></button>
        ${S.libOpen ? libs.map((r) => `<div class="mrow lib ${once('lib-' + r.n, 'ob-anim')}">${modIco(r.m, 32)}<span class="t"><b>${esc(r.n)}</b><span>${esc(r.a)}${r.v ? ' · ' + esc(r.v) : ''}</span></span></div>`).join('') : ''}` : ''}` : ''}
        ${extra.map((n) => { const m = mByName(n); return `<div class="mrow ${once('mi-' + n, 'ob-anim')}">${modIco(m)}<span class="t"><b>${esc(n)} <span class="pill new" style="height:18px;margin-left:4px">Just added</span></b><span>${esc(m ? m.a : '')} · ${esc(m ? latest(m).v : '')}</span><small>${srcTag('mr')}</small></span><button class="tog on"></button></div>`; }).join('')}
        ${window.LIVE_PM ? '' : `<div class="mrow">${modIco({ n: p.ver === '1.21.11' ? 'C' : 'O', c: '#b7322c' })}<span class="t"><b>${p.ver === '1.21.11' ? 'custom-hud-1.4.jar' : 'OptiFine HD U M5'}</b><span>Added from a file</span><small>Not found on Modrinth or CurseForge. It stays on the version you added.</small></span><button class="tog on" data-a="modtog"></button><button class="ibtn" style="width:32px;height:32px" data-a="dlg" data-v="removeMod" data-x="${p.ver === '1.21.11' ? 'custom-hud-1.4.jar' : 'OptiFine HD U M5'}" title="Remove">${ic('trash', 16)}</button></div>`}
        ${((S.hand || {})[p.id] || []).map(handRow).join('')}
        <div class="mdrop">Drop .jar files here to add them to ${esc(p.name)}</div>
      </div></section>
    <section class="mlist frost getmods"><div class="mlist-h"><b style="font-family:var(--display);font-size:15px">Get more mods</b></div>
      <div style="padding:16px;display:flex;flex-direction:column;gap:12px;flex:1;min-height:0">
        <button class="gm-cta" data-a="browse">${ic('search', 20)}<span class="t"><b>Browse Modrinth and CurseForge</b><span>${MOD_TOTAL[p.ver] != null ? MOD_TOTAL[p.ver].toLocaleString() + ' mods' : 'Mods'} made for ${p.ver} ${p.loader}</span></span>${ic('right', 18)}</button>
        <div class="bsec" style="padding:4px 0 0">Popular for ${p.ver}</div>
        <div class="scroll" style="flex:1;margin:0 -16px">${(MODS[p.ver] || []).filter((m) => !isInst(p, m.n) && !m.clash).slice(0, 6).map((m) => `<div class="mrow" style="cursor:pointer" data-a="browse" data-v="${esc(m.n)}">${modIco(m)}<span class="t"><b>${esc(m.n)}</b><span>${esc(m.d)}</span></span>${addBtn(p, m)}</div>`).join('')}</div>
      </div></section></div>`;
}

/* --- dialogs */
function modDialog(d) {
  const t = d.type;
  if (t === 'modUpdates') { const p = prof(d.x), ups = pmods(p).filter(hasUpd), skip = d.skip || {};
    return dlgFrame(`<div class="dlg-ico">${ic('download', 22)}</div><h2>${ups.length} ${ups.length === 1 ? 'update' : 'updates'} for ${esc(p.name)}</h2><p>Each update is checked against ${p.ver} ${p.loader} and your other mods first. Old files are kept in Backups.</p>
      ${d.atPlay ? `<div class="bp-note">${ic('clock', 15)}<span>${esc(p.name)} is starting with the mods it has now. The ones you tick go in next time you press Play.</span></div>` : ''}
      <div class="ulist">${ups.map((r) => { const m = mByName(r.n), v = latest(m), on = !skip[r.n]; return `<div class="urow"><button class="cbox ${on ? 'on' : ''}" data-a="modskip" data-v="${esc(r.n)}">${on ? ic('check', 14, 3) : ''}</button>${modIco(m, 36)}<span class="t"><b>${esc(r.n)}</b><span>${esc(r.v)} ${ic('right', 12)} ${esc(v.v)} · ${fmtDate(v.d)}</span>
        ${v.log.length ? `<small>${esc(cleanLog(v.log.filter((l) => cleanLog(l)).slice(-1)[0] || ''))}</small>` : ''}</span></div>`; }).join('')}</div>`,
      (d.atPlay ? B('ghost', 'Not now', 'dlgclose') : cancel) + `<button class="btn pri" data-a="modupall" ${ups.some((r) => !skip[r.n]) ? '' : 'disabled'}>${d.atPlay ? 'Update next time' : 'Update ' + ups.filter((r) => !skip[r.n]).length}</button>`, 540); }
  if (t === 'modVersions') { const p = prof(S.detail || 'g'), r = pmods(p).find((x) => x.n === d.x), m = mByName(d.x), sel = d.sel || r.v;
    return dlgFrame(`<div style="display:flex;gap:12px;align-items:center">${modIco(m, 46)}<div><h2>${esc(m.n)} versions</h2><p>Made for ${p.ver} ${p.loader}. You have ${esc(r.v)}.</p></div></div>
      ${r.pin ? `<div class="bp-note">${ic('pin', 15)}<span>Kept on ${esc(r.v)}. Untick Keep this version to get updates again.</span></div>` : ''}
      <div class="ulist">${m.versions.map((v) => `<button class="urow pick ${sel === v.v ? 'on' : ''}" data-a="modvsel" data-v="${esc(v.v)}"><span class="radio"></span><span class="t"><b>${esc(v.v)}${v.v === r.v ? ' <span class="pill z" style="height:18px">You have this</span>' : ''}</b><span>${fmtDate(v.d)}${v.ch !== 'release' ? ' · ' + (v.ch === 'beta' ? 'Beta' : 'Alpha') : ''}</span></span></button>`).join('')}</div>
      <button class="checkrow" style="background:none;box-shadow:none;padding:2px" data-a="modpinx"><span class="cbox ${d.pin ?? r.pin ? 'on' : ''}">${d.pin ?? r.pin ? ic('check', 14, 3) : ''}</span><span class="t"><b>Keep this version</b><span>Updates skip ${esc(m.n)} until you change this</span></span></button>`,
      cancel + `<button class="btn pri" data-a="modvset" ${sel === r.v && (d.pin ?? r.pin) === r.pin ? 'disabled' : ''}>${sel === r.v ? 'Save' : 'Switch to ' + esc(sel.length > 14 ? 'this version' : sel)}</button>`, 500); }
  if (t === 'cfManual') { const p = prof(S.detail || 'g'), m = mByName(d.x);
    return dlgFrame(`<div style="display:flex;gap:12px;align-items:center">${modIco(m, 46)}<div><h2>Get ${esc(m.n)} from CurseForge</h2><p>by ${esc(m.a)}</p></div></div>
      <p>This mod can only be downloaded from the CurseForge website. Press Download on the page that opens, and it will be added to ${esc(p.name)} once it’s in your Downloads folder.</p>
      <div class="bp-note">${ic('shield', 15)}<span>The file is checked against CurseForge before it’s added.</span></div>`,
      cancel + B('pri', ic('ext', 15) + 'Open CurseForge', 'cfopen', m.n), 480); }
  if (t === 'cfWait' && d.bad) { const p = prof(S.detail || 'g'), m = mByName(d.x);
    return dlgFrame(`<div style="display:flex;gap:12px;align-items:center">${modIco(m, 46)}<div><h2>That file doesn't match</h2><p>Sour Client found <b>${esc(cfFile(m))}</b>, but it is different from CurseForge's copy of ${esc(m.n)}.</p></div></div>
      <div class="bp-note warn">${ic('alert', 15)}<span>It may still be downloading. Wait for it to finish and try again. If it still doesn’t match, download it again.</span></div>
      <p>Nothing was added to ${esc(p.name)}, and the file stays where it is.</p>`,
      B('ghost', 'Stop waiting', 'cfstop', esc(m.n)) + B('', ic('folder', 15) + 'Pick another file', 'cfpick', esc(m.n)) + B('pri', ic('reset', 15) + 'Try again', 'cfretry', esc(m.n)), 500); }
  if (t === 'cfWait') { const p = prof(S.detail || 'g'), m = mByName(d.x);
    return dlgFrame(`<div style="display:flex;gap:12px;align-items:center">${modIco(m, 46)}<div><h2>Still waiting for ${esc(m.n)}</h2><p>Sour Client is watching your Downloads folder for <b>${esc(cfFile(m))}</b>.</p></div></div>
      <p>If the page asked you to pick a version, or your browser saves files somewhere else, the file may have gone to another folder. Pick it yourself and Sour Client checks it against CurseForge's copy before adding it to ${esc(p.name)}.</p>`,
      B('ghost', 'Stop waiting', 'cfstop', esc(m.n)) + B('', ic('ext', 15) + 'Open the page again', 'cfopen', esc(m.n)) + B('pri', ic('folder', 15) + 'Pick the file', 'cfpick', esc(m.n)), 500); }
  if (t === 'modFixed') { const p = prof(d.x), fx = (S.modFixed && S.modFixed[p.id]) || [];
    return dlgFrame(`<div class="dlg-ico">${ic('wand', 22)}</div><h2>Fixed before ${esc(p.name)} started</h2><p>These mods had problems and were fixed when you pressed Play. Replaced files are in Backups.</p>
      <div class="ulist">${fx.map(([h, s, i, u]) => `<div class="urow">${ic(i, 18)}<span class="t"><b>${esc(h)}</b><span>${esc(s)}</span>${u === false ? '<small>Use Versions… to go back</small>' : ''}</span></div>`).join('')}</div>`,
      B('ghost', ic('folder', 15) + 'Open Backups', 'toast', 'Opens ' + p.name + '\\mods-backups') + B('', fx.some((x) => x[3] === false) ? 'Undo the rest' : 'Undo all', 'modfixundo', p.id) + B('pri', 'Got it', 'dlgclose'), 540); }
  return null;
}
/* The mod browser's filters. The four hide switches are the smart filter: on by default, so the list
   is the mods you can actually add. */
const MB_DEF = { src: 'all', cat: 'all', sort: 'rel', env: 'any', hideClash: true, hideInst: false, hideBund: true, hideNodl: true, hideSrv: true };
const MOD_ACT = {
  mbset: (v, el) => { S.mb[v] = el.dataset.x; },
  mbflip: (v) => { S.mb[v] = !S.mb[v]; },
  mbreset: () => { S.mb = Object.assign({}, MB_DEF); S.modQ = ''; },
  picktab: (v) => { S.pickTab = v; },
  modpick: (v) => { S.modPick = v || null; S.pickTab = 'about'; },
  modadd: (v, el, e) => { if (e) e.stopPropagation(); const p = prof(S.detail), m = mByName(v), n = latest(m).deps;
    S.inst[v] = 'busy'; if (DEP_NAMES[v]) return addWithDeps(p, v); setTimeout(() => { S.inst[v] = 'done'; pmods(p).push({ n: v, v: latest(m).v, on: true, pin: false }); toast(n ? `Added ${v} and ${n} ${n === 1 ? 'mod' : 'mods'} it needs` : v + ' added to ' + p.name); render(); }, 900); },
  modaddv: (v, el, e) => { MOD_ACT.modadd(v, el, e); toast('Adding ' + v + ' ' + el.dataset.x); },
  modon: (v) => { const r = pmods(prof(S.detail)).find((x) => x.n === v); r.on = !r.on; },
  modup: (v) => { const p = prof(S.detail), r = pmods(p).find((x) => x.n === v), m = mByName(v); const old = r.v; r.v = latest(m).v; toast(`${v} updated: ${old} to ${r.v}`); },
  modskip: (v) => { const d = S.dialog; d.skip = d.skip || {}; d.skip[v] = !d.skip[v]; },
  modupall: () => { const d = S.dialog, p = prof(d.x), ups = pmods(p).filter(hasUpd).filter((r) => !(d.skip || {})[r.n]);
    if (d.atPlay) { closeDlg(() => toast(`${ups.length} ${ups.length === 1 ? 'mod updates' : 'mods update'} next time you play ${p.name}`)); return false; }
    closeDlg(() => { ups.forEach((r) => { r.v = latest(mByName(r.n)).v; }); toast(`Updated ${ups.length} ${ups.length === 1 ? 'mod' : 'mods'}. Old files are in Backups`); }); return false; },
  modcheck: () => { const p = prof(S.detail), n = pmods(p).filter(hasUpd).length; toast(n ? `Checked ${pmods(p).length} mods: ${n} ${n === 1 ? 'update' : 'updates'} ready` : `Checked ${pmods(p).length} mods: all up to date`); },
  modupd: (v) => { S.prefs.modUpd = v; },
  modautop: (v) => { S.modAutoP = S.modAutoP || {}; S.modAutoP[S.detail] = v; },
  modmenu: (v, el) => { const r = rel(el); openMenu('mod', r.x + r.w - 230, r.y + r.h + 4, { id: v, w: 230, fy: r.y - 4 }); },
  modvers: (v) => { openDlg('modVersions', { x: v }); },
  modvsel: (v) => { S.dialog.sel = v; },
  modpinx: () => { const d = S.dialog, r = pmods(prof(S.detail)).find((x) => x.n === d.x); d.pin = !(d.pin ?? r.pin); },
  modvset: () => { const d = S.dialog, r = pmods(prof(S.detail)).find((x) => x.n === d.x); const sel = d.sel || r.v, old = r.v;
    closeDlg(() => { r.v = sel; if (d.pin != null) r.pin = d.pin; toast(sel !== old ? `${d.x} is now ${sel}. ${old} is in Backups` : (r.pin ? d.x + ' stays on ' + r.v : d.x + ' updates again')); }); return false; },
  modpin: (v) => { S.menu = null; const r = pmods(prof(S.detail)).find((x) => x.n === v); r.pin = !r.pin; toast(r.pin ? v + ' stays on ' + r.v : v + ' updates again'); },
  modfixdemo: () => { go('profiles'); S.detail = 'g'; S.dTab = 'mods'; S.modFixed = S.modFixed || {};
    S.modFixed.g = [['SkyHanni was damaged', 'The file was damaged, so 6.0.0 was downloaded again', 'download', null], ['NotEnoughUpdates was in twice', 'Kept 2.6.0 and moved the older 2.4.0 to Backups', 'layers'], ['Skytils was turned off', 'It crashed the game last time. Version 1.10.2 is newer, so it was updated', 'wand', false]]; },
  bundon: (v) => { const p = prof(S.detail), r = bundRow(p.ver, BUND[p.ver].find((b) => b[0] === v)), on = !bundOn(p.ver, r); S.bund[p.ver + ':' + v] = on; toast(`${v} turned ${on ? 'on' : 'off'} for all ${p.ver} profiles`); },
  libflip: () => { S.libOpen = !S.libOpen; },
  cfopen: (v) => { closeDlg(() => { const p = prof(S.detail); S.inst[v] = 'wait'; toast('Opened ' + v + ' on curseforge.com'); setTimeout(() => { if (S.inst[v] !== 'wait' || S.cfHold) return; S.inst[v] = 'done'; pmods(p).push({ n: v, v: latest(mByName(v)).v, on: true, pin: false }); toast(`Found ${v} in Downloads and added it to ${p.name}`); render(); }, 2600); }); return false; },
  modfixundo: (v) => { closeDlg(() => { delete S.modFixed[v]; toast('Put back how it was'); }); return false; },
};
function modsWire() {
  ["Xaero's Minimap (Fair-Play)", 'LambDynamicLights'].forEach((n) => { const m = mByName(n); if (m) m.nodl = true; });
  S.mb = Object.assign({}, MB_DEF);
  S.prefs.modUpd = 'auto'; S.prefs.modFix = true; S.prefs.modBackup = true;
}


/* --- mods page network and progress states */
/* S.mbNet: null | 'loading' (mods.search in flight) | 'offline' (neither source answers) | 'cfdown' (the
   backend proxy answered 503 proxy_not_configured / busy, or 429: show Modrinth only) */
const mbBusy = () => S.mbNet === 'loading' || S.mbNet === 'offline';
function mbState(net, srcName) {
  if (net === 'loading') return Array.from({ length: 6 }, () => `<div class="mcard frost mskel"><div class="mc-top"><span class="skel" style="width:48px;height:48px;border-radius:10px"></span><span class="t" style="gap:6px"><i class="skel" style="width:60%"></i><i class="skel" style="width:35%"></i></span></div><i class="skel" style="width:95%"></i><i class="skel" style="width:70%"></i><i class="skel" style="width:45%;margin-top:6px"></i></div>`).join('');
  return `<div class="bempty bnet">${ic('globe', 26)}<b>Can't reach Modrinth or CurseForge</b><span>Check your internet connection. Your installed mods will still load.</span><button class="btn sm" data-a="mbretry">${ic('reset', 14)}Try again</button></div>`;
}
function cfOut() { return S.mbNet === 'cfdown' || S.mbNet === 'cfbusy'; }
const mbCfDown = () => `<div class="bwarn ${once('bwarn', 'ob-anim')}">${ic('alert', 16)}<span class="t">${S.mbNet === 'cfbusy' ? '<b>CurseForge is busy right now</b><span>Showing Modrinth results only. CurseForge will be retried in a minute.</span>' : '<b>CurseForge isn\'t answering right now</b><span>Showing Modrinth results only. CurseForge will be retried in a minute.</span>'}</span><button class="btn sm" data-a="mbretry">${ic('reset', 14)}Try again</button></div>`;
const OPT_DEPS = { "Xaero's Minimap": ["Xaero's World Map"], "Xaero's Minimap (Fair-Play)": ["Xaero's World Map (Fair-Play)"] };
const cfFile = (m) => `${m.slug || m.n.toLowerCase().replace(/[^a-z0-9]+/g, '-')}-${latest(m).v}.jar`;
/* mods.progress {op:'install', profileId, done, total, current}: one step per jar, required mods first */
const DEP_NAMES = { 'Shulker Box Tooltip': ['Cloth Config API'], 'Mod Menu': ['Text Placeholder API'] };
function addWithDeps(p, v) { const steps = [...DEP_NAMES[v], v]; S.instP = S.instP || {};
  steps.forEach((cur, i) => setTimeout(() => { if (S.instHold && i > 0) return; S.instP[v] = { done: i + 1, total: steps.length, current: cur }; render(); }, i * 900));
  if (S.instHold) return; setTimeout(() => { delete S.instP[v]; S.inst[v] = 'done'; pmods(p).push({ n: v, v: latest(mByName(v)).v, on: true, pin: false }); toast(`Added ${v} and ${steps.length - 1} ${steps.length === 2 ? 'mod' : 'mods'} it needs`); render(); }, steps.length * 900); }
const HAND = { '1.8.9': ['CrashPatch', 'my-keystrokes.jar'], '1.21.11': ['Mouse Tweaks', 'my-waypoints.jar'] };
const handRow = (n) => `<div class="mrow ${once('hand-' + n, 'ob-anim')}">${modIco({ n: n[0].toUpperCase(), c: '#56606a' })}<span class="t"><b>${esc(n)} <span class="pill new" style="height:18px;margin-left:4px">Just added</span></b><span>Added from a file</span><small>Not found on Modrinth or CurseForge. It stays on the version you added.</small></span><button class="tog on" data-a="modtog"></button><button class="ibtn" style="width:32px;height:32px" data-a="dlg" data-v="removeMod" data-x="${esc(n)}" title="Remove">${ic('trash', 16)}</button></div>`;
const MOD_ACT2 = {
  mbretry: () => { S.mbNet = 'loading'; setTimeout(() => { S.mbNet = null; render(); }, 1100); },
  modautoclr: () => { if (S.modAutoP) delete S.modAutoP[S.detail]; toast('Using the default from Settings'); },
  moddiag: () => { const p = prof(S.detail), n = pmods(p).length + 2; toast(`Checked ${n} mods in ${p.name}: nothing needs fixing`); },
  modfiles: () => { const p = prof(S.detail), [known, unknown] = HAND[p.ver] || HAND['1.8.9'], m = mByName(known);
    S.hand = S.hand || {}; S.hand[p.id] = S.hand[p.id] || [];
    if (m && !pmods(p).some((r) => r.n === known)) pmods(p).push({ n: known, v: latest(m).v, on: true, pin: false, file: true });
    if (!S.hand[p.id].includes(unknown)) S.hand[p.id].push(unknown);
    toast(`Added 2 files. ${known} was found on Modrinth, so it updates like the rest`); },
  cfretry: (v) => { closeDlg(() => { const p = prof(S.detail); S.cfHold = false; S.inst[v] = 'done'; if (!pmods(p).some((r) => r.n === v)) pmods(p).push({ n: v, v: latest(mByName(v)).v, on: true, pin: false }); toast(`It matches now. ${v} is in ${p.name}`); }); return false; },
  modcheckretry: () => { const p = prof(S.detail); S.modNet = S.modNet || {}; S.modNet[p.id] = 'checking'; setTimeout(() => { delete S.modNet[p.id]; MOD_ACT.modcheck(); render(); }, 1100); },
  cfstop: (v) => { closeDlg(() => { delete S.inst[v]; toast('Stopped watching Downloads for ' + v); }); return false; },
  cfpick: (v) => { closeDlg(() => { const p = prof(S.detail); S.inst[v] = 'done'; if (!pmods(p).some((r) => r.n === v)) pmods(p).push({ n: v, v: latest(mByName(v)).v, on: true, pin: false }); toast(`Checked the file against CurseForge's copy and added ${v} to ${p.name}`); }); return false; },
  modfixdemo2: () => { go('profiles'); S.detail = 'modern'; S.dTab = 'mods'; S.modFixed = S.modFixed || {};
    const c = pmods(prof('modern')).find((r) => r.n === 'Continuity'); if (c) c.on = false;
    S.modFixed.modern = [['Fabric Language Kotlin was missing', 'Zoomify needs it, so it was added', 'puzzle'], ['minihud-forge-1.20.1.jar was turned off', 'It was made for Forge on 1.20.1, and Modern runs Fabric on 1.21.11', 'alert'], ['Continuity was turned off', 'It crashed the game last time and has no newer version yet. Turn it back on when it updates', 'wand']]; },
  askatplay: () => { go('home'); RUNNING().forEach(stopRun); S.modAutoP = S.modAutoP || {}; S.modAutoP.g = 'ask'; S.sel = 'g'; startLaunch('g', true); setTimeout(() => { openDlg('modUpdates', { x: 'g', atPlay: true }); render(); }, 700); },
};

/* ------------------------------------------------------------------ friend groups and the report-chat picker,
   Gold welcome / ended, Gold length, About, Home stories and the Gold ad, splash tips, creator codes, and the
   Locker's empty and error states. */
Object.assign(S, { grps: null, chatGroup: null, grpPick: [], grpName: '', grpAdd: null, frReqs: ['Finn'], story: 0, storyN: 0, tipI: 0, ccIn: '', ccode: { st: null, err: '' }, cosState: 'ok' });
S.wsize.gold = 'w';
S.grps = [{ id: 'bw', n: 'BW Squad', owner: 'pixelfox', m: ['pixelfox', 'bedrock_bob', 'NovaRunner'], unread: 2,
  log: [['sys', 'pixelfox created the group'], ['pixelfox', 'bw tonight?', '20:41'], ['bedrock_bob', 'ye after dinner', '20:44'], ['bedrock_bob', 'someone bring a pickaxe this time', '20:44'], ['me', 'i always bring one', '20:46'], ['pixelfox', 'party at 9', '20:51'], ['pixelfox', 'NovaRunner you in?', '20:52']] }];
const grp = (id) => S.grps.find((g) => g.id === id);
/* Rename a group: null = the name can be used; '' = nothing to say (blank or unchanged); else why not. */
function grpRenameErr(g, n) {
  if (!g || !n || n === g.n) return '';
  if (S.grps.some((o) => o !== g && o.n.toLowerCase() === n.toLowerCase())) return 'You already have a group called ' + n;
  return null;
}
function grpRenameCheck() {
  const inp = document.getElementById('grpren'), ok = document.getElementById('grprenok'), msg = document.getElementById('grprenmsg');
  if (!inp || !ok || !S.dialog) return;
  const why = grpRenameErr(grp(S.dialog.x), inp.value.trim());
  ok.disabled = why !== null;
  if (msg) { msg.textContent = why || 'Everyone in the group sees the new name.'; msg.style.color = why ? 'var(--red, #f87171)' : ''; }
}
const fmtDay = (d) => `${d.getDate()} ${MONTHS[d.getMonth()]} ${d.getFullYear()}`;

/* --- Home: the three stories rotate inside the news widget; free accounts get the Gold ad widget */
const STORIES = [
  { tab: 'What’s new', tag: 'Build 1.1.13', title: '1.1.13 is out', line: 'Texture Mixer, plain-word ping errors and modern head items on 1.8.9.', btn: 'Read notes', link: 'sourclient.com/changelog' },
  { tab: 'Cape drops', tag: 'Cosmetics', title: 'Cape drops', line: 'Fresh cloaks land in the store.', btn: 'Browse the store', link: 'the store' },
  { tab: 'Discord', tag: 'Community', title: 'Join the Discord', line: 'Squads, drops and live support.', btn: 'Open Discord', link: 'the Sour Client Discord' },
];
const GOLD_AD = { tag: 'Sour Gold', title: 'Your cloak. Your colours.', line: 'Wear any image as your cloak, show a gold name in every lobby and theme the whole client. No ads.', btn: 'Get Sour Gold' };
function storiesBody(sz) {
  const i = S.story % STORIES.length, s = STORIES[i];
  return `<div class="stories"><div class="st-tabs">${STORIES.map((x, k) => `<button class="${k === i ? 'on' : ''}" data-a="story" data-v="${k}">${esc(x.tab)}${k === i ? `<i class="st-prog" data-key="stp-${S.storyN}"></i>` : ''}</button>`).join('')}</div>
    <div class="st-body ${once('stb-' + S.storyN, 'ob-anim')}" data-key="stb-${S.storyN}"><div class="st-txt"><b>${esc(s.title)}</b><span class="st-line">${esc(s.line)}</span>
      ${(sz === 't' || sz === 'w') && i === 0 && D.news.length ? `<ul class="st-list ${sz === 'w' ? 'wide' : ''}">${D.news.map((n) => `<li>${n}</li>`).join('')}</ul>` : ''}
      </div><button class="btn sm st-btn" data-a="openurl" data-v="${esc(s.link)}">${esc(s.btn)} ${ic('ext', 13)}</button></div></div>`;
}
/* "What Sour Gold gives you": gold cloaks fanned out, a custom-image cloak, and the four name marks in front. The
   home ad uses the same fan with the Classic gold cloak in place of the custom example. */
const GOLD_PILE = [['cape', 'gold-cape-prism-gold.png', 160, 56, -12, 1], ['cape', 'gold-cape-custom-example.jpg', 316, 56, 12, 1],
  ['cape big', 'gold-cape-medallion-gold.png', 231, 32, 0, 2], ['mark', 'gold-mark-orange.png', 176, 180, -8, 8],
  ['mark', 'gold-mark-pink.png', 230, 184, 6, 8], ['mark', 'gold-mark-blue.png', 284, 184, -6, 8], ['mark', 'gold-mark-purple.png', 338, 180, 8, 8]];
const GOLD_AD_PILE = GOLD_PILE.map((p) => p[1] === 'gold-cape-custom-example.jpg' ? [p[0], 'gold-cape-classic-gold.png', p[2], p[3], p[4], p[5]] : p);
const pileImgs = (pile) => pile.map(([kind, file, x, y, r, z], i) => `<img class="gw-pi ${kind}" src="../next/media/${file}" alt="" draggable="false" style="left:calc(50% + ${x - 280}px);top:${y}px;z-index:${z};--r:${r}deg;animation-delay:${kind === 'mark' ? 420 + (i - 3) * 45 : i * 60}ms">`).join('');
// The showcase sits on the launcher's own background (the shipped Autumn lake for free players). Night has no
// picture, so it falls back to the shipped one.
const bgSrc = () => S.bgUrl || 'a/bg/' + (S.bg && S.bg !== 'night' ? S.bg : 'autumn') + '.jpg';
const goldShow = (k) => `<div class="gw-show ${once('gwshow-' + k, 'in')}" aria-hidden="true"><div class="gw-bg" style="background-image:url('${bgSrc()}')"></div>${pileImgs(GOLD_PILE)}</div>`;
const goldAd = () => `<div class="gad"><span class="gad-ad">Ad</span><div class="gad-pile"><div class="gad-fan">${pileImgs(GOLD_AD_PILE)}</div></div>
  <div class="gad-t"><span class="gad-eb">${ic('crown', 13, 2.2)}${GOLD_AD.tag}</span><b>${GOLD_AD.title}</b><span>${GOLD_AD.line}</span>
  <button class="btn sm gold" style="align-self:flex-start;margin-top:6px" data-a="dlg" data-v="goldUpsell">${GOLD_AD.btn} ${ic('right', 14, 2.2)}</button></div></div>`;
// Free players get Week, Friends, News, then the Gold banner - no Quick join, no Latest screenshots. Free players
// cannot arrange the home (wedit is Gold), so neither a saved layout nor the Gold default applies.
const FREE_HOME = ['week', 'friends', 'news', 'gold'], FREE_WSIZE = { week: 't', friends: 's', news: 's', gold: 'w' };
const homeWidgets = () => (homeGold() ? S.widgets : FREE_HOME);

/* --- first-run splash: brand and a rotating tip, bottom-left behind the setup card */
const TIPS = [
  'Loading faster than you leave a Bed Wars lobby after your bed breaks.', 'Warming up your frames. (Your 2012 laptop is doing its best. Be kind.)',
  'Setting 4 GB of RAM aside. (Not counting the 40 browser tabs you have open right now.)', 'Your bed is safe here. Nobody on this screen has a pickaxe.',
  'Checking your ping. We already know what you are going to blame.', 'Loading the mods. Not the ones in Discord, they are busy.',
  'Counting your playtime. (Touching grass still does not count.)', 'Almost there. Unlike your last clutch.',
  'Reminder: you are one bridge away from greatness. And one block from the void.', 'The void has more final kills than any player alive. Stay humble.',
  'Sharpening swords. Yours still needs to actually hit someone.', 'Tuning the FPS. It won’t fix the aim, but it will be very smooth while you miss.',
  'If your cat walks across the keyboard mid-fight, that is not lag. That is your cat.', 'Loading. Please do not rage quit yet, we haven’t even started.',
  'Preparing your custom cloak so everyone can see you fall off the map in style.', 'Fun fact: ‘gg ez’ has never once made anyone play better.',
  'Hydrate. Your W/L ratio will not, but you can.', 'Getting you ready. Your teammates, sadly, we cannot help.',
  'Somewhere, a default-skin player is about to have the game of their life against you.', 'Deleting nothing. Your bad plays are saved forever in the replay of your mind.',
  'Every Bed Wars rush starts with confidence and ends with ‘wait, where’s my bed?’', 'Loading lobbies. Please keep your arms and bridges inside the island.',
  'Your ‘one more game’ is starting. We both know it is not one more game.', 'Please stand by. Your team’s diamond generator is also standing by, unupgraded.',
];
/* One client on the import screens. The client row and its profiles share one card; the
   count and Select all sit on the Profiles line instead of floating on the client row. */
const impRow = (r) => { const many = r.on && r.profs.length > 1, n = many ? r.profs.filter((x) => x.on).length : 0;
  return `<div class="impgrp ${r.on ? 'on' : ''} ${r.avail ? '' : 'na'}"><button class="checkrow" ${r.avail ? '' : 'disabled'} data-a="${r.k ? 'impsel' : 'noop'}" data-v="${esc(r.k)}"><span class="cbox ${r.on ? 'on' : ''}">${r.on ? ic('check', 14, 3) : ''}</span><span class="t"><b>${esc(r.n)}</b><span>${esc(r.h)}</span></span></button>`
    + (many ? `<div class="impprofs"><div class="imphd"><span>Profiles to copy</span><span class="impn">${n} of ${r.profs.length}</span><button class="lnk" data-a="impall" data-v="${esc(r.k)}">${n === r.profs.length ? 'Select none' : 'Select all'}</button></div><div class="impchips">${r.profs.map((x) => `<button class="chip ${x.on ? 'on' : ''}" data-a="impprof" data-v="${esc(r.k + '|' + x.id)}">${x.on ? ic('check', 13, 2.6) : ''}${esc(x.label)}</button>`).join('')}</div></div>` : '')
    + '</div>'; };
const splash = () => `<div class="splash ${once('splash', 'ob-anim')}"><div class="sp-brand"><img src="${markSrc()}" alt=""><span><b>SOUR</b> CLIENT</span></div>
  <div class="sp-tip frost"><span class="sp-k">${ic('bulb', 14, 2)}Tip</span><span id="sptip">${esc(TIPS[S.tipI % TIPS.length])}</span></div></div>`;
setInterval(() => {
  if (S.ob == null) return; const el = win.querySelector('#sptip'); if (!el || el.parentNode.matches(':hover')) return;
  el.classList.add('out'); setTimeout(() => { S.tipI = (S.tipI + 1) % TIPS.length; el.textContent = TIPS[S.tipI]; el.classList.remove('out'); }, 280);
}, 6500);

/* --- friends: requests, groups, in game / online / offline; group chat; new group */
/* A chat with someone who is not a friend: they could only "Remove
   friend", which did nothing. Now they can send a friend request, or delete the chat. */
const frPending = (n) => !!(window.LIVE_FR && window.LIVE_FR.pending && window.LIVE_FR.pending(n));
const frReqBtn = (n) => (frPending(n) ? `<span class="pill" style="height:28px;padding:0 10px">Request sent</span>` : `<button class="btn sm" data-a="frreqto" data-v="${esc(n)}" title="Send ${esc(n)} a friend request">${ic('userplus', 14)}Add friend</button>`);
function FrList(cls, gearBtn, closeBtn) {
  const fr = D.friends, inGame = fr.filter((f) => f.on && f.join), online = fr.filter((f) => f.on && !f.join), off = fr.filter((f) => !f.on);
  const sec = (t, n) => `<div class="fr-sec">${t} · ${n}</div>`;
  const onRow = (f) => `<button class="fr" data-a="chat" data-v="${esc(f.n)}" data-ctx="frrow" data-id="n:${esc(f.n)}"><span class="on-dot ${f.on === 2 ? 'idle' : ''}">${head(f.n)}</span><span class="t">${frName(f.n)}<span>${esc(f.st)}</span></span>${f.unread ? `<span class="ubadge">${f.unread}</span>` : ''}${f.join ? `<span class="btn sm pri" data-a="joinfriend" data-v="${esc(f.n)}">Join</span>` : f.unread ? '' : ic('chat', 16)}</button>`;
  const gRow = (g) => `<button class="fr" data-a="grpopen" data-v="${g.id}" data-ctx="frrow" data-id="g:${g.id}"><span class="grp-ico">${ic('users', 17)}</span><span class="t"><b>${esc(g.n)}</b><span>${esc(g.m.filter((n) => n !== ME().n).join(', '))} and you</span></span>${g.unread ? `<span class="ubadge">${g.unread}</span>` : ic('chat', 16)}</button>`;
  return `<div class="drawer ${cls}"><div class="dr-h" style="position:relative"><h3>Friends</h3><span style="display:flex;gap:2px"><button class="ibtn ${S.chatMenu ? 'on' : ''}" data-a="chatmenu" title="Add a friend or make a group">${ic('plus', 19, 2.2)}</button>${gearBtn}${closeBtn}</span>
      ${S.chatMenu ? `<div class="menu in chatmenu" style="top:calc(100% - 6px);right:58px" data-chatmenu><button class="mi" data-a="fraddfocus">${ic('userplus', 16)}Add a friend</button><button class="mi" data-a="grpnew">${ic('users', 16)}Create group chat</button></div>` : ''}</div>
    <div style="padding:0 18px 8px;display:flex;gap:8px"><input id="fradd" class="field" style="height:36px" maxlength="16" placeholder="Add a friend by name" autocomplete="off"><button class="btn sm pri" style="height:36px" data-a="${window.LIVE_FR ? 'fradd' : 'toast'}" data-v="Friend request sent" title="Send a friend request">${ic('userplus', 15)}</button>${window.LIVE_FR && window.LIVE_FR.dev && window.LIVE_FR.dev() ? `<button class="btn sm" style="height:36px" data-a="frmsg" title="Open a chat with anyone on Sour Client (developers)">${ic('send', 15)}</button>` : ''}</div>
    <div class="scroll " style="flex:1">
      ${S.frReqs.length ? sec('Requests', S.frReqs.length) + S.frReqs.map((n) => `<div class="fr" style="cursor:default">${head(n)}<span class="t"><b>${n}</b><span>Wants to be friends</span></span><span style="display:flex;gap:6px"><button class="btn sm pri" data-a="frreq" data-v="${n}" data-x="1">Accept</button><button class="btn sm ghost" data-a="frreq" data-v="${n}">Ignore</button></span></div>`).join('') : ''}
      ${window.LIVE_FR ? window.LIVE_FR.extra(sec) : ''}
      ${S.grps.length ? sec('Groups', S.grps.length) + S.grps.map(gRow).join('') : ''}
      ${inGame.length ? sec('In game', inGame.length) + inGame.map(onRow).join('') : ''}
      ${online.length ? sec('Online', online.length) + online.map(onRow).join('') : ''}
      ${sec('Offline', off.length)}${off.slice().sort((a, b) => (b.unread ? 1 : 0) - (a.unread ? 1 : 0)).map((f) => `<button class="fr" style="${f.unread ? '' : 'opacity:.65'}" data-a="chat" data-v="${esc(f.n)}" data-ctx="frrow" data-id="n:${esc(f.n)}">${head(f.n)}<span class="t">${frName(f.n)}<span>${esc(f.st)}</span></span>${f.unread ? `<span class="ubadge">${f.unread}</span>` : ''}</button>`).join('')}</div></div>`;
}
function GrpChat(cls, gearBtn, closeBtn) {
  const g = grp(S.chatGroup); if (!g) { S.chatGroup = null; return ''; }
  let last = '';
  const msgs = g.log.map(([who, t, at, st, id, rq]) => {
    if (who === 'day') { last = ''; return `<div class="day"><span>${esc(t)}</span></div>`; }
    if (who === 'sys') { last = ''; return `<div class="sysl">${esc(t)}</div>`; }
    const run = who === last; last = who;
    return `${!run && who !== 'me' ? `<span class="snd">${esc(who)}</span>` : ''}${bubH(who, t, at, st, id, rq, run)}`;
  }).join('');
  const lastMine = g.log.length && g.log[g.log.length - 1][0] === 'me', others = g.m.filter((n) => n !== ME().n);
  const seen = g.seen != null ? g.seen : others.slice(0, 3).join(', ') + (others.length > 3 ? ' +' + (others.length - 3) : '');
  return `<div class="drawer ${cls}"><div class="dr-h"><button class="back" data-a="chatback">${ic('left', 16, 2.2)}Friends</button><span style="display:flex;gap:2px">${gearBtn}${closeBtn}</span></div>
    <div class="fr" style="cursor:default;position:relative"><span class="grp-ico">${grpIcon(g)}</span><span class="t"><b>${esc(g.n)}</b><span>${g.m.length} people${g.owner === ME().n ? ' · you made it' : ' · made by ' + esc(g.owner)}</span></span><button class="btn sm" data-a="grpdlg" data-v="grpRename" title="Rename this group">${ic('pencil', 14)}Rename</button><button class="ibtn ${S.chatMenu ? 'on' : ''}" data-a="chatmenu" title="More">${ic('dots', 18)}</button>
      ${S.chatMenu ? `<div class="menu in chatmenu" data-chatmenu><button class="mi" data-a="grpaddppl">${ic('userplus', 16)}Add people…</button><button class="mi" data-a="grpiconopen">${ic('smile', 16)}Group icon…</button>${g.icon ? `<button class="mi" data-a="grpiconset" data-v="">${ic('x', 16)}Remove icon</button>` : ''}<button class="mi" data-a="frmute">${ic(isMuted('g:' + g.id) ? 'bell' : 'belloff', 16)}${isMuted('g:' + g.id) ? 'Unmute' : 'Mute'}</button><button class="mi" data-a="grpdlg" data-v="frReport">${ic('flag', 16)}Report someone…</button><div class="msep"></div>
        <button class="mi red" data-a="grpdlg" data-v="grpLeave">${ic('logout', 16)}Leave group</button>${g.owner === ME().n ? `<button class="mi red" data-a="grpdlg" data-v="grpDelete">${ic('trash', 16)}Delete group</button>` : ''}</div>` : ''}</div>
    <div class="chat scroll ">${window.LIVE_FR ? '' : '<div class="day"><span>Today</span></div>'}${msgs}${lastMine && seen ? `<span class="seen">${g.seen != null ? esc(seen) : 'Seen by ' + esc(seen)}</span>` : ''}</div>
    ${ChatCompose({ n: g.n })}</div>`;
}
function GrpNew(cls, closeBtn) {
  const g = S.grpAdd && grp(S.grpAdd);
  const pool = D.friends.filter((f) => !g || !g.m.includes(f.n));
  return `<div class="drawer ${cls}"><div class="dr-h"><button class="back" data-a="grpcancel">${ic('left', 16, 2.2)}${g ? esc(g.n) : 'Friends'}</button>${closeBtn}</div>
    <div class="" style="display:flex;flex-direction:column;flex:1;min-height:0">
    <div style="padding:0 18px 10px;display:flex;flex-direction:column;gap:3px"><h3 style="font-size:18px;font-weight:800">${g ? 'Add to ' + esc(g.n) : 'New group'}</h3><span style="font-size:12.5px;color:var(--faint)">${S.grpPick.length} of 10 picked</span></div>
    ${g ? '' : `<div style="padding:0 18px 8px"><input class="field" style="height:38px" maxlength="32" placeholder="Group name (optional)" data-in="grpName" value="${esc(S.grpName)}"></div>`}
    <p class="grp-help">${g ? 'Only your own friends can be added.' : 'Everyone in the group sees every message. Only friends can be added.'}</p>
    <div class="scroll" style="flex:1">${pool.length ? pool.map((f) => { const on = S.grpPick.includes(f.n); return `<button class="fr" data-a="grppick" data-v="${esc(f.n)}"><span class="cbox ${on ? 'on' : ''}">${on ? ic('check', 14, 3) : ''}</span>${head(f.n)}<span class="t"><b>${esc(f.n)}</b><span>${esc(f.st)}</span></span></button>`; }).join('')
      : `<div class="fr-empty">${g ? 'All your friends are already in it.' : 'Add some friends first.'}</div>`}</div>
    <div class="grp-f">${B('ghost', 'Cancel', 'grpcancel')}<button class="btn pri" data-a="grpmake" ${S.grpPick.length ? '' : 'disabled'}>${g ? 'Add' : 'Create group'}</button></div></div></div>`;
}

/* --- creator codes (Settings > Sour Gold) */
const CC_KNOWN = { FINN: 'Finn', PIXELFOX: 'pixelfox', NOVARUNNER: 'NovaRunner', RECRUIT: 'Recruit' };
function creatorCard() {
  const st = S.ccode.st || (S.view === 'free' ? 'eligible' : S.view === 'gold' ? 'redeemed' : 'used');
  const chip = (c) => `<span class="ccchip">${c}</span>`;
  let b = '';
  if (st === 'eligible') b = `<p class="ccp">Have a creator code? Enter it for 3 days of Sour Gold, starting the next time you launch the game. One code per account.</p>
    <div class="ccrow"><input class="field ccin" data-in="ccIn" maxlength="24" placeholder="FINN" value="${esc(S.ccIn)}" autocomplete="off">${B('gold', 'Redeem', 'ccredeem')}</div>${S.ccode.err ? `<span class="ccerr">${ic('alert', 14, 2.2)}${esc(S.ccode.err)}</span>` : ''}`;
  else if (st === 'done') b = `<div class="ccok">${ic('gift', 18)}<span><b>${esc(S.ccode.by)}</b> has gifted you 3 days of Sour Gold! They start the next time you launch the game.</span></div>
    <div class="ccrow2">${chip(S.ccode.code)}<span class="ccst"><i class="wait"></i>Waiting for your first launch</span></div><span class="ccfoot">Redeemed today · one creator code per account.</span>`;
  else if (st === 'redeemed') b = `<div class="ccrow2">${chip('PIXELFOX')}<span class="ccst"><i></i>Gold started 12 Oct 2026</span></div><span class="ccfoot">Redeemed 12 Oct 2026 · one creator code per account.</span>`;
  else b = `<p class="ccp">This account has already had Sour Gold. Creator codes are for new Sour Gold accounts only.</p>`;
  return `<div class="sbox frost"><div class="sbox-h"><h3>Creator code</h3></div><div class="ccbox">${b}</div></div>`;
}
const yourCodeCard = () => `<div class="sbox frost"><div class="sbox-h"><h3>Your creator code</h3></div><div class="ccbox">
  <div class="ccrow2"><span class="ccchip">NOVARUNNER</span><span class="pill z" style="height:20px">Live</span><span style="font-size:12.5px;color:var(--faint);margin-left:auto">3 days of Gold per player</span><button class="ibtn" data-a="toast" data-v="Copied NOVARUNNER" title="Copy code">${ic('copy', 16)}</button></div>
  <div class="ycs">${[['41', 'Redeemed'], ['33', 'Gold started'], ['500', 'Cap']].map(([n, l]) => `<div><b class="num">${n}</b><span>${l}</span></div>`).join('')}</div>
  <div class="track"><i style="width:8.2%;background:#6C63FF"></i></div>
  <span class="ccfoot">Redeemed = players who entered your code. Gold started = those who then launched the game.</span></div></div>`;
const codeBoxes2 = () => window.LIVE_CC ? window.LIVE_CC() : `<div class="${S.view === 'staff' ? 'cc2' : ''}">${creatorCard()}${S.view === 'staff' ? yourCodeCard() : ''}</div>`;

/* --- Locker: owning nothing, and the store not answering */
function lockerEmpty() {
  const err = S.cosState === 'error';
  return `<div class="cos lk-empty ${once('lk-' + S.cosState, 'ob-anim')}"><div class="lk-fake">${IT.slice(0, 24).map((i) => `<span>${im(thumb(i.id))}</span>`).join('')}</div>
    <div class="lk-card frost">${err ? `<div class="dlg-ico red">${ic('alert', 22)}</div><h2>Could not load your cosmetics</h2><p>Could not reach the store. Your cosmetics will show here once it’s back.</p><div class="lk-b"><button class="btn pri" data-a="lkretry">${ic('refresh', 15)}Try again</button></div>`
      : `<div class="dlg-ico">${ic('hanger', 22)}</div><h2>You don't own any cosmetics yet</h2><p>Cosmetics bought on the Sour Client store for ${esc(ME().n)} show up here, ready to wear. Buy once and it is yours for good.</p>
      <div class="lk-b"><button class="btn pri" data-a="${window.sour ? 'openurl' : 'toast'}" data-v="${window.sour ? 'https://sourclient.com/store' : 'Opens the store on sourclient.com'}">Browse the store ${ic('ext', 14)}</button>${gold() ? `<button class="btn ghost" data-a="costab" data-v="cloak">Make a Custom Cloak ${ic('right', 14)}</button>` : ''}</div>`}</div></div>`;
}

/* --- dialogs */
/* Account notices: a ban or
 * suspension (blocking - no X, no scrim click, the only way out is signing out), Gold taken back, a cosmetic
 * refunded, a declined payment, or anything else the server sends. live.js queues them, one at a time; Gold
 * arriving or running out opens goldWelcome / goldEnd instead. d.e = {kind, blocking, ban, notice, gold}. */
function standingFacts(d) {
  const e = d.e || {}, n = e.notice || {}, when = (ms) => { try { return ms == null ? '' : new Date(ms).toLocaleString([], { day: 'numeric', month: 'short', year: 'numeric', hour: '2-digit', minute: '2-digit' }); } catch (x) { return ''; } };
  const forOf = (ms) => { if (ms == null) return ''; const m = Math.max(0, Math.round(ms / 60000)); if (m < 60) return m + (m === 1 ? ' minute' : ' minutes'); const h = Math.round(m / 60); if (h < 48) return h + (h === 1 ? ' hour' : ' hours'); const dd = Math.round(h / 24); return dd + (dd === 1 ? ' day' : ' days'); };
  if (e.kind === 'ban') { const b = e.ban || {};
    return { ico: 'ban', red: 1, t: b.permanent ? 'Your account is banned' : 'Your account is suspended',
      s: b.permanent ? 'This Microsoft account can no longer use Sour Client. Using another account to get around a ban breaks the Terms of Use.'
        : 'This Microsoft account can’t use Sour Client until the suspension ends. Your Minecraft account isn’t affected.',
      f: [['Reason', b.reason || 'No reason was recorded.']].concat(b.permanent ? [['Length', 'Permanent']] : [['Ends in', forOf(b.remainingMs)], ['Ends', when(b.until)]]),
      ok: 'I understand, sign out', appeal: 1 }; }
  if (e.kind === 'gold_revoked') { const rf = n.cause === 'refunded';
    return { ico: 'crown', red: 1, t: rf ? 'Your Sour Gold was refunded' : 'Your Sour Gold has been removed',
      s: (rf ? 'Your Gold purchase was refunded and Gold has been removed from this account.' : 'The Sour Client team has removed Sour Gold from this account.')
        + ' Your Gold perks and cosmetics are turned off. Cosmetics you bought stay on your account.' + (rf ? '' : ' Think this is a mistake? Open a ticket at sourclient.com/support.'),
      f: [['Why', rf ? 'Refunded' : 'Revoked'], ['Reason', n.reason], ['When', when(n.at)]], ok: 'Continue to Sour Client' }; }
  if (e.kind === 'item_refunded') { const names = (n.items || []).map((i) => i.name || i.id).filter(Boolean), many = names.length > 1;
    return { ico: 'coin', t: many ? 'Your purchases were refunded' : 'Your purchase was refunded',
      s: (many ? 'These cosmetics were refunded and removed from this account.' : 'This cosmetic was refunded and removed from this account.') + ' The money goes back to the card you paid with, usually within 5 to 10 days.',
      f: [[many ? 'Items' : 'Item', names.join(', ')], ['When', when(n.at)]], ok: 'OK' }; }
  if (e.kind === 'payment_failed') return { ico: 'alert', red: 1, t: 'Payment unsuccessful', s: 'We couldn’t take the last payment for your Sour Gold. Update your payment details to keep it.',
    f: [['Attempted', when(n.at)], ['Gold ends on', e.gold && e.gold.expiresAt ? when(e.gold.expiresAt) : 'the end of the paid period']], ok: 'Manage payment', manage: 1 };
  return { ico: 'bell', t: n.title || 'There is a notice on your account', s: 'Open sourclient.com/account for the details.', f: [], ok: 'Continue to Sour Client' };
}
function standingDialog(d) {
  const x = standingFacts(d), blk = !!(d.e && d.e.blocking), f = x.f.filter((r) => r[1]);
  const body = `<div class="dlg-ico ${x.red ? 'red' : 'gold'}">${ic(x.ico, 22)}</div><h2>${esc(x.t)}</h2><p>${esc(x.s)}</p>
    ${f.length ? `<div class="stfacts">${f.map(([k, v]) => `<span>${esc(k)}</span><b>${esc(v)}</b>`).join('')}</div>` : ''}
    ${x.appeal ? `<p class="stappeal">Think this is a mistake? <button class="lnk" data-a="openurl" data-v="https://sourclient.com/support">Appeal this ban${ic('ext', 12)}</button></p>` : ''}`;
  const foot = (x.manage ? B('ghost', 'Dismiss', 'stok') : '') + B(blk ? 'danger solidd' : 'pri', x.ok, x.manage || blk ? 'stgo' : 'stok');
  if (!blk) return dlgFrame(body, foot, 470);
  // blocking: the same frame with nothing that closes it but the button
  return `<div class="scrim ${S.closing ? 'out' : once('scrim', 'in')}"></div><div class="dlg ${S.closing ? 'out' : once('dlg-standing', 'in')}" data-key="dlg-standing" style="width:470px" role="alertdialog" aria-modal="true"><div class="dlg-b">${body}</div><div class="dlg-f">${foot}</div></div>`;
}
const R5_REASONS = ['Harassment or bullying', 'Hate speech or slurs', 'Threats or violence', 'Sexual messages', 'Sharing someone’s personal info', 'Scams, selling accounts or cheats', 'Spam or flooding', 'Talk of self-harm', 'Something else'];
const confetti = () => `<div class="confetti">${Array.from({ length: 40 }, (_, i) => `<i style="left:${(i * 37) % 100}%;background:${['#D4AF37', '#2FC24A', '#E6C556', '#fff'][i % 4]};animation-delay:${(i % 10) * 0.08}s;animation-duration:${1.6 + (i % 5) * 0.25}s"></i>`).join('')}</div>`;
const GW = { trial: ['Welcome to Sour Gold', 'Your 3-day trial from <b class="cci">PIXELFOX</b> ends on Wednesday 11 November.'], gifted: ['You’ve been gifted Sour Gold!', '<b class="cci">pixelfox</b> gifted it to you. It has no end date.'], bought: ['Welcome to Sour Gold', 'Your plan will renew on 8 December 2026.'] };
const GE = {
  ending: { ico: 'clock', t: 'Your Sour Gold is ending soon', s: 'Your trial ends in 4 hours and 16 minutes, today at 3:40 pm.', l: 'Keep Sour Gold to keep all of this:', cta: 'Keep Sour Gold' },
  trial: { ico: 'crown', t: 'Your trial has ended!', s: 'You can resubscribe for 15% off when you choose the Monthly or Yearly plan.', l: 'Everything you get back:', cta: 'Resubscribe for 15% off', offer: 1 },
  trialNo: { ico: 'crown', t: 'Your trial has ended!', s: 'Pick a plan to get Sour Gold back.', l: 'Everything you get back:', cta: 'Get Sour Gold' },
  expired: { ico: 'crown', t: 'Your Sour Gold has ended', s: 'Your plan ended on 1 November 2026.', l: 'Resubscribe to get all of this back:', cta: 'Resubscribe' },
  payment: { ico: 'alert', red: 1, t: 'Your payment didn’t go through', s: 'Your renewal on 6 November 2026 was declined and Sour Gold has ended.', l: 'Update your card to get all of this back:', cta: 'Update payment' },
};
const GE_PERKS = [['image', 'Custom cloaks'], ['cape', 'Gold cloaks'], ['crown', 'Gold name'], ['wand', 'Accent colours'], ['monitor', 'Backgrounds'], ['coin', '10% off the store'], ['ban', 'No launcher ads'], ['chat', 'Priority support']];
function r5Dialog(d) {
  const t = d.type;
  if (t === 'reportPick') {
    const all = [...S.grps.map((g) => ({ n: g.n, s: g.m.length + ' people', k: 'g', v: g.id })), ...D.friends.map((f) => ({ n: f.n, s: 'Direct messages', k: 'd', v: f.n }))];
    const q = (d.q || '').toLowerCase(), list = all.filter((c) => !q || c.n.toLowerCase().includes(q));
    return dlgFrame(`<div class="dlg-ico red">${ic('flag', 22)}</div><h2>Report a chat</h2><p>Pick the Sour Client chat to report. Staff will see its recent messages with your report. Server chat should be reported to the server.</p>
      ${all.length > 6 ? `<div class="search">${ic('search', 15)}<input class="field" data-in="rpq" placeholder="Find a chat" value="${esc(d.q || '')}"></div>` : ''}
      <div class="rp-list scroll">${all.length ? (list.map((c) => `<button class="rp-row" data-a="rppick" data-v="${c.v}" data-x="${c.k}">${c.k === 'g' ? `<span class="grp-ico">${ic('users', 16)}</span>` : head(c.n)}<span class="t"><b>${esc(c.n)}</b><span>${c.s}</span></span>${ic('right', 16)}</button>`).join('') || '<span class="rp-empty">No chat matches that.</span>') : '<span class="rp-empty">You have no Sour Client chats to report.</span>'}</div>`, cancel, 460);
  }
  if (t === 'frReport') {
    const g = d.grp && grp(d.grp), also = d.also == null ? !g : d.also, ok = d.r != null && (!g || d.who);
    return dlgFrame(`<h2>${g ? 'Report someone in ' + esc(g.n) : 'Report your chat with ' + esc(d.dm)}</h2>
      <div class="rp-info">${ic('info', 16)}<span>Staff will review your report and reply in your ticket centre on sourclient.com. You can also open a ticket in our Discord. Please only send each report once.</span></div>
      ${g ? `<div class="rp-l">Who</div><div class="chips">${g.m.filter((n) => n !== ME().n).map((n) => `<button class="chip ${d.who === n ? 'on' : ''}" data-a="rpwho" data-v="${n}">${head(n)}${n}</button>`).join('')}</div>` : ''}
      <div class="rp-l">What happened</div><div class="rp-reasons">${R5_REASONS.map((r, i) => `<button class="rp-r ${d.r === i ? 'on' : ''}" data-a="rpr" data-v="${i}"><span class="radio"></span>${r}</button>`).join('')}</div>
      <textarea id="frrpnotes" class="field" maxlength="500" style="height:70px;padding:10px 12px;resize:none" placeholder="Anything else staff should know (optional)"></textarea>
      <button class="checkrow" style="background:none;box-shadow:none;padding:2px" data-a="rpalso"><span class="cbox ${also ? 'on' : ''}">${also ? ic('check', 14, 3) : ''}</span><span class="t"><b>${g ? 'Also leave ' + esc(g.n) : 'Also block ' + esc(d.dm)}</b></span></button>
      <p style="font-size:12px;color:var(--faint)">Reports include your name and are reviewed by staff. False reports can lead to action on your account.</p>`,
      cancel + `<button class="btn danger solidd" data-a="rpsend" ${ok ? '' : 'disabled'}>Send report</button>`, 480);
  }
  if (t === 'report') return dlgFrame(`<div class="dlg-ico red">${ic('flag', 22)}</div><h2>Report a cape</h2>
      <label class="flab">Username<input class="field" id="rpcape" placeholder="Their Minecraft name" autocomplete="off"></label>
      <div class="rp-info">${ic('cape', 16)}<span><b>What this reports</b>The custom cape they’re wearing. Staff can take down capes. Report skins, names, chat or cheating to the server or to Mojang.</span></div>
      <label class="flab">Anything else (optional)<textarea id="rpnotes" class="field" style="height:70px;padding:10px 12px;resize:none" maxlength="1000"></textarea></label>`, cancel + B('danger solidd', 'Send report', 'rpcapesend'), 480);
  if (t === 'standing') return standingDialog(d);
  if (t === 'goldWelcome') { const [h, s] = d.h ? [esc(d.h), esc(d.s || '')] : GW[d.v || 'trial'];
    return dlgFrame(`${goldShow('w')}
      <h2 style="font-size:26px;text-align:center">${h}</h2><p style="text-align:center">${s}</p>
      <div class="gw-grid">${[['image', 'Custom cloaks'], ['monitor', 'Custom backgrounds'], ['star', 'Unlockable name icons'], ['plus', 'And much more']].map(([i, n]) => `<div>${ic(i, 18)}<span>${n}</span></div>`).join('')}</div>`,
      B('ghost', 'Later', 'dlgclose') + B('gold', 'Explore unique features', 'golddo', 'cloak'), 520, confetti()); }
  if (t === 'goldEnd' || t === 'trialEnding' || t === 'trialEnded') { const g = Object.assign({}, GE[d.v || (t === 'trialEnding' ? 'ending' : 'trial')], d.g || {});
    return dlgFrame(`<div class="dlg-ico ${g.red ? 'red' : 'gold'}">${ic(g.ico, 22)}</div><h2>${g.t}</h2><p>${g.s}</p>
      ${g.offer ? `<div class="ge-offer"><b>15% off</b><span>Monthly or Yearly</span><span class="ge-t">${ic('clock', 13)}${g.o || 'This offer ends in 2 days 7 hours'}</span></div>` : ''}
      <span style="font-size:13px;font-weight:700;color:var(--mute)">${g.l}</span><div class="ge-grid">${GE_PERKS.map(([i, n]) => `<div>${ic(i, 16)}<span>${n}</span></div>`).join('')}</div>`,
      B('ghost', 'Not now', 'dlgclose') + (d.st ? B('gold', g.cta, 'stgo') : d.trial ? B('gold', g.cta, 'trialgo') : B('gold', g.cta, window.sour ? 'openurl' : 'toast', window.sour ? 'https://sourclient.com/pricing' : 'Opens plans on sourclient.com')), 520); }
  if (t === 'perfAsk') return dlgFrame(`<div class="dlg-ico">${ic('gauge', 22)}</div><h2>Help us improve your FPS</h2><p>Share how the game runs on your PC, along with your PC specs and game settings. We’ll use it to see what slows the game down and improve performance in future updates.</p><p>Your name, chat and servers aren’t included.</p>`,
    B('ghost', 'See what’s shared', 'dlg', 'perfRep') + '<span style="flex:1"></span>' + B('', 'No thanks', 'dlgclose') + B('', 'Share', 'perfshare', 'on'));
  if (t === 'perfRep') return d.last ? dlgFrame(`<h2>Last report</h2><p>Sent ${esc(d.sent)}.</p>${d.last.map(perfReport).join('')}`, B('', 'Close', 'dlgclose'), 500)
    : dlgFrame(`<h2>Example report</h2><p>Sent once a week. Average FPS will be shown on sourclient.com. You can turn this off any time in Privacy settings.</p>${perfReport(PERF_EXAMPLE)}`, B('', 'Back', 'dlg', 'perfAsk'), 500);
  if (t === 'about') return dlgFrame(`<div class="about"><img src="${markSrc()}" alt=""><b>Sour Client</b><span>Build ${esc((window.LIVE_UPD && window.LIVE_UPD.ver) || '1.1.13')} · Stable</span>
      <div class="about-l">${[['Privacy Policy', 'privacy'], ['Third Party', 'third-party'], ['Terms', 'terms']].map(([n, f]) => `<button data-a="${window.sour ? 'openurl' : 'toast'}" data-v="${window.sour ? 'https://sourclient.com/' + f + '.html' : 'Opens ' + n}">${n}</button>`).join('<i></i>')}</div></div>`, B('', 'Close', 'dlgclose'), 360);
  if (t === 'grpRename') { const g = grp(d.x); return dlgFrame(`<h2>Rename group</h2><input id="grpren" class="field" maxlength="32" value="${esc(g.n)}" autocomplete="off" spellcheck="false"><p id="grprenmsg" style="margin-top:10px">Everyone in the group sees the new name.</p>`, cancel + `<button class="btn pri" id="grprenok" data-a="dogrprename" disabled>Rename</button>`); }
  if (t === 'grpDelete') { const g = grp(d.x); return dlgFrame(`<div class="dlg-ico red">${ic('trash', 22)}</div><h2>Delete ${esc(g.n)}?</h2><p>The group and its messages are deleted for everyone in it. This cannot be undone.</p>`, cancel + B('danger solidd', 'Delete group', 'dogrpdel')); }
  if (t === 'grpLeave') { const g = grp(d.x); return dlgFrame(`<div class="dlg-ico red">${ic('logout', 22)}</div><h2>Leave ${esc(g.n)}?</h2><p>You’ll stop getting its messages and be removed from the member list. A member can add you back.</p>`, cancel + B('danger solidd', 'Leave group', 'dogrpleave')); }
  return null;
}

const R5_ACT = {
  story: (v) => { if (+v === S.story) return false; S.story = +v; S.storyN++; },
  frreq: (v, el) => { S.frReqs = S.frReqs.filter((n) => n !== v); if (el.dataset.x) { D.friends.splice(3, 0, { n: v, st: 'In the launcher', on: 1 }); toast('You and ' + v + ' are friends'); } else toast('Request ignored'); },
  fraddfocus: () => { S.chatMenu = false; setTimeout(() => { const i = win.querySelector('#fradd'); if (i) i.focus(); }, 0); },
  grpnew: (v) => { S.chatMenu = false; if (!D.friends.length) { toast('Add a friend to create a group.'); return; } S.frView = 'grpnew'; S.grpAdd = null; S.grpPick = v ? [v] : []; S.grpName = ''; },
  grpwith: () => { const n = S.chatWith; S.chatMenu = false; S.chatWith = null; S.frView = 'grpnew'; S.grpAdd = null; S.grpPick = [n]; S.grpName = ''; },
  grpopen: (v) => { S.chatGroup = v; S.chatWith = null; S.frView = null; S.chatMenu = false; S.emojiOpen = false; S.chatDraft = ''; S.replyTo = null; S.grpIconOpen = false; grp(v).unread = 0; setTimeout(chatBottom, 0); },
  grpaddppl: () => { S.chatMenu = false; S.frView = 'grpnew'; S.grpAdd = S.chatGroup; S.grpPick = []; },
  grppick: (v) => { const i = S.grpPick.indexOf(v); if (i >= 0) S.grpPick.splice(i, 1); else if (S.grpPick.length >= 10) { toast('A group can have up to 10 members'); return; } else S.grpPick.push(v); },
  grpcancel: () => { S.frView = null; S.grpPick = []; },
  grpmake: () => {
    const pick = S.grpPick.slice();
    if (S.grpAdd) { const g = grp(S.grpAdd); g.m.push(...pick); g.log.push(['sys', 'You added ' + pick.join(', ')]); S.frView = null; S.grpPick = []; toast('Added ' + pick.length + ' friend' + (pick.length === 1 ? '' : 's')); return; }
    const g = { id: 'g' + Date.now(), n: S.grpName.trim() || pick.join(', '), owner: 'NovaRunner', m: ['NovaRunner', ...pick], unread: 0, log: [['sys', 'You created the group']] };
    S.grps.push(g); S.frView = null; S.grpPick = []; S.chatGroup = g.id; S.chatWith = null;
  },
  grpdlg: (v) => { S.chatMenu = false; if (v === 'frReport') openDlg('frReport', { grp: S.chatGroup }); else openDlg(v, { x: S.chatGroup }); },
  dogrprename: () => { const g = grp(S.dialog.x), n = ((win.querySelector('#grpren') || {}).value || '').trim(); if (grpRenameErr(g, n) !== null) return false; g.n = n; g.log.push(['sys', 'You renamed the group to ' + n]); closeDlg(() => toast('Group renamed')); return false; },
  dogrpdel: () => { const g = grp(S.dialog.x); closeDlg(() => { S.grps = S.grps.filter((x) => x !== g); S.chatGroup = null; toast('Deleted ' + g.n); }); return false; },
  dogrpleave: () => { const g = grp(S.dialog.x); closeDlg(() => { S.grps = S.grps.filter((x) => x !== g); S.chatGroup = null; toast('You left ' + g.n); }); return false; },
  reportchat: () => { S.chatMenu = false; openDlg('frReport', { dm: S.chatWith }); },
  rppick: (v, el) => { S.dialog = el.dataset.x === 'g' ? { type: 'frReport', grp: v } : { type: 'frReport', dm: v }; },
  rpwho: (v) => { S.dialog.who = v; },
  rpr: (v) => { S.dialog.r = +v; },
  rpalso: () => { const d = S.dialog; d.also = !(d.also == null ? !d.grp : d.also); },
  rpsend: () => {
    const d = S.dialog, g = d.grp && grp(d.grp), also = d.also == null ? !g : d.also;
    closeDlg(() => {
      if (also && g) { S.grps = S.grps.filter((x) => x !== g); if (S.chatGroup === g.id) S.chatGroup = null; toast('Report sent. You left ' + g.n); }
      else if (also) { if (!S.blocked.includes(d.dm)) S.blocked = [...S.blocked, d.dm]; if (S.chatWith === d.dm) S.chatWith = null; toast('Report sent · ' + d.dm + ' is blocked'); }
      else toast('Report sent. Staff will reply in your ticket centre.');
    }); return false;
  },
  rpcapesend: () => { const n = ((win.querySelector('#rpcape') || {}).value || '').trim(); if (!n) { toast('Type their Minecraft name'); return false; } closeDlg(() => toast('Report sent. Staff will review ' + n + '’s cape')); return false; },
  ccredeem: () => { const c = S.ccIn.trim().toUpperCase(); if (!c) { S.ccode.err = 'Type the code the creator gave you.'; return; }
    if (CC_KNOWN[c]) S.ccode = { st: 'done', code: c, by: CC_KNOWN[c], err: '' }; else S.ccode.err = 'There is no creator code called ' + c + '. Check the spelling with the creator.'; },
  lkretry: () => { S.cosState = 'ok'; toast('Loaded 32 cosmetics'); },
};
function r5Wire() {
  const chat0 = ACT.chat, back0 = ACT.chatback, send0 = ACT.chatsend, menu0 = ACT.menu;
  ACT.chat = (v) => { S.chatGroup = null; return chat0(v); };
  ACT.chatback = () => { S.chatGroup = null; return back0(); };
  ACT.chatsend = () => {
    if (!S.chatGroup) return send0();
    const t = emoExpand(S.chatDraft.trim()); if (!t) return false; const d = new Date();
    grp(S.chatGroup).log.push(['me', t, d.getHours() + ':' + String(d.getMinutes()).padStart(2, '0')]); S.chatDraft = ''; S.emojiOpen = false; setTimeout(() => { chatBottom(); focusChat(); }, 0);
  };
  ACT.menu = (v, el) => { if (v === 'report') { if (S.menu && S.menu.type === 'report') { S.menu = null; return; } const r = rel(el); openMenu('report', r.x + r.w - 220, r.y + r.h + 8, { w: 220, fy: r.y - 8 }); return; } return menu0(v, el); };
  // elapsedTime guard: anything that shortens the 7 s bar (reduced motion, a stray rule) must not turn it into a spinner.
  win.addEventListener('animationend', (e) => { if (e.target.classList && e.target.classList.contains('st-prog') && e.elapsedTime >= 1) { S.story = (S.story + 1) % STORIES.length; S.storyN++; render(); } });
}

/* The big screenshot view. It walks only the folder picked on the Screenshots page (a shot
   opened from somewhere else, like the Home card, walks them all), and zooms: wheel at the pointer, the - / + buttons,
   double-click; drag to move a zoomed picture. d.z is the zoom, d.px/d.py the shift in page pixels. */
const shotList = (x) => { const L = S.shotF && S.shotF !== 'All' ? D.shots.filter((s) => s[1] === S.shotF) : D.shots; return L.some((s) => s[0] === x) ? L : D.shots; };
const lbTf = (d) => (d.z || 1) > 1 ? `transform:translate(${d.px || 0}px,${d.py || 0}px) scale(${d.z})` : '';
function lbClamp(d) {
  const img = win.querySelector('[data-lbimg] img'); if (!img || d.z <= 1) { d.px = 0; d.py = 0; return; }
  const mx = img.offsetWidth * (d.z - 1) / 2, my = img.offsetHeight * (d.z - 1) / 2;
  d.px = Math.max(-mx, Math.min(mx, d.px || 0)); d.py = Math.max(-my, Math.min(my, d.py || 0));
}
function lbApply(d) {
  const box = win.querySelector('[data-lbimg]'); if (!box) return; const img = box.querySelector('img');
  lbClamp(d); img.style.transform = d.z > 1 ? `translate(${d.px}px,${d.py}px) scale(${d.z})` : '';
  box.classList.toggle('zoomed', d.z > 1);
  const zv = win.querySelector('.lb-zv'); if (zv) zv.textContent = Math.round(d.z * 100) + '%';
}
// Zoom by f, keeping the point under (cx, cy) - window pixels - where it is. Without a point, the middle.
function lbZoom(d, f, cx, cy) {
  const img = win.querySelector('[data-lbimg] img'); if (!img) return;
  const z0 = d.z || 1, z1 = Math.max(1, Math.min(8, z0 * f)); if (z1 === z0) return;
  if (cx != null) {
    const r = img.getBoundingClientRect(), ox = cx - (r.left + r.width / 2), oy = cy - (r.top + r.height / 2);
    d.px = (d.px || 0) - ox / SC * (z1 / z0 - 1); d.py = (d.py || 0) - oy / SC * (z1 / z0 - 1);
  } else { d.px = (d.px || 0) * z1 / z0; d.py = (d.py || 0) * z1 / z0; }
  d.z = z1; lbApply(d);
}
win.addEventListener('wheel', (e) => {
  const d = S.dialog; if (!d || d.type !== 'shot' || !e.target.closest('[data-lbimg]')) return;
  e.preventDefault(); lbZoom(d, e.deltaY < 0 ? 1.15 : 1 / 1.15, e.clientX, e.clientY);
}, { passive: false });
win.addEventListener('dblclick', (e) => {
  const d = S.dialog; if (!d || d.type !== 'shot' || !e.target.closest('[data-lbimg] img')) return;
  if ((d.z || 1) > 1) { d.z = 1; d.px = 0; d.py = 0; lbApply(d); } else lbZoom(d, 2.5, e.clientX, e.clientY);
});
win.addEventListener('pointerdown', (e) => {
  const d = S.dialog; if (!d || d.type !== 'shot' || (d.z || 1) <= 1 || e.button !== 0 || !e.target.closest('[data-lbimg] img')) return;
  e.preventDefault(); const sx = e.clientX, sy = e.clientY, px = d.px || 0, py = d.py || 0, box = win.querySelector('[data-lbimg]');
  box.classList.add('panning');
  const mv = (m) => { d.px = px + (m.clientX - sx) / SC; d.py = py + (m.clientY - sy) / SC; lbApply(d); };
  const up = () => { box.classList.remove('panning'); window.removeEventListener('pointermove', mv); window.removeEventListener('pointerup', up); };
  window.addEventListener('pointermove', mv); window.addEventListener('pointerup', up);
});
document.addEventListener('keydown', (e) => {
  const d = S.dialog; if (!d || d.type !== 'shot' || e.target.matches('input, textarea')) return;
  const L = shotList(d.x), i = L.findIndex((s) => s[0] === d.x); if (i < 0) return;
  if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') { e.preventDefault(); ACT.shotnav(L[(i + (e.key === 'ArrowLeft' ? L.length - 1 : 1)) % L.length][0]); render(); }
  else if (e.key === '+' || e.key === '=') lbZoom(d, 1.25); else if (e.key === '-') lbZoom(d, 0.8); else if (e.key === '0') { d.z = 1; lbApply(d); }
});
/* Create profile, Advanced: the same choices the profile's own Settings tab has, so a new profile
   can start the way the player wants it. Folded by default; nothing here is needed to make one. */
const jvLabel = (v) => v === '1.21.11' ? 'Java 25' : 'Java 21';
// 1.8.9 runs on Java 21 by default; a profile with the player's own mods starts on Java 8 (java189.rs).
// "Clean up memory at": 1.21.11's ZGC keeps the heap under this before it collects.
// Only on PCs with 8 GB or less (a row with nothing to do is hidden), or once a cap is already set.
function GcCapRow(p) {
  if (p.ver !== '1.21.11' || !((D.pcGb && D.pcGb <= 8) || p.gcCap > 0)) return '';
  const memMb = (+p.mem || 4) * 1024, auto = Math.round((D.pcGb && D.pcGb * 1024 >= 15000 ? memMb * 5 / 6 : Math.min(memMb * 5 / 6, 1536)) / 1024 * 10) / 10; // No 1.5 GB cap on 16 GB+ (launch.rs ROOMY_RAM_MB)
  const opts = [];
  for (let mb = 1024; mb <= memMb; mb += 512) opts.push(mb);
  if (p.gcCap > 0 && !opts.includes(p.gcCap)) opts.push(p.gcCap);
  opts.sort((a, b) => a - b);
  return `<div class="kv"><span class="t"><b>Clean up memory at</b><span>Lower values leave more RAM for other apps and clean up more often</span></span><select class="sel-in" id="pgccap" data-in="dirty"><option value="0" ${p.gcCap > 0 ? '' : 'selected'}>Automatic (${auto} GB)</option>${opts.map((mb) => `<option value="${mb}" ${mb === p.gcCap ? 'selected' : ''}>${mb / 1024} GB</option>`).join('')}</select></div>`;
}
const jvHint = (v, own) => v === '1.21.11' ? 'Experimental. Can give slower processors a few more frames. Java 25 downloads the first time you play.'
  : own ? `This profile has ${own === 1 ? 'one of your own mods' : own + ' of your own mods'}, so it starts on Java 8. Turn this on to run ${own === 1 ? 'it' : 'them'} on Java 21 anyway. It switches back to Java 8 if the game fails to start.`
  : 'Improves FPS and reduces stutters. Switches back to Java 8 if the game fails to start.';
// the new-profile switch: untouched, it is on for 1.8.9 and off for 1.21.11
const jnOf = (d, v) => !isBetaVer(v) && (d.jnew === undefined ? v === '1.8.9' : !!d.jnew);
// Beta Fabric versions this account may pick (live.js fills D.fabricVers from versionsByLoader.Fabric). They run
// on the Java their own version json asks for, so the new-profile Java switch is not shown for them.
const isBetaVer = (v) => v !== '1.8.9' && v !== '1.21.11';
const betaVers = () => (D.fabricVers || []).filter(isBetaVer);
function newProfAdv(d, v) {
  const mem = d.mem || 4, max = Math.max(4, Math.min(16, D.pcGb || 12));
  const head = `<button class="advh ${d.adv ? 'on' : ''}" data-a="npadv">${ic('sliders', 15)}<span>Advanced</span><small>${d.adv ? '' : `${mem} GB${d.full ? ' · fullscreen' : ''}${jnOf(d, v) ? ' · ' + jvLabel(v) : ''}${d.args ? ' · Java arguments' : ''}`}</small><span class="chev" style="${d.adv ? 'transform:rotate(180deg)' : ''}">${ic('down', 15)}</span></button>`;
  if (!d.adv) return head;
  return head + `<div class="advb ${once('npadv', 'ob-anim')}">
    <div class="slab"><label for="npmem">Memory</label><output id="npmemo">${mem} GB</output><input id="npmem" type="range" class="range" min="2" max="${max}" value="${mem}" style="--p:${((mem - 2) / (max - 2)) * 100}%" data-in="npmem"></div>
    <span class="advn">${D.pcGb ? `Your PC has ${D.pcGb} GB. ` : ''}4 GB suits most 1.8.9 setups; 6 GB or more for shaders on 1.21.11.</span>
    <div class="checkrow sm"><span class="t"><b>Start in fullscreen</b><span>Opens the game in fullscreen</span></span><button class="tog ${d.full ? 'on' : ''}" data-a="npflag" data-v="full" aria-label="Start in fullscreen"></button></div>
    ${isBetaVer(v) ? '' : `<div class="checkrow sm"><span class="t"><b>Run on ${jvLabel(v)}</b><span>${jvHint(v)}</span></span><button class="tog ${jnOf(d, v) ? 'on' : ''}" data-a="npflag" data-v="jnew" aria-label="Run on ${jvLabel(v)}"></button></div>`}
    <label class="advl">Extra Java arguments<input class="field" id="npargs" placeholder="Optional" value="${esc(d.args || '')}" data-in="npargs"></label></div>`;
}
function Dialog() {
  const d = S.dialog; if (!d) return '';
  const t = d.type, x = d.x;
  { const r5 = r5Dialog(d); if (r5 != null) return r5; }
  { const md = modDialog(d); if (md != null) return md; }
  { const cl = window.LIVE_CL ? window.LIVE_CL.dlg(d, dlgFrame, B) : null; if (cl != null) return cl; }
  switch (t) {
    case 'signin': {
      // Browser + paste: the official sign-in can only end on login.live.com's blank page, so the
      // person copies that page's address back here. signflow.rs account.pasteBegin / account.pasteUrl.
      if (d.step === 'paste') return dlgFrame(`<div class="dlg-ico">${ic('globe', 22)}</div><h2>Sign in with your browser</h2>
        <p>Sign in on the Microsoft page that opened. When the page goes blank, copy its address from your browser and paste it here.</p>
        <input id="sipastein" class="field" placeholder="https://login.live.com/oauth20_desktop.srf?code=..." autocomplete="off" spellcheck="false">
        ${d.pasteErr ? `<span style="color:var(--danger);font-size:13px">${esc(d.pasteErr)}</span>` : ''}
        <button class="btn ghost" style="align-self:flex-start" data-a="sipaste">Open the page again</button>`, B('ghost', 'Cancel', 'dlgclose') + B('pri', 'Sign in', 'sipastego'), 500);
      if (window.LIVE_SI && d.step && d.step !== 'start') {
        const si = window.LIVE_SI, bye = B('ghost', 'Cancel', 'sicancel');
        if (si.phase === 'code') return dlgFrame(`<div class="dlg-ico">${ic('lock', 22)}</div><h2>Enter this code to sign in</h2><p>Go to <b style="color:var(--fg)">${esc(si.url || 'microsoft.com/link')}</b> in your browser and enter this code.</p><div style="display:flex;gap:10px;align-items:center"><span class="num" style="flex:1;font-size:26px;font-weight:700;letter-spacing:.18em;padding:10px 14px;border-radius:10px;background:rgba(0,0,0,.3);border:1px solid var(--line);text-align:center">${esc(si.code || '')}</span>${B('', S.siCopied ? 'Copied' : 'Copy code', 'sicopy')}</div><span style="display:flex;gap:10px;align-items:center;color:var(--faint);font-size:13px"><span class="spin" style="width:14px;height:14px;border-width:2px"></span>Waiting for you to approve it…</span>`, bye, 460);
        if (si.phase === 'working') return dlgFrame(`<div class="dlg-ico"><span class="spin" style="width:22px;height:22px"></span></div><h2>Signing you in</h2><p>Approved. Checking your Minecraft profile…</p>`, '');
        if (si.phase === 'done') return dlgFrame(`<div style="display:flex;align-items:center;gap:14px">${si.head ? `<img class="head" src="${esc(si.head)}" style="width:56px;height:56px;border-radius:12px" alt="">` : ''}<div><h2>${si.already ? 'Already signed in' : 'Signed in as ' + esc(si.name)}</h2><p>${si.already ? esc(si.name) + ' was already on this PC. Its sign-in is fresh again.' : 'You can play now.'}</p></div></div>`, B('pri', 'Done', 'dlgclose'));
        if (si.phase === 'failed') return dlgFrame(`<div class="dlg-ico red">${ic('alert', 22)}</div><h2>Microsoft didn't finish the sign-in</h2><p>${esc(si.detail || 'The window closed before Microsoft confirmed your account. Try again, or sign in with your browser.')}</p>`, `${B('ghost', 'Use my browser', 'signstep', 'browser')}${B('pri', 'Try again', 'signstep', 'wait')}`);
        return dlgFrame(`<div class="dlg-ico"><span class="spin" style="width:22px;height:22px"></span></div><h2>Finish in the Microsoft window</h2><p>Sign in in the Microsoft window. This closes automatically when you’re done.</p>`, bye + B('', 'Use my browser', 'signstep', 'browser'));
      }
      if (d.step === 'wait') return dlgFrame(`<div class="dlg-ico"><span class="spin" style="width:22px;height:22px"></span></div><h2>Finish in the Microsoft window</h2><p>Sign in in the Microsoft window. This closes automatically when you’re done.</p>`, cancel);
      if (d.step === 'done') return dlgFrame(`<div style="display:flex;align-items:center;gap:14px"><img class="head" src="a/head/NovaRunner.png" style="width:56px;height:56px;border-radius:12px" alt=""><div><h2>Signed in as ${x === 'add' ? 'lantern_jay' : 'NovaRunner'}</h2><p>You can play now.</p></div></div>`, B('pri', 'Done', 'dlgclose'));
      if (d.step === 'err') return dlgFrame(`<div class="dlg-ico red">${ic('alert', 22)}</div><h2>Microsoft didn't finish the sign-in</h2><p>The window closed before Microsoft confirmed your account. Try again, or sign in with your browser.</p>`, `${B('ghost', 'Use my browser', 'signstep', 'wait')}${B('pri', 'Try again', 'signstep', 'wait')}`);
      return dlgFrame(`<img src="${markSrc()}" style="width:44px;height:44px" alt=""><h2>${x === 'add' ? 'Add another account' : 'Sign in to play'}</h2><p>Sign in with the Microsoft account that owns Minecraft: Java Edition.</p>
        <button class="ms-btn" data-a="signstep" data-v="wait"><svg width="20" height="20" viewBox="0 0 21 21"><rect width="10" height="10" fill="#f25022"/><rect x="11" width="10" height="10" fill="#7fba00"/><rect y="11" width="10" height="10" fill="#00a4ef"/><rect x="11" y="11" width="10" height="10" fill="#ffb900"/></svg>Sign in with Microsoft</button>
        <button class="btn ghost" style="align-self:center" data-a="signstep" data-v="browser">Use my web browser</button>
        <button class="btn ghost" style="align-self:center" data-a="sipaste">Sign in with my browser and paste the link</button>`, '', 440);
    }
    case 'optifineMissing': return dlgFrame(`<div class="dlg-ico">${ic('alert', 22)}</div><h2>OptiFine couldn’t be downloaded</h2><p>The game will start without it. Restart the game to try again.</p>`, B('pri', 'Got it', 'dlgclose'));
    case 'java8': {
      // pushed by the launcher when added mods move a default 1.8.9 profile from Java 21 to Java 8 (java189.rs)
      const mods = d.mods || [], shown = mods.slice(0, 4).map((m) => `<b style="color:var(--fg)">${esc(m.replace(/\.jar$/i, ''))}</b>`).join(', ') + (mods.length > 4 ? ` and ${mods.length - 4} more` : '');
      return dlgFrame(`<div class="dlg-ico">${ic('alert', 22)}</div><h2>Your profile was moved to Java 8</h2>
        <p>You added ${mods.length === 1 ? 'your own mod' : 'your own mods'}${shown ? ' (' + shown + ')' : ''}. Most 1.8.9 mods are made for Java 8, so this profile was moved from Java 21 to Java 8. Java 21 gives better FPS.</p>
        <div class="checkrow sm"><span class="t"><b>Keep Java 21</b><span>You can change this later in the profile's Settings.</span></span><button class="tog ${d.keep ? 'on' : ''}" data-a="j8keep" aria-label="Keep Java 21"></button></div>
        ${d.keep ? `<div style="display:flex;gap:10px;align-items:flex-start;padding:10px 12px;border-radius:10px;background:rgba(232,72,72,.1);box-shadow:inset 0 0 0 1px rgba(232,72,72,.3);font-size:12.5px;line-height:1.5;color:var(--fg)">${ic('alert', 16)}<span>Some mods may not work on Java 21. If the game crashes before the menu, the profile switches back to Java 8.</span></div>` : ''}`,
        B('pri', d.keep ? 'Keep Java 21' : 'Use Java 8', 'java8done'), 500);
    }
    case 'signout': return dlgFrame(`<div class="dlg-ico red">${ic('logout', 22)}</div><h2>Sign out of ${esc(x || ME().n)}?</h2><p>The account is removed from this PC. Your cosmetics, friends and playtime stay on your Sour Client account.</p>`, cancel + (window.sour ? B('danger solidd', 'Sign out', 'signoutok', x || ME().n) : B('danger solidd', 'Sign out', 'dlgok', 'Signed out of ' + (x || 'NovaRunner'))));
    case 'rename': { const p = prof(x); return dlgFrame(`<h2>Rename profile</h2><p>Only the name changes. Mods, worlds and settings are kept.</p><input id="renamein" class="field" value="${esc(p.name)}" autofocus>`, cancel + B('pri', 'Rename', 'dorename', p.id)); }
    case 'changePic': { const p = prof(x);
      // Every screenshot, ten at a time with arrows. This profile's own come first.
      const all = [...D.shots.filter((s) => s[1] === p.name), ...D.shots.filter((s) => s[1] !== p.name)], PER = 10;
      const pages = Math.max(1, Math.ceil(all.length / PER)), pg = Math.min(d.pg || 0, pages - 1);
      const nav = pages > 1 ? `<div class="picnav"><button class="ibtn" data-a="picpg" data-v="-1" ${pg ? '' : 'disabled'} title="Newer">${ic('left', 17, 2.2)}</button><span>${pg * PER + 1}–${Math.min(all.length, (pg + 1) * PER)} of ${all.length}</span><button class="ibtn" data-a="picpg" data-v="1" ${pg < pages - 1 ? '' : 'disabled'} title="Older">${ic('right', 17, 2.2)}</button></div>` : '';
      return dlgFrame(`<h2>Picture for ${esc(p.name)}</h2><p>Pick one of your screenshots or upload any image.</p><div class="picgrid ${once('picpg-' + pg, 'ob-anim')}">${all.slice(pg * PER, pg * PER + PER).map((s) => `<button data-a="dosetpic" data-v="${p.id}" data-x="${s[0]}" style="border-radius:10px;overflow:hidden;aspect-ratio:1;box-shadow:${(window.LIVE_PICSHOT ? window.LIVE_PICSHOT(p) : p.pic) === s[0] ? '0 0 0 2px var(--zest)' : 'inset 0 0 0 1px var(--line)'}">${im(shotSrc(s, 1), '', 'style="width:100%;height:100%;object-fit:cover"')}</button>`).join('')}</div>${nav}`, (p.icon ? B('ghost', ic('trash', 15) + 'Remove picture', 'picclear', p.id) : '') + B('', ic('upload', 15) + 'Upload image', 'picupload', p.id) + B('pri', 'Done', 'dlgclose'), 520); }
    case 'deleteProfile': { const p = prof(x || S.sel); return dlgFrame(`<div class="dlg-ico red">${ic('trash', 22)}</div><h2>Delete ${esc(p.name)}?</h2><p>This removes its ${p.mods} ${p.mods === 1 ? 'mod' : 'mods'}, its worlds and its screenshots from this PC. ${window.sour ? 'The folder is moved to the Recycle Bin.' : 'It can\'t be undone.'}</p><div class="checkrow"><span class="t"><b>Keep my screenshots</b><span>Moves them to the shared Screenshots folder first</span></span><button class="tog ${S.delDrop ? '' : 'on'}" data-a="delkeep"></button></div>`, cancel + B('danger solidd', 'Delete profile', 'dodelete', p.id)); }
    case 'newProfile': { const v = d.v || '1.8.9';
      // First step: bring mods or a setup along, or skip straight to a plain profile.
      if (!d.start) return dlgFrame(`<h2>New profile</h2><p>Start empty or bring mods and settings with you.</p>
        <div style="display:flex;flex-direction:column;gap:10px">${[['browse', 'search', 'Browse mods', 'Create the profile, then add mods from Modrinth and CurseForge'], ['modpack', 'layers', 'Import a modpack', 'A Modrinth .mrpack, or a Sour Client profile a friend shared'], ['import', 'download', 'Import from another client', 'Settings, servers and HUD layout from Lunar, Badlion or Feather']].map(([k, i, t, h]) => `<button class="gm-cta" data-a="npstart" data-v="${k}">${ic(i, 20)}<span class="t"><b>${t}</b><span>${h}</span></span>${ic('right', 18)}</button>`).join('')}</div>`,
        cancel + B('', 'Skip', 'npstart', 'fresh'), 500);
      return dlgFrame(`<h2>New profile</h2><p>Each profile has its own mods, worlds and settings.</p>
      <div class="verpick">${[['1.8.9', 'Forge', 'Hypixel, PvP and the full Sour Client mod set'], ['1.21.11', 'Fabric', 'Newest servers, Sodium and shaders']].map(([vv, l, h]) => `<button class="${v === vv ? 'on' : ''}" data-a="npver" data-v="${vv}"><span class="ver ${verCls(vv)}"><i></i>${l}</span><b>${vv}</b><span>${h}</span></button>`).join('')}${
        // Beta Fabric versions: a card only when this account or this machine was let in. The list is
        // the launcher's own (profiles.rs fabric_versions, via versionsByLoader), so the card and Play agree.
        betaVers().map((vv) => `<button class="beta ${v === vv ? 'on' : ''}" data-a="npver" data-v="${esc(vv)}"><span class="ver m"><i></i>Fabric · Beta</span><b>${esc(vv)}</b><span>The newest Minecraft, for testers. Things may break.</span></button>`).join('')}</div>
      <label style="display:flex;flex-direction:column;gap:6px;font-size:13px;font-weight:600;color:var(--mute)">Name<input class="field" id="npname" placeholder="${v === '1.8.9' ? 'Bedwars' : 'Survival'}" value="${esc(d.name || '')}" data-in="npname"></label>
      ${newProfAdv(d, v)}`, cancel + B('pri', 'Create profile', 'docreate'), 500); }
    case 'modpack': {
      if (d.busy) return dlgFrame(`<div class="dlg-ico">${ic('layers', 22)}</div><h2>Reading the pack</h2><p>Checking the pack before downloading.</p>`, cancel, 480);
      if (d.refused) return dlgFrame(`<div class="dlg-ico red">${ic('alert', 22)}</div><h2>This pack can't be imported</h2><p>${esc(d.refused)}</p>`, cancel + B('pri', 'Pick another', 'mpick'), 500);
      const bits = [`Minecraft ${esc(d.mc)} ${esc(d.loader)}`, `${d.mods} ${d.mods === 1 ? 'mod' : 'mods'}`];
      if (d.downloadMb) bits.push(`${d.downloadMb} MB to download`);
      const notes = (d.warnings || []).concat((d.skipped || []).length ? [`Left out: ${d.skipped.slice(0, 6).join(', ')}${d.skipped.length > 6 ? ` and ${d.skipped.length - 6} more` : ''}`] : []);
      return dlgFrame(`<div class="dlg-ico">${ic('layers', 22)}</div><h2>Import ${esc(d.packName || 'this pack')}${d.version ? ' ' + esc(d.version) : ''}</h2><p>${bits.join(' · ')}. It becomes a new profile of its own, and every download is checked against the pack.</p>
        <label style="display:flex;flex-direction:column;gap:6px;font-size:13px;font-weight:600;color:var(--mute)">Profile name<input class="field" id="mpname" value="${esc(d.name || '')}" data-in="mpname"></label>
        ${notes.length ? `<ul style="margin:0;padding-left:18px;color:var(--faint);line-height:1.55;font-size:12.5px">${notes.map((n) => `<li>${esc(n)}</li>`).join('')}</ul>` : ''}`,
        cancel + B('pri', 'Import', 'mpgo'), 520);
    }
    case 'discMode': {
      const k = S.dkSel || UIP.dk || 'def';
      const opt = (v, icon, t, d2) => `<button class="checkrow dmk-row ${k === v ? 'on' : ''}" data-a="dkpick" data-v="${v}"><span class="dmk-ico">${ic(icon, 18)}</span><span class="t"><b>${t}</b><span>${d2}</span></span><span class="cbox round ${k === v ? 'on' : ''}">${k === v ? ic('check', 13, 3) : ''}</span></button>`;
      return dlgFrame(`<h2>How do you want to add mods?</h2><p>You can change this at the top of Discover or in Settings.</p>
      <div class="dmk-list">${opt('def', 'layers', 'Pick default profiles', 'Pick the profiles your mods go to. Discover shows mods that work on them, and Add installs to all of them.')}
      ${opt('each', 'grid', 'Choose each time', 'Discover shows mods for all your profiles. When you press Add, you pick which profiles get it.')}</div>`,
        cancel + `<button class="btn pri" data-a="dkgo">Continue</button>`, 500);
    }
    case 'discInto': {
      const m = d.m, on = S.diSel || [], list = profSorted(PR()), fits = (id) => !d.fits || d.fits.includes(id);
      const row = (p) => { const inst = isInst(p, m), ok = fits(p.id) && !inst, t = ok && on.includes(p.id);
        return `<button class="checkrow dpk-row ${t ? 'on' : ''} ${ok ? '' : 'dim'}" ${ok ? `data-a="ditick" data-v="${p.id}"` : 'disabled'}><span class="cbox ${t ? 'on' : ''}">${t ? ic('check', 14, 3) : ''}</span>${im(pic(p, 1))}<span class="t"><b>${esc(p.name)}</b>${ver(p)}</span><span class="dpk-n">${inst ? 'Already added' : ok ? '' : 'Not made for ' + esc(p.ver + ' ' + (p.loader || ''))}</span></button>`; };
      const n = on.length;
      return dlgFrame(`<h2>Add ${esc(m)} to which profiles?</h2><p>Profiles it doesn’t support can’t be selected.</p>
      <div class="dpk-list">${list.map(row).join('')}</div>`,
        cancel + `<button class="btn pri" data-a="digo" ${n ? '' : 'disabled'}>${n > 1 ? 'Add to ' + n + ' profiles' : n ? 'Add to ' + esc(prof(on[0]).name) : 'Add'}</button>`, 480);
    }
    case 'discPick': {
      const on = S.discSel || [], list = profSorted(PR());
      return dlgFrame(`<h2>Which profiles should downloaded mods automatically be added to?</h2><p>A mod is only added to the profiles it is compatible with. Each mod shows which ones that is.</p><p style="margin-top:-6px"><button class="linkbtn" data-a="discmodeopen">Choose profiles each time</button></p>
      <div class="dpk-list">${list.map((p) => { const t = on.includes(p.id); return `<button class="checkrow dpk-row ${t ? 'on' : ''}" data-a="disctick" data-v="${p.id}"><span class="cbox ${t ? 'on' : ''}">${t ? ic('check', 14, 3) : ''}</span>${im(pic(p, 1))}<span class="t"><b>${esc(p.name)}</b>${ver(p)}</span>${p.mods != null ? `<span class="dpk-n">${p.mods} ${p.mods === 1 ? 'mod' : 'mods'}</span>` : ''}</button>`; }).join('')}</div>`,
        B('ghost', on.length === list.length ? 'Untick all' : 'Tick all', 'disctickall') + '<div style="flex:1"></div>' + B('ghost', 'Back', 'discmodeopen') + `<button class="btn pri" data-a="discgo" ${on.length ? '' : 'disabled'}>Show mods</button>`, 480);
    }
    case 'import': {
      const rows = window.LIVE_IMPORT ? window.LIVE_IMPORT() : [{ n: 'Lunar Client', h: '3 profiles · settings, keybinds, servers and HUD layout', avail: 1, on: 1, k: 'Lunar', profs: [{ id: 'a', label: 'Bedwars', on: true }, { id: 'b', label: 'Skywars', on: false }, { id: 'c', label: 'Practice', on: false }] }, { n: 'Badlion Client', h: 'Settings, keybinds, servers and HUD layout', avail: 1, on: 1, k: 'Badlion', profs: [] }, { n: 'Feather', h: 'Not installed', avail: 0, on: 0, k: '', profs: [] }];
      const bring = S.impBring = S.impBring || [true, true, true, true];
      return dlgFrame(`<h2>Import your setup</h2><p>Select the clients, then pick which profiles to import. Each one becomes a Sour Client profile. Your other clients are left as they are.</p>
      ${rows.map(impRow).join('')}
      <div class="imphd" style="margin-top:6px"><span>Also bring across</span></div>
      <div class="impbring">${['Game settings and keybinds', 'OptiFine settings', 'Server list', 'HUD layout'].map((l, i) => `<button class="checkrow sm" data-a="impbring" data-v="${i}"><span class="cbox ${bring[i] ? 'on' : ''}">${bring[i] ? ic('check', 13, 3) : ''}</span><span class="t"><b>${l}</b></span></button>`).join('')}</div>`,
        cancel + (window.LIVE_IMPORT ? B('pri', 'Import', 'doimport') : B('pri', 'Import', 'dlgok', 'Imported Lunar Client and Badlion Client')), 520);
    }
    /* Link Discord: opened by the notification a /link in the Discord sends. d.phase: load, ask, gone. */
    case 'dclink': {
      const who = d.user ? '@' + d.user : d.name || 'this Discord account', head = `<div class="dlg-ico">${ic('chat', 22)}</div><h2>Link Discord account</h2>`;
      if (d.phase === 'gone') return dlgFrame(`<div class="dlg-ico red">${ic('clock', 22)}</div><h2>${esc(d.title)}</h2><p>${esc(d.msg)}</p>`, B('pri', 'Close', 'dlgclose'));
      if (d.phase !== 'ask') return dlgFrame(`${head}<p>Loading request</p>`, cancel);
      return dlgFrame(`${head}<p>Enter the code from /link to connect <b>${esc(who)}</b> to <b>${esc(ME().n)}</b>. Your roles will sync to Discord.</p>
        <input id="dccode" class="field" placeholder="Code" maxlength="12" autocomplete="off" spellcheck="false" autofocus aria-label="Code"${d.err ? ' aria-invalid="true"' : ''}>
        ${d.err ? `<span class="ccerr" role="alert">${ic('alert', 14, 2.2)}${esc(d.err)}</span>` : ''}
        <p>Didn’t request this? Select Decline, or ignore it.</p>`, B('ghost', 'Decline', 'dcnotme') + `<button class="btn pri" data-a="dcconfirm" ${d.busy ? 'disabled' : ''}>${d.busy ? 'Linking' : 'Link'}</button>`);
    }
    case 'dcunlink': return dlgFrame(`<div class="dlg-ico red">${ic('chat', 22)}</div><h2>Unlink Discord account?</h2><p>Your synced roles will be removed in Discord.</p>`, cancel + B('danger solidd', 'Unlink', 'dcunlinkok'));
    case 'ntclear': return dlgFrame(`<div class="dlg-ico red">${ic('bell', 22)}</div><h2>Clear all notifications?</h2><p>Every notification is deleted from this account, on every PC.</p>`, cancel + B('danger solidd', 'Clear all', 'ntclearok'));
    case 'update': { const u = (window.LIVE_UPD || { ver: '1.1.13', next: '1.1.14', notes: ['Profile row along the bottom', 'Mods from Modrinth and CurseForge', 'Skins live inside Cosmetics'] }); return dlgFrame(`<div class="dlg-ico">${ic('download', 22)}</div><h2>Sour Client ${esc(u.next)} is ready</h2><p>It downloaded in the background. Restarting takes about five seconds.</p>${u.notes.length ? `<ul style="margin:0;padding-left:18px;color:var(--mute);line-height:1.6;font-size:13.5px">${u.notes.map((n) => `<li>${esc(n)}</li>`).join('')}</ul>` : ''}`, B('ghost', 'Later', 'dlgclose') + (window.LIVE_UPD ? B('pri', 'Restart now', 'updrestart') : B('pri', 'Restart now', 'dlgok', 'Sour Client restarts here'))); }
    case 'autoupdate': return dlgFrame(`<div class="dlg-ico">${ic('download', 22)}</div><h2>Updating to ${esc(d.next || 'the new version')}</h2><p>Sour Client installs it in <b class="num">${d.left}</b> ${d.left === 1 ? 'second' : 'seconds'} and reopens by itself.</p>`, B('ghost', 'Not now', 'autoupdnot') + B('pri', 'Update now', 'autoupdnow'));
    case 'updateToPlay':return window.LIVE_UPD ? dlgFrame(`<div class="dlg-ico">${ic('download', 22)}</div><h2>Update to play</h2><p>Sour Client ${esc(window.LIVE_UPD.next)} is ready. It installs first, then your game starts.</p>`, cancel + B('pri', 'Update and restart', 'updrestartplay')) : dlgFrame(`<div class="dlg-ico">${ic('download', 22)}</div><h2>Update to play</h2><p>Sour Client 1.1.14 fixes a problem that stops 1.8.9 from starting. Update first, then press Play again.</p><div class="track" style="width:100%"><i style="width:64%"></i></div><span style="font-size:12.5px;color:var(--faint)" class="num">Downloading 21.6 of 33.7 MB</span>`, cancel + B('pri', 'Update and restart', 'dlgok', 'Updating'));
    case 'stop': return dlgFrame(`<div class="dlg-ico red">${ic('stop', 20)}</div><h2>Stop ${esc(prof(x || S.sel).name)}?</h2><p>The game closes straight away. Unsaved singleplayer progress is lost.${RUNNING().length > 1 ? ' Your other game keeps running.' : ''}</p>`, B('ghost', 'Keep playing', 'dlgclose') + (RUNNING().length > 1 ? B('danger', 'Stop all ' + RUNNING().length, 'stopallask') : '') + B('danger solidd', 'Stop it', 'dostop'), RUNNING().length > 1 ? 500 : 460);
    case 'frConfirm': { const blk = d.k === 'block';
      if (d.k === 'close') return dlgFrame(`<div class="dlg-ico red">${ic('trash', 20)}</div><h2>Delete your chat with ${esc(x)}?</h2><p>The chat is removed for both of you. Either of you can start a new one.</p>`, B('ghost', 'Cancel', 'dlgclose') + B('danger solidd', 'Delete chat', 'dofr'));
      return dlgFrame(`<div class="dlg-ico red">${ic(blk ? 'lock' : 'x', 20)}</div><h2>${blk ? 'Block' : 'Remove'} ${esc(x)}?</h2><p>${blk ? esc(x) + ' is removed as a friend and can’t send you requests or messages. They aren’t notified. You can unblock them in Friends settings.' : esc(x) + ' is removed from your friends list. Your chat stays until it expires, and either of you can send a new request.'}</p>`,
        B('ghost', 'Cancel', 'dlgclose') + B('danger solidd', blk ? 'Block' : 'Remove friend', 'dofr')); }
    case 'stopAll': return dlgFrame(`<div class="dlg-ico red">${ic('stop', 20)}</div><h2>Stop all ${RUNNING().length} games?</h2><p>${RUNNING().map((id) => esc(prof(id).name)).join(' and ')} close straight away. Unsaved singleplayer progress is lost.</p>`, B('ghost', 'Keep playing', 'dlgclose') + B('danger solidd', 'Stop them all', 'dostopall'));
    case 'another': { const o = (d.others || []).map((id) => esc(prof(id).name)).join(' and ');
      return dlgFrame(`<div class="dlg-ico">${ic('layers', 20)}</div><h2>${o} is already running</h2><p>You can run ${esc(prof(x).name)} next to it, or close ${o} first. Two games at once use about twice the memory.</p>
        <div class="kv" style="padding:12px 0 0;border:0"><span class="t"><b>Always allow this</b><span>Settings, Run more than one game</span></span><button class="tog ${S.prefs.multi ? 'on' : ''}" data-a="pref" data-v="multi" aria-label="Run more than one game"></button></div>`,
        B('ghost', 'Cancel', 'dlgclose') + B('', 'Close ' + o + ' first', 'stopothers') + B('pri', 'Run both', 'runboth'), 540); }
    case 'crash': return dlgFrame(`<div class="dlg-ico red">${ic('alert', 22)}</div><h2>Minecraft closed unexpectedly</h2><p>g stopped 41 seconds after it opened. The log points at <b style="color:var(--fg)">Skytils 1.10.0</b>, which needs a newer NotEnoughUpdates.</p><div class="checkrow"><span class="t"><b>Turn off Skytils and try again</b><span>You can enable it again on the profile’s Mods tab</span></span></div>`, B('ghost', 'Copy crash report', 'toast', 'Crash report copied') + B('', 'Open log', 'toast', 'Opens the game log') + B('pri', 'Fix and play', 'dlgok', 'Skytils turned off. Starting g'), 500);
    case 'unsaved': return dlgFrame(`<h2>Save changes to ${esc(prof(S.detail || 'g').name)}?</h2><p>This profile has unsaved changes.</p>`, B('ghost', 'Discard', 'dodiscard') + B('', 'Keep editing', 'dlgclose') + B('pri', 'Save', 'dosave'));
    case 'deleteCloak': return dlgFrame(`<div style="display:flex;gap:16px;align-items:center"><img src="${ccImg(D.cloaks[x] ? x : 0)}" style="width:60px;height:96px;object-fit:cover;border-radius:8px" alt=""><div style="display:flex;flex-direction:column;gap:8px"><h2>Delete this cloak image?</h2><p>${esc(D.cloakNames[x] || '')} is removed from your saved cloaks.</p></div></div>`, cancel + (window.sour ? B('danger solidd', 'Delete', 'ccdel', x) : B('danger solidd', 'Delete', 'dlgok', 'Cloak image deleted')));
    case 'deleteSkin': return dlgFrame(`<h2>Delete the ${esc((D.skins[x] || D.skins[1]).n)} skin?</h2><p>It’s removed from your saved skins. Your current skin stays the same.</p>`, cancel + (window.sour ? B('danger solidd', 'Delete', 'skindel', x) : B('danger solidd', 'Delete', 'dlgok', 'Skin deleted')));
    case 'rmShotFolder': return dlgFrame(`<h2>Take ${esc(x)} off Screenshots?</h2><p>Its screenshots are hidden here. The files stay on your PC, and you can add the folder again.</p>`, cancel + (window.sour ? B('danger solidd', 'Take it off', 'shotrmf', esc(x)) : B('danger solidd', 'Take it off', 'dlgok', x + ' is off your screenshots')));
    case 'deleteShots': { const ids = S.shotSel || [], n = ids.length, few = ids.slice(0, 4).map((id) => D.shots.find((y) => y[0] === id)).filter(Boolean);
      return dlgFrame(`<div style="display:flex;gap:16px;align-items:center"><div class="shotstack">${few.map((s) => `<img src="${shotSrc(s, 1)}" alt="">`).join('')}</div><div style="display:flex;flex-direction:column;gap:8px"><h2>Delete ${n === 1 ? 'this screenshot' : `${n} screenshots`}?</h2><p>${n === 1 ? 'It moves' : 'They move'} to the Recycle Bin.</p></div></div>`, cancel + B('danger solidd', `Delete ${n}`, 'shotdelmany')); }
    case 'deleteShot': return dlgFrame(`<div style="display:flex;gap:16px;align-items:center"><img src="${D.shots.find((y) => y[0] === x) ? shotSrc(D.shots.find((y) => y[0] === x), 1) : shot((x || 'menu') + '-sq')}" style="width:80px;height:80px;object-fit:cover;border-radius:10px" alt=""><div style="display:flex;flex-direction:column;gap:8px"><h2>Delete this screenshot?</h2><p>It moves to the Recycle Bin.</p></div></div>`, cancel + (window.sour ? B('danger solidd', 'Delete', 'shotdel', x) : B('danger solidd', 'Delete', 'dlgok', 'Moved to the Recycle Bin')));
    case 'discRemove': { const ids = S.dialog.ids || [], one = ids.length === 1;
      return dlgFrame(`<h2>Remove ${esc(x)}?</h2><p>${one ? `This takes it out of ${esc(prof(ids[0]).name)}.` : `This takes it out of ${ids.slice(0, -1).map((id) => esc(prof(id).name)).join(', ')} and ${esc(prof(ids[ids.length - 1]).name)}.`} Your other profiles keep their copy.</p>`,
        cancel + B('danger solidd', 'Remove', 'dlgok', 'Removed ' + x)); }
    case 'removeMod': return dlgFrame(`<h2>Remove ${esc(x || 'this mod')}?</h2><p>The file is removed from this profile’s mods folder. Other profiles keep their copy.</p>`, cancel + B('danger solidd', 'Remove', 'dlgok', 'Removed ' + (x || 'the mod')));
    case 'restoreAll': return dlgFrame(`<div class="dlg-ico">${ic('reset', 22)}</div><h2>Restore every launcher setting?</h2><p>Resets launcher, game and appearance settings to default, including launcher size. Your profiles, accounts, mods and screenshots are kept.</p>`, cancel + B('pri', 'Restore', 'dorestoreall'), 470);
    case 'restore': return dlgFrame(`<h2>Restore default look?</h2><p>Resets background, glass, tint, vignette and accent to default.</p>`, cancel + B('pri', 'Restore', 'dorestore'));
    case 'goldUpsell': return dlgFrame(`${goldShow('u')}<h2>${d.why || 'That is part of Sour Gold'}</h2><p>Sour Gold supports the servers and the cosmetics team. All game features are free.</p>${perks()}<button class="btn ghost" style="align-self:flex-start;margin-left:-12px" data-a="dlg" data-v="redeem">${ic('gift', 15)}I have a code</button>`, B('ghost', 'Not now', 'dlgclose') + B('gold', 'See plans', window.sour ? 'openurl' : 'toast', window.sour ? 'https://sourclient.com/pricing' : 'Opens plans on sourclient.com'), 520);
    case 'redeem': {
      const st = d.step || 'enter';
      if (st === 'check') return dlgFrame(`<div class="dlg-ico gold"><span class="spin" style="width:22px;height:22px;border-top-color:var(--gold)"></span></div><h2>Checking ${esc(d.code)}</h2><p>One moment.</p>`, '');
      if (st === 'used') return dlgFrame(`<div class="dlg-ico red">${ic('alert', 22)}</div><h2>That code was already used</h2><p>Each account can use one creator code. This account already used <b style="color:var(--fg)">PIXELFOX</b> on 12 October. Gift codes still work.</p>`, B('', 'Try another code', 'redeemback') + B('pri', 'Done', 'dlgclose'));
      return dlgFrame(`<div class="dlg-ico gold">${ic('gift', 22)}</div><h2>Redeem a code</h2><p>Enter a gift code or a creator code. Creator codes give new Sour Gold accounts 3 days free.</p><input id="codein" class="field code-in" placeholder="Code" value="${esc(d.code || '')}" autocomplete="off"><span style="font-size:12px;color:var(--faint)">Try PIXELFOX for a trial, or OLD for an already used code.</span>`, cancel + B('gold', 'Redeem', 'doredeem'));
    }
    case 'shot': { const L = shotList(x), i = L.findIndex((s) => s[0] === x); const s = L[i]; if (!s) return ''; const z = d.z || 1;
      return `<div class="scrim ${S.closing ? 'out' : once('scrim', 'in')}" style="background:rgba(0,0,0,.82)" data-a="dlgclose"></div><div class="lb ${S.closing ? 'out' : once('lb', 'in')}"><div class="lb-img ${z > 1 ? 'zoomed' : ''}" data-lbimg>${im(shotSrc(s), '', `style="${lbTf(d)}"`)}</div>
      <div class="lb-bar"><div class="lb-side l"><button class="btn frost" data-a="${window.sour ? 'shotcopy' : 'toast'}" data-v="${window.sour ? s[0] : 'Image copied'}">${ic('copy', 15)}Copy</button><button class="btn frost" data-a="${window.sour ? 'shotreveal' : 'toast'}" data-v="${window.sour ? s[0] : 'Opens the folder'}">${ic('folder', 15)}Folder</button></div>
      <div class="lb-mid"><button class="btn frost" data-a="shotnav" data-v="${esc(L[(i + L.length - 1) % L.length][0])}" title="Previous (Left arrow)">${ic('left', 16)}</button><span class="lb-zoom frost"><button data-a="shotzoom" data-v="-1" title="Zoom out">${ic('minus', 15, 2.2)}</button><button class="lb-zv" data-a="shotzoom" data-v="0" title="Fit to the window">${Math.round(z * 100)}%</button><button data-a="shotzoom" data-v="1" title="Zoom in (or scroll)">${ic('plus', 15, 2.2)}</button></span><button class="btn frost" data-a="shotnav" data-v="${esc(L[(i + 1) % L.length][0])}" title="Next (Right arrow)">${ic('right', 16)}</button></div>
      <div class="lb-side r"><button class="btn frost" data-a="${window.sour ? 'shotopen' : 'toast'}" data-v="${window.sour ? s[0] : 'Opens in your photo viewer'}" ${tip('Open', 'In your photo viewer')}>${ic('ext', 15)}Open</button><button class="btn danger" data-a="dlg" data-v="deleteShot" data-x="${s[0]}">${ic('trash', 15)}</button></div></div>
      <div class="lb-meta">${esc(s[1])} · ${s[2]}${L.length > 1 ? ` · ${i + 1} of ${L.length}` : ''}</div><button class="btn frost lb-x" data-a="dlgclose" title="Close">${ic('x', 18, 2.4)}</button></div>`; }
  }
  return '';
}

/* ------------------------------------------------------------------ drawer */
/* Friends chat: emoji picker + :code suggestions, and Friends settings. */
const EMO_OLD = [['😀','grinning'],['😂','joy'],['🤣','rofl'],['😊','blush'],['🙂','slight_smile'],['😉','wink'],['😍','heart_eyes'],['😘','kissing_heart'],['😛','stuck_out_tongue'],['😜','zany'],['😎','sunglasses'],['🤩','star_struck'],['🥳','party'],['😏','smirk'],['😒','unamused'],['😔','pensive'],['😕','confused'],['😩','weary'],['🥺','pleading'],['😢','cry'],['😭','sob'],['😤','triumph'],['😡','rage'],['🤯','exploding_head'],['😳','flushed'],['🥶','cold_face'],['🥵','hot_face'],['😱','scream'],['🤔','thinking'],['🤫','shush'],['🙄','eyeroll'],['😴','sleeping'],['🤤','drool'],['🤢','nauseated'],['🤡','clown'],['💀','skull'],['👻','ghost'],['👽','alien'],['🤖','robot'],['💩','poop'],
  ['👍','thumbsup'],['👎','thumbsdown'],['👏','clap'],['🙌','raised_hands'],['🙏','pray'],['🤝','handshake'],['✌️','v'],['🤞','fingers_crossed'],['👌','ok_hand'],['🤙','call_me'],['💪','muscle'],['👀','eyes'],['🫡','salute'],['🤷','shrug'],['🤦','facepalm'],
  ['❤️','heart'],['🧡','orange_heart'],['💛','yellow_heart'],['💚','green_heart'],['💙','blue_heart'],['💜','purple_heart'],['🖤','black_heart'],['💔','broken_heart'],['💯','100'],['🔥','fire'],['✨','sparkles'],['⭐','star'],['⚡','zap'],['💥','boom'],['🎉','tada'],['🎁','gift'],['🏆','trophy'],['🥇','first_place'],['🎮','video_game'],['🕹️','joystick'],['⚔️','swords'],['🛡️','shield'],['🏹','bow'],['💎','gem'],['🪙','coin'],['🍋','lemon'],['🍉','watermelon'],['🍕','pizza'],['🍔','burger'],['🍿','popcorn'],['☕','coffee'],['🌙','moon'],['☀️','sun'],['🌈','rainbow'],['❄️','snowflake'],['🌊','ocean'],['🌲','tree'],['🐐','goat'],['🐸','frog'],['🐱','cat'],['🐶','dog'],['🦊','fox'],['🐉','dragon'],['✅','check'],['❌','cross'],['⚠️','warning'],['❓','question'],['💤','zzz'],['🗿','moai']];
// The picker carries the in-game table (emoji.js, generated from the game's emoji.txt: 1839 emoji in the game's eight
// categories). The old short list stays as a
// fallback and for its few aliases (:zany:, :party:) that older messages and group icons may use.
const EMO_CATS = window.EMO_CATS || [{ n: 'Emoji', icon: 'grinning', list: EMO_OLD }];
const EMO = (() => { const all = EMO_CATS.flatMap((c) => c.list), have = new Set(all.map((x) => x[1])); return all.concat(EMO_OLD.filter(([, c]) => !have.has(c))); })();
const EMO_CODE = Object.fromEntries(EMO.slice().reverse().map(([e, c]) => [c, e]));
// Search box on top, a category rail on the left, the grid in sections - the same layout as the in-game picker.
function EmoPicker(act, key) {
  const q = String(S.emoQ || '').trim().toLowerCase().replace(/^:|:$/g, '');
  const btn = ([e, c]) => `<button data-a="${act}" data-v="${act === 'emo' ? e : c}" title=":${c}:">${e}</button>`;
  const hits = q ? [...EMO.filter(([, c]) => c.startsWith(q)), ...EMO.filter(([, c]) => !c.startsWith(q) && c.includes(q))] : null;
  return `<div class="emo-pop ${once(key, 'in')}" data-emo><input class="field emo-q" data-in="emoQ" placeholder="Search emoji" value="${esc(S.emoQ || '')}" autocomplete="off">
    <div class="emo-body">${q ? '' : `<div class="emo-rail">${EMO_CATS.map((c, i) => `<button data-a="emocat" data-v="${i}" title="${esc(c.n)}">${EMO_CODE[c.icon] || '•'}</button>`).join('')}</div>`}
    <div class="emo-grid scroll" data-emogrid>${hits ? (hits.length ? hits.map(btn).join('') : '<p class="emo-none">No emoji match that.</p>') : EMO_CATS.map((c, i) => `<div class="emo-h" data-emocat="${i}">${esc(c.n)}</div>${c.list.map(btn).join('')}`).join('')}</div></div></div>`;
}
const EMO_FACE = { ':)': '🙂', ':D': '😀', ';)': '😉', ':(': '😔', ':P': '😛', '<3': '❤️' };
const emoExpand = (t) => t.replace(/:([a-z0-9_]+):/gi, (a, c) => EMO_CODE[c.toLowerCase()] || a).split(' ').map((w) => EMO_FACE[w] || w).join(' ');
function emoSuggest(t) {
  const m = /(^|\s):([a-z0-9_]{2,})$/i.exec(t || ''); if (!m) return null;
  const q = m[2].toLowerCase();
  const byLen = (a, b) => a[1].length - b[1].length;  // ":fi" -> fire before fingers_crossed
  const list = [...EMO.filter(([, c]) => c.startsWith(q)).sort(byLen), ...EMO.filter(([, c]) => !c.startsWith(q) && c.includes(q)).sort(byLen)].slice(0, 6);
  return list.length ? { start: m.index + m[1].length, list } : null;
}
const CHAT_SEED = [['them', 'yo you on?', '21:02', null, 'seed1'], ['me', 'ye one sec, picking a profile', '21:03', null, 'seed2'], ['them', 'hypixel bedwars, party up', '21:03', null, 'seed3'], ['them', 'did the new cosmetics page come out yet', '21:04', null, 'seed4']];
const chatLog = (n) => (S.chats[n] = S.chats[n] || (window.LIVE_FR ? [] : CHAT_SEED.map((m) => m.slice())));
/* What the in-game chat has too: reply to a message, mute, group icon.
   A log row is [who, text, time, state, id, quote]; quote = {n, t} when the message answers another. */
const bubH = (who, t, at, st, id, rq, grouped) => `<div class="bw ${who === 'me' ? 'me' : ''} ${grouped ? 'grouped' : ''}"><div class="bub ${who === 'me' ? 'me' : ''}" title="${st === 'failed' ? 'Not sent' : at}"${st ? ' style="opacity:.5"' : ''}>${rq ? `<span class="bq"><b>${esc(rq.n)}</b>${esc(rq.t)}</span>` : ''}${esc(t)}</div>${id && !st ? `<button class="brep" data-a="chatreply" data-v="${esc(id)}" title="Reply">${ic('reply', 15, 2.1)}</button>` : ''}</div>`;
const replyName = (who) => who === 'me' ? 'You' : who === 'them' ? (S.chatWith || '') : who;
let MUTED = (() => { try { return JSON.parse(localStorage.getItem('sour.frMuted') || '[]'); } catch (e) { return []; } })();
const isMuted = (k) => MUTED.includes(k);
const muteKey = () => (S.chatGroup ? 'g:' + S.chatGroup : 'n:' + S.chatWith);
const grpIcon = (g, s = 17) => (g && g.icon && EMO_CODE[g.icon]) ? `<span class="grp-emo" style="font-size:${s}px">${EMO_CODE[g.icon]}</span>` : ic('users', s);
function ChatCompose(f) {
  const sug = emoSuggest(S.chatDraft);
  const rq = S.replyTo;
  return `<div class="cmp">
    ${rq ? `<div class="cmp-rep">${ic('reply', 14, 2.1)}<span class="t">Replying to <b>${esc(rq.n)}</b><span>${esc(rq.t)}</span></span><button class="ibtn" data-a="chatreplyx" title="Cancel reply">${ic('x', 15)}</button></div>` : ''}
    ${S.grpIconOpen ? EmoPicker('grpiconset', 'grpicon') : ''}
    ${sug ? `<div class="emo-sug">${sug.list.map(([e, c], i) => `<button class="${i === 0 ? 'on' : ''}" data-a="emosug" data-v="${c}"><span>${e}</span>:${c}:</button>`).join('')}<span class="k">Tab</span></div>` : ''}
    ${S.emojiOpen ? EmoPicker('emo', 'emopop') : ''}
    <button class="ibtn ${S.emojiOpen ? 'on' : ''}" data-a="emotog" title="Emoji">${ic('smile', 19)}</button>
    <input class="field" id="chatin" data-in="chat" maxlength="500" placeholder="Message ${esc(f.n)}" value="${esc(S.chatDraft)}" autocomplete="off">
    <button class="btn pri icon" data-a="chatsend" title="Send" ${S.chatDraft.trim() ? '' : 'disabled'}>${ic('send', 17)}</button></div>`;
}
function FrSettings() {
  const st = S.frSet;
  const row = (k, b, h) => `<div class="kv fr-kv"><span class="t"><b>${b}</b><span>${h}</span></span><button class="tog ${st[k] ? 'on' : ''}" data-a="frset" data-v="${k}" aria-label="${b}"></button></div>`;
  return `<div class="scroll " style="flex:1;padding:0 18px 18px">
    ${row('showServer', 'Show my server', 'Friends can see which server you’re on. LAN addresses are hidden.')}
    ${row('allowRequests', 'Accept friend requests', 'When off, nobody can send you requests. You can still send them.')}
    ${row('appearOffline', 'Appear offline', 'Friends see you as offline. You still get messages.')}
    ${window.LIVE_FR ? '' : row('sound', 'Message sound', 'A short sound when a message arrives while the launcher is open.')}
    <div class="fr-sec" style="padding:18px 0 6px">Blocked, ${S.blocked.length}</div>
    ${S.blocked.length ? S.blocked.map((n) => `<div class="fr" style="padding:6px 0;cursor:default">${head(n)}<span class="t"><b>${n}</b><span>${window.LIVE_FR ? esc(window.LIVE_FR.blockedLine(n)) : 'Blocked 3 days ago'}</span></span><button class="btn sm ghost" data-a="unblock" data-v="${n}">Unblock</button></div>`).join('')
      : '<span style="font-size:12.5px;color:var(--faint)">Nobody. Blocking someone removes them as a friend. They aren’t notified.</span>'}
    <p style="font-size:12px;color:var(--faint);line-height:1.5;margin:18px 0 10px">Messages are kept for ${window.LIVE_FR ? window.LIVE_FR.days() : 30} days, then deleted. Staff can only read a chat if someone in it reports it.</p>
    <button class="btn sm ghost" data-a="${window.LIVE_FR ? 'openurl' : 'toast'}" data-v="${window.LIVE_FR ? 'https://sourclient.com/content-policy.html' : 'Opens sourclient.com/content-policy'}">Chat rules ${ic('ext', 13)}</button></div>`;
}
function Drawer() {
  if (!S.drawer) return '';
  const cls = S.drawerOut ? 'out' : once('drawer', 'in') || (dvSwitch ? 'vin' : '');
  const gearBtn = `<button class="ibtn" data-a="frsettings" title="Friends settings">${ic('gear', 18)}</button>`;
  const closeBtn = `<button class="ibtn" data-a="drawerclose" title="Close">${ic('x', 18)}</button>`;
  if (S.frView === 'settings') return `<div class="drawer ${cls}"><div class="dr-h"><button class="back" data-a="frlist">${ic('left', 16, 2.2)}${S.chatWith ? esc(S.chatWith) : 'Friends'}</button>${closeBtn}</div>
    <h3 style="font-size:18px;font-weight:800;padding:0 18px 6px">Friends settings</h3>${FrSettings()}</div>`;
  if (S.frView === 'grpnew') return GrpNew(cls, closeBtn);
  if (S.chatGroup) return GrpChat(cls, gearBtn, closeBtn);
  if (S.chatWith) { const isFr = D.friends.some((y) => y.n === S.chatWith), f = D.friends.find((y) => y.n === S.chatWith) || (window.LIVE_FR && window.LIVE_FR.peer(S.chatWith)) || D.friends[0];
    const log = chatLog(f.n); let last = '';
    const lastMine = log.length && log[log.length - 1][0] === 'me';
    return `<div class="drawer ${cls}"><div class="dr-h"><button class="back" data-a="chatback">${ic('left', 16, 2.2)}Friends</button><span style="display:flex;gap:2px">${gearBtn}${closeBtn}</span></div>
      <div class="fr" style="cursor:default;position:relative"><span class="on-dot ${f.on === 2 ? 'idle' : ''}">${head(f.n)}</span><span class="t">${frName(f.n)}<span>${esc(f.st)}</span></span>${f.join ? `<button class="btn sm pri" data-a="joinfriend" data-v="${esc(f.n)}">Join</button>` : ''}${isFr ? '' : frReqBtn(f.n)}<button class="ibtn ${S.chatMenu ? 'on' : ''}" data-a="chatmenu" title="More">${ic('dots', 18)}</button>
        ${S.chatMenu ? `<div class="menu in chatmenu" data-chatmenu><button class="mi" data-a="grpwith">${ic('users', 16)}Make a group with ${esc(f.n)}</button><button class="mi" data-a="${window.LIVE_FR ? 'openurl' : 'toast'}" data-v="${window.LIVE_FR ? 'https://sourclient.com/player.html?u=' + encodeURIComponent(f.n) : 'Opens ' + f.n + ' on sourclient.com'}">${ic('ext', 16)}View profile</button><div class="msep"></div>
          <button class="mi" data-a="frmute">${ic(isMuted('n:' + f.n) ? 'bell' : 'belloff', 16)}${isMuted('n:' + f.n) ? 'Unmute' : 'Mute'}</button>${isFr ? `<button class="mi" data-a="frconfirm" data-v="remove">${ic('x', 16)}Remove friend</button>` : `<button class="mi" data-a="frconfirm" data-v="close">${ic('trash', 16)}Delete chat</button>`}<button class="mi red" data-a="frconfirm" data-v="block">${ic('lock', 16)}Block</button><button class="mi red" data-a="reportchat">${ic('flag', 16)}Report chat…</button></div>` : ''}</div>
      <div class="chat scroll ">${window.LIVE_FR ? '' : '<div class="day"><span>Today</span></div>'}${log.map(([who, t, at, st, id, rq]) => { if (who === 'day') { last = ''; return `<div class="day"><span>${esc(t)}</span></div>`; } if (who === 'sys') { last = ''; return `<div class="sysl">${esc(t)}</div>`; } const g = who === last; last = who; return bubH(who, t, at, st, id, rq, g); }).join('')}
        ${lastMine ? `<span class="seen">${window.LIVE_FR ? esc(window.LIVE_FR.dmSeen(f.n)) : 'Sent ' + log[log.length - 1][2]}</span>` : ''}</div>
      ${ChatCompose(f)}</div>`; }
  return FrList(cls, gearBtn, closeBtn);
}

/* ------------------------------------------------------------------ onboarding + tour */
const OB = ['Sign in', 'Updates', 'Terms', 'Public profile', 'Your game', 'Bring your setup'];
function Onboarding() {
  const i = S.ob, o = S.obs;
  let main = '', next = B('pri', 'Continue', 'obnext'), back = i > 0 ? B('ghost', 'Back', 'obback') : '<span></span>';
  if (i === 0) {
    main = `<h2>Sign in to play</h2><p>Sign in with the Microsoft account that owns Minecraft: Java Edition.</p><div class="grow">${o.si === 'done' ? `<div class="checkrow"><img class="head" src="${o.who && o.who.head ? esc(o.who.head) : 'a/head/NovaRunner.png'}" style="width:44px;height:44px;border-radius:10px" alt=""><span class="t"><b>Signed in as ${esc(o.who ? o.who.n : 'NovaRunner')}</b><span>Minecraft: Java Edition</span></span><span style="color:var(--zest-txt)">${ic('check', 20, 2.6)}</span></div>`
      : o.si === 'wait' ? `<div class="checkrow"><span class="spin"></span><span class="t"><b>${o.code ? 'Enter ' + esc(o.code) + ' at microsoft.com/link' : 'Finish in the Microsoft window'}</b><span>This continues automatically</span></span></div><button class="btn ghost" style="align-self:center" data-a="sicancel">Cancel</button>` : `${o.si === 'failed' ? `<div class="checkrow"><span class="dlg-ico red" style="width:38px;height:38px">${ic('alert', 18)}</span><span class="t"><b>Microsoft didn't finish the sign-in</b><span>${esc(o.err || 'Try again, or use your web browser.')}</span></span></div>` : ''}<button class="ms-btn" data-a="obsign"><svg width="20" height="20" viewBox="0 0 21 21"><rect width="10" height="10" fill="#f25022"/><rect x="11" width="10" height="10" fill="#7fba00"/><rect y="11" width="10" height="10" fill="#00a4ef"/><rect x="11" y="11" width="10" height="10" fill="#ffb900"/></svg>Sign in with Microsoft</button><button class="btn ghost" style="align-self:center" data-a="obsign" data-v="browser">Use my web browser</button>`}</div>`;
    if (o.si !== 'done') next = `<button class="btn pri" disabled>Continue</button>`;
  } else if (i === 1) main = `<h2>Updates</h2><p>Sour Client updates automatically.</p><div class="grow">${o.upd ? (window.LIVE_OB && S.hasUpdate ? `<div class="checkrow"><span class="dlg-ico" style="width:38px;height:38px">${ic('download', 20)}</span><span class="t"><b>Sour Client ${esc(window.LIVE_UPD.next)} is ready</b><span>It installs the next time Sour Client starts</span></span></div>` : `<div class="checkrow"><span class="dlg-ico" style="width:38px;height:38px">${ic('check', 20, 2.6)}</span><span class="t"><b>You're on the newest version</b><span>Sour Client ${esc(window.LIVE_UPD ? window.LIVE_UPD.ver : '1.1.13')}</span></span></div>`) : `<div class="checkrow"><span class="spin"></span><span class="t"><b>Checking for updates</b><span>Checking sourclient.com for updates</span></span></div>`}</div>`;
  else if (i === 2) { main = `<h2>Before you start</h2><p>Please read and accept the terms to use Sour Client. You also need to own Minecraft: Java Edition.</p><div class="grow">${[['Terms of Use', 'https://sourclient.com/terms'], ['Privacy Policy', 'https://sourclient.com/privacy'], ['Minecraft EULA', 'https://www.minecraft.net/en-us/eula']].map(([n, u]) => `<button class="checkrow" data-a="${window.LIVE_OB ? 'oblink' : 'toast'}" data-v="${window.LIVE_OB ? u : 'Opens ' + n}"><span class="t"><b>${n}</b></span>${ic('ext', 16)}</button>`).join('')}
      <button class="checkrow" style="background:none;box-shadow:none;padding-left:2px" data-a="obterms"><span class="cbox ${o.terms ? 'on' : ''}">${o.terms ? ic('check', 14, 3) : ''}</span><span class="t"><b>I have read and accept these</b></span></button></div>`; if (!o.terms) next = `<button class="btn pri" disabled>Continue</button>`; }
  else if (i === 3) main = `<h2>Your public profile</h2><p>sourclient.com has a players page. You choose whether you are on it and what it shows. Change this any time in Settings.</p><div class="grow" style="gap:6px">${[['on', 'Appear on the players page', 'Others can look you up by name'], ['playtime', 'Playtime', 'Hours you have played'], ['cosmetics', 'Cosmetics', 'What you own and wear']].map(([k, n, h]) => `<div class="checkrow"><span class="t"><b>${n}</b><span>${h}</span></span><button class="tog ${S.pub[k] ? 'on' : ''}" data-a="pub" data-v="${k}"></button></div>`).join('')}</div>`;
  else if (i === 4) { const g = o.games || { '1.8.9': true }; main = `<h2>Which profiles should we make first?</h2><p>Pick the versions to create profiles for. You can make more profiles any time.</p><div class="grow"><div class="verpick">${[['1.8.9', 'Forge', 'Hypixel, Bedwars, PvP servers. The full Sour Client mod set.'], ['1.21.11', 'Fabric', 'The newest servers and singleplayer, with Sodium and shaders.']].map(([v, l, h]) => `<button class="${g[v] ? 'on' : ''}" data-a="obgame" data-v="${v}"><span style="display:flex;justify-content:space-between;align-items:center"><span class="ver ${verCls(v)}"><i></i>${l}</span><span class="cbox ${g[v] ? 'on' : ''}">${g[v] ? ic('check', 14, 3) : ''}</span></span><b>${v}</b><span>${h}</span></button>`).join('')}</div></div>`; }
  else { main = `<h2>Import your setup</h2><p>We found other clients on this PC. Pick what to copy. Your other clients are left as they are.</p><div class="grow" style="gap:6px">${window.LIVE_IMPORT ? window.LIVE_IMPORT().map(impRow).join('') : [['Lunar Client', '3 profiles, keybinds, 2 resource packs'], ['Badlion Client', '2 profiles, keybinds']].map(([n, h]) => `<div class="checkrow"><span class="cbox on">${ic('check', 14, 3)}</span><span class="t"><b>${n}</b><span>${h}</span></span></div>`).join('')}</div>`;
    next = B('ghost', 'Skip', 'obdone', 'skip') + B('pri', 'Import and start playing', 'obdone', 'import'); back = B('ghost', 'Back', 'obback'); }
  if (o.last != null && i === o.last && !(i === 2 && !o.terms)) next = B('pri', 'Done', 'obdone');
  return `<div class="ob">${splash()}<div class="ob-card ${once('obcard', 'in')}">
    <aside class="ob-side"><div class="brand"><img src="${markSrc()}" alt=""><span><b>SOUR</b> CLIENT</span></div>
      <div class="ob-steps">${OB.map((n, k) => `<div class="${k < i ? 'done' : k === i ? 'cur' : ''}"><i>${k < i ? ic('check', 12, 3) : k + 1}</i>${n}</div>`).join('')}</div>
      <span style="margin-top:auto;font-size:12px;color:var(--faint);line-height:1.5">You can change all of this later in Settings.</span></aside>
    <div class="ob-main"><div class="${once('obstep' + i, 'ob-anim')}" style="display:flex;flex-direction:column;gap:14px;flex:1">${main}</div><div class="ob-f">${back}<span style="display:flex;gap:8px">${next}</span></div></div>
  </div></div>`;
}
const TOUR = [
  ['rail', 'Pick what to play', 'Your profiles are along the bottom. Each has its own version, mods and memory. The coloured tag shows the version.'],
  ['play', 'Then press Play', 'Play starts the selected profile. Progress shows next to it while Minecraft loads.'],
  ['board', 'Your home', 'Friends, playtime and quick join. Sour Gold members can move, resize, add and remove these.'],
  ['nav-profiles', 'Profiles', 'Add mods from Modrinth and CurseForge. Right-click a profile to rename it, change its picture or delete it.'],
  ['nav-cosmetics', 'Cosmetics and skins', 'Wear wings, cloaks, hats and more, make a custom cloak and change your Minecraft skin.'],
  ['nav-playtime', 'Playtime', 'Your play sessions by day, server and profile.'],
  ['nav-screenshots', 'Screenshots', 'F2 screenshots from all your profiles.'],
  ['friends', 'Friends', 'See who’s online, chat and join their server.'],
  ['bell', 'Notifications', 'Friend requests, messages and updates. Use the flag next to it to report a player or a cloak.'],
  ['acct', 'Your account', 'Switch accounts, open Settings or sign out. You can replay this tour in Settings > About.'],
];
function Tour() {
  if (S.tour == null) return '';
  return `<div id="tour" style="position:absolute;inset:0;z-index:45"><div class="tour-hole" id="thole"></div><div class="tour-card" id="tcard">
    <span style="font-size:12px;color:var(--zest-txt);font-weight:700">${S.tour + 1} of ${TOUR.length}</span><h3>${TOUR[S.tour][1]}</h3><p>${TOUR[S.tour][2]}</p>
    <div class="tour-f"><div class="tdots">${TOUR.map((_, k) => `<i class="${k === S.tour ? 'on' : ''}"></i>`).join('')}</div><span style="display:flex;gap:6px">${B('ghost sm', 'Skip', 'tourend')}${B('pri sm', S.tour === TOUR.length - 1 ? 'Finish' : 'Next', 'tournext')}</span></div></div></div>`;
}
/* The spotlight hole. Measured only once, it came out too wide and too low: the step could be measured while the
   bottom bar or a page was still sliding in (an entrance transform moves the box), and the rail's own box runs the
   whole width up to Play. So the hole is the union of what is really drawn inside the target (cards, buttons), and
   it is measured again every frame for a moment after each step and on resize, until the layout has settled. */
function tourBox(el) {
  const kids = [...el.children].filter((c) => c.offsetWidth && c.offsetHeight && getComputedStyle(c).visibility !== 'hidden');
  if (!kids.length || !el.matches('[data-tour="rail"], [data-tour="board"]')) return rel(el);
  let x0 = 1e9, y0 = 1e9, x1 = -1e9, y1 = -1e9;
  kids.forEach((c) => { const r = rel(c); x0 = Math.min(x0, r.x); y0 = Math.min(y0, r.y); x1 = Math.max(x1, r.x + r.w); y1 = Math.max(y1, r.y + r.h); });
  return { x: x0, y: y0, w: x1 - x0, h: y1 - y0 };
}
let tourStep = null, tourUntil = 0;
function tourTrack() {
  if (S.tour !== tourStep) { tourStep = S.tour; tourUntil = performance.now() + 1100; }
  if (S.tour == null) return;
  const tick = () => { if (S.tour == null) return; placeTour(true); if (performance.now() < tourUntil) requestAnimationFrame(tick); };
  requestAnimationFrame(tick);
}
window.addEventListener('resize', () => { if (S.tour != null) { tourUntil = performance.now() + 400; tourTrack(); } });
function placeTour(fromTrack) {
  if (S.tour == null) return;
  if (!fromTrack) tourTrack();
  const el = win.querySelector(`[data-tour="${TOUR[S.tour][0]}"]`), hole = win.querySelector('#thole'), card = win.querySelector('#tcard');
  if (!el || !hole) return;
  const r = tourBox(el), pad = 6;
  Object.assign(hole.style, { left: r.x - pad + 'px', top: r.y - pad + 'px', width: r.w + pad * 2 + 'px', height: r.h + pad * 2 + 'px' });
  const below = r.y + r.h / 2 < 440, ch = card.offsetHeight || 190;
  let left = Math.max(14, Math.min(W - 344, r.x + r.w / 2 - 165));
  let top = below ? r.y + r.h + 18 : r.y - ch - 18;
  if (!below && top < 70) top = 70;
  if (top + ch > H - 18 || top < 70) { top = Math.max(70, Math.min(H - 18 - ch, r.y + 24)); left = r.x > 360 ? r.x - 344 : Math.min(W - 344, r.x + r.w + 14); }
  card.style.left = left + 'px'; card.style.top = top + 'px';
}

/* ------------------------------------------------------------------ patch the DOM in place, so the navbar selector does not glitch
   render() used to replace the whole window with innerHTML. Every click rebuilt every element, so the
   hovered card lost :hover until the mouse moved, spinners restarted, CSS transitions never ran (a new
   element has no "before"), and images and blurs were re-made: the flicker on the nav, the cloak list
   and the cards. morph() keeps every element that is still there and only changes what differs.
   Elements are matched by data-key / data-flip when they have one, otherwise by tag in order.
   - Motion leftovers (.mghost exit copies, [data-inj] glide pills) are never touched.
   - An inline style set by script survives until the markup's own style string changes.
   - Entry classes (once()) stay on for 1.5 s after an element is born, so a re-render cannot cut an
     entrance short; if the markup asks for one again on an older element it is restarted. */
const ENTER_CLS = ['in', 'vin', 'enter', 'slidein', 'ob-anim', 'fromR', 'fromL', 'blurin', 'barin'];
const ENTER_SET = new Set(ENTER_CLS), JS_CLS = new Set(['has-pill', 'has-ring', 'dragging', 'over']);
const mKey = (n) => n.nodeType === 1 ? (n.getAttribute('data-key') || n.getAttribute('data-flip') || null) : null;
const mSame = (a, b) => a.nodeType === b.nodeType && (a.nodeType !== 1 || a.tagName === b.tagName);
const mSkip = (c) => c.nodeType === 1 && (c.classList.contains('mghost') || c.hasAttribute('data-inj'));
const bornAt = (o) => { for (let e = o; e && e !== win; e = e.parentNode) if (e._born) return e._born; return 0; };
let mRemoved = [], mNow = 0;
function morphClass(o, n) {
  const want = n.getAttribute('class') || '', nc = new Set(want.split(/\s+/).filter(Boolean));
  const young = mNow - bornAt(o) < 1500, restart = [];
  o.classList.forEach((c) => {
    if (JS_CLS.has(c)) nc.add(c);
    else if (ENTER_SET.has(c)) { if (nc.has(c)) restart.push(c); else if (young) nc.add(c); }
  });
  if (restart.length && young) restart.length = 0;           // still its first entrance: leave it running
  const s = [...nc].join(' ');
  if ((o.getAttribute('class') || '') !== s) { if (s) o.setAttribute('class', s); else o.removeAttribute('class'); }
  if (restart.length) { restart.forEach((c) => o.classList.remove(c)); void o.offsetWidth; restart.forEach((c) => o.classList.add(c)); o._born = mNow; }
}
function morphAttrs(o, n) {
  for (const { name } of [...o.attributes]) if (!n.hasAttribute(name) && name !== 'style') o.removeAttribute(name);
  for (const { name, value } of [...n.attributes]) {
    if (name === 'class') continue;
    if (name === 'style') { if (o._ms !== value) { o.setAttribute('style', value); o._ms = value; } continue; }
    if (o.getAttribute(name) !== value) o.setAttribute(name, value);
  }
  if (!n.hasAttribute('style') && o._ms != null) { o.removeAttribute('style'); o._ms = null; }
  morphClass(o, n);
  if (o.tagName === 'INPUT') {
    const v = n.getAttribute('value') ?? '';
    if (o !== document.activeElement && o.value !== v) o.value = v;
    if (o.type === 'checkbox' || o.type === 'radio') o.checked = n.hasAttribute('checked');
  }
}
function morphNode(o, n) {
  if (o.nodeType !== 1) { if (o.nodeValue !== n.nodeValue) o.nodeValue = n.nodeValue; return; }
  morphAttrs(o, n);
  if (o.tagName === 'SELECT') { if (o._mh !== n.innerHTML) { o.innerHTML = n.innerHTML; o._mh = n.innerHTML; } return; }
  if (o.tagName === 'TEXTAREA') return;                       // keep what was typed
  morphKids(o, n);
}
function morphKids(op, np) {
  const old = [...op.childNodes].filter((c) => !mSkip(c));
  const keyed = new Map(), loose = [];
  old.forEach((c) => { const k = mKey(c); if (k) keyed.set(k, c); else loose.push(c); });
  const used = new Set(), out = [];
  let li = 0;
  np.childNodes.forEach((nn) => {
    const k = mKey(nn);
    let m = null;
    if (k) { m = keyed.get(k) || null; if (m && !mSame(m, nn)) m = null; if (m) keyed.delete(k); }
    else if (li < loose.length && mSame(loose[li], nn)) m = loose[li++];
    if (m) { used.add(m); out.push([m, nn]); } else out.push([null, nn]);
  });
  old.forEach((c) => { if (!used.has(c)) { op.removeChild(c); if (c.nodeType === 1) mRemoved.push(c); } });
  const real = (c) => { while (c && mSkip(c)) c = c.nextSibling; return c; };
  let cur = real(op.firstChild);
  out.forEach(([m, nn]) => {
    if (m) { morphNode(m, nn); if (m === cur) cur = real(m.nextSibling); else op.insertBefore(m, cur); }
    else { const fresh = nn; if (fresh.nodeType === 1) { fresh._born = mNow; [fresh, ...fresh.querySelectorAll('[style]')].forEach((e) => { if (e.hasAttribute('style')) e._ms = e.getAttribute('style'); }); } op.insertBefore(fresh, cur); }
  });
}
function morph(root, html) {
  const t = document.createElement('template'); t.innerHTML = html;
  mRemoved = []; mNow = performance.now();
  // the template's nodes are moved out while walking, so walk a static copy of the list
  const frag = document.createDocumentFragment(); [...t.content.childNodes].forEach((c) => frag.appendChild(c));
  morphKids(root, frag);
  return mRemoved;
}

/* ------------------------------------------------------------------ motion
   Runs around every render(). Because render() now patches in place, CSS transitions (toggles, hover,
   colours) run by themselves. On top of that:
   - FLIP: anything with data-flip="family-key" whose box moved glides from its old spot to its new
     one; a new key in a family already on screen scales in; one that left fades out where it was.
   - One glide pill per .nav / .tabs / .seg and one glide ring for the selected bottom-bar card. They
     are the SAME element across renders (data-inj, which morph leaves alone), moved between buttons.
   - Exit copies (.mghost) for menus, popovers, toasts, launch cards, the edit tray and the bottom bar,
     and the old page fades out under the new one.
   - Spinners share one clock, so one that is created or moved never starts its turn from zero.
   Only transform and the element's OWN opacity are animated: an ancestor's opacity would stop every
   card inside it from blurring. The marker class is mghost, NOT ghost: .ghost
   is also the grey button style, and a .ghost rule here would make those buttons unclickable. */
const REDUCED = matchMedia('(prefers-reduced-motion: reduce)').matches;
const EASE_OUT = 'cubic-bezier(.22,1,.36,1)', EASE_SPRING = 'cubic-bezier(.34,1.32,.5,1)';
const GHOSTS = ['.menu', '.gear-pop', '.emo-pop', '.emo-sug', '.toast', '.lpop', '.tray', '.bottom', '.bbody > .bpick'];
const EXIT_FAMS = new Set(['w', 'shot', 'mc', 'prof', 'ap', 'cct', 'heat']);
let motionPage = null;
const fam = (k) => k.split('-')[0];
function motionCapture() {
  if (REDUCED) return null;
  const flips = new Map(), rects = new Map(), fams = new Set();
  win.querySelectorAll('[data-flip]').forEach((el) => {
    if (el.closest('.mghost')) return;
    const r = el.getBoundingClientRect(), k = el.dataset.flip;
    flips.set(el, { k, rr: rel(el) }); rects.set(k, r); fams.add(fam(k));
  });
  const ghosts = new Map();
  win.querySelectorAll(GHOSTS.map((g) => g + ':not(.mghost)').join(',')).forEach((el) => ghosts.set(el, rel(el)));
  const page = win.querySelector('.content > .page:not(.mghost)');
  const scrolls = page ? [page, ...page.querySelectorAll('[data-sk], .scroll')].map((e) => [e, e.scrollTop]).filter((x) => x[1] > 0) : [];
  return { flips, rects, fams, ghosts, scrolls };
}
function stripEnter(root) {
  [root, ...root.querySelectorAll('*')].forEach((n) => { if (n.classList) ENTER_CLS.forEach((c) => n.classList.remove(c)); });
}
function ghostAt(el, r, to, ms) {
  stripEnter(el); el.classList.add('mghost');
  Object.assign(el.style, { position: 'absolute', left: r.x + 'px', top: r.y + 'px', width: r.w + 'px', height: r.h + 'px', margin: '0', right: 'auto', bottom: 'auto', transform: 'none', transition: 'none' });
  win.appendChild(el);
  el.animate([{ opacity: 1, transform: 'none' }, { opacity: 0, transform: to }], { duration: ms, easing: 'ease-in', fill: 'forwards' }).finished.then(() => el.remove(), () => el.remove());
}
const ownAnims = (el) => el.getAnimations().filter((a) => !(window.CSSAnimation && a instanceof CSSAnimation) && !(window.CSSTransition && a instanceof CSSTransition) && a.effect && a.effect.target === el);
const offOf = (el) => [el.offsetParent, el.offsetLeft, el.offsetTop, el.offsetWidth, el.offsetHeight];
const sameOff = (a, b) => a && b && a.every((v, i) => v === b[i]);
function placeInj(group, target, cls, key) {
  let el = group.querySelector(':scope > * > .' + cls);
  if (!target) { if (el) el.remove(); return; }
  if (!el) { el = document.createElement('i'); el.className = cls; el.setAttribute('data-inj', ''); el.dataset.flip = key; }
  el.dataset.flip = key;
  if (el.parentNode !== target) target.appendChild(el);
}
function syncSpinners(root) {
  root.querySelectorAll('.spin').forEach((sp) => sp.getAnimations().forEach((a) => { if (a.startTime !== 0) try { a.startTime = 0; } catch (_) {} }));
}
function motionPlay(b, removed) {
  const pageChanged = motionPage !== null && motionPage !== S.page;
  motionPage = S.page;
  syncSpinners(win);
  win.querySelectorAll('.nav, .tabs, .seg').forEach((g, i) => {
    if (g.closest('.mghost')) return;
    const on = g.querySelector(':scope > button.on');
    const key = g.classList.contains('nav') ? 'pill-nav' : 'pill-' + S.page + (g.closest('.dlg') ? 'dlg' : '') + '.' + g.className.split(' ')[0] + '.' + i;
    placeInj(g, on, 'tabpill', key); g.classList.toggle('has-pill', !!on);
  });
  const rail = win.querySelector('.rail:not(.mghost)');
  if (rail) { const on = rail.querySelector(':scope > .pcard.on'); placeInj(rail, on, 'selring', 'pill-rail'); rail.classList.toggle('has-ring', !!on); }
  if (!b) return;
  // 1) FLIP: moves, resizes, enters
  win.querySelectorAll('[data-flip]').forEach((el) => {
    if (el.closest('.mghost')) return;
    const k = el.dataset.flip;
    if (pageChanged && k !== 'pill-nav') return;
    const run = ownAnims(el), off = offOf(el);
    if (run.length && sameOff(el._off, off)) return;           // still gliding to the same place: let it finish
    el._off = off;
    const was = b.rects.get(k);
    run.forEach((a) => a.cancel());
    const now = el.getBoundingClientRect();
    if (was) {
      const dx = (was.left + was.width / 2 - now.left - now.width / 2) / SC, dy = (was.top + was.height / 2 - now.top - now.height / 2) / SC;
      const sx = was.width / (now.width || 1), sy = was.height / (now.height || 1);
      const resized = Math.abs(sx - 1) > .02 || Math.abs(sy - 1) > .02;
      if (Math.abs(dx) < .5 && Math.abs(dy) < .5 && !resized) return;
      const pill = k.startsWith('pill');
      if (pill || resized) {
        el.animate([{ transform: `translate(${dx}px, ${dy}px) scale(${sx}, ${sy})` }, { transform: 'none' }], { duration: pill ? 360 : 440, easing: EASE_OUT });
        if (!pill) el.animate([{ opacity: .6 }, { opacity: 1 }], { duration: 300, easing: 'ease-out' });
      } else {
        // the bounce is a fixed few pixels past the end, not a share of the distance: a spring easing
        // threw a widget that crossed the board 50px past its edge, so a scrollbar appeared
        // and the widget was clipped at the section edge
        const d = Math.hypot(dx, dy), o = Math.min(7, d * .05) / (d || 1);
        el.animate([{ transform: `translate(${dx}px, ${dy}px)`, easing: 'cubic-bezier(.25,.8,.4,1)' }, { transform: `translate(${-dx * o}px, ${-dy * o}px)`, offset: .72, easing: 'cubic-bezier(.45,0,.55,1)' }, { transform: 'none' }],
          { duration: 500 });
      }
    } else if (b.fams.has(fam(k)) && !k.startsWith('pill')) {
      el.animate([{ opacity: 0, transform: 'scale(.94)', easing: EASE_OUT }, { opacity: 1, transform: 'scale(1.006)', offset: .75 }, { opacity: 1, transform: 'none' }], { duration: 380 });
    }
  });
  // 2) exits
  const ghostTo = (el) => el.matches('.toast') || el.matches('.lpop') ? 'translateX(18px)' : el.matches('.bottom') ? 'translateY(30px)' : 'translateY(-4px) scale(.97)';
  const famsNow = new Set([...win.querySelectorAll('[data-flip]')].map((e) => fam(e.dataset.flip)));
  removed.forEach((node) => {
    if (node.matches('.page')) {
      if (!pageChanged) return;
      const host = win.querySelector('.content'); if (!host) return;
      stripEnter(node); node.classList.add('mghost', 'mghost-page'); host.prepend(node);
      b.scrolls.forEach(([e, t]) => { if (node.contains(e)) e.scrollTop = t; });
      node.animate([{ opacity: 1, transform: 'none' }, { opacity: 0, transform: 'translateY(-6px)' }], { duration: 190, easing: 'ease-in', fill: 'forwards' }).finished.then(() => node.remove(), () => node.remove());
      return;
    }
    const gs = [node, ...node.querySelectorAll(GHOSTS.join(','))].filter((e) => b.ghosts.has(e));
    if (gs.length) { gs.forEach((e) => ghostAt(e, b.ghosts.get(e), ghostTo(e), e.matches('.bottom') ? 220 : 170)); return; }
    if (pageChanged) return;
    [node, ...node.querySelectorAll('[data-flip]')].forEach((e) => {
      const f = b.flips.get(e); if (!f || !EXIT_FAMS.has(fam(f.k)) || !famsNow.has(fam(f.k))) return;
      ghostAt(e, f.rr, 'scale(.94)', 200);
    });
  });
}

/* ------------------------------------------------------------------ shell */
function Bg() {
  const night = S.bg === 'night' && !S.bgUrl;
  const inner = S.ob == null && S.page !== 'home';
  return `<div class="bg ${night ? 'night' : ''} ${inner ? 'inner ' + once('bginner', 'blurin') : ''}" style="${night ? '' : `background-image:url(${S.bgUrl ? S.bgUrl : 'a/bg/' + S.bg + '.jpg'})`}"></div><div class="bg-grade"></div><div class="bg-dim"></div><div class="bg-vig"></div>`;
}
function Page() {
  switch (S.page) {
    case 'home': return `<div data-key="pg-home" class="page ${once('pg-home', 'enter')}">${Home()}</div>`;
    case 'profiles': return Profiles();
    case 'cosmetics': return Cosmetics();
    case 'playtime': return Playtime();
    case 'screenshots': return Screenshots();
    case 'settings': return Settings();
    case 'creator': return window.LIVE_CREATOR ? window.LIVE_CREATOR.page(once) : '';
    case 'gamelog': return window.LIVE_GLOG ? window.LIVE_GLOG.page(once) : '';
    case 'changelog': return window.LIVE_CL ? window.LIVE_CL.page(once) : '';
    case 'discover': return Discover();
  }
  return '';
}
function Shell() {
  const home = S.page === 'home';
  return `${Top()}<main class="content ${home ? '' : 'full'}">${Page()}</main>${home ? Bottom() : ''}${LaunchPop()}`;
}
function edgeFade(sc) {
  const s = sc.getBoundingClientRect(), F = 44, more = sc.scrollTop + sc.clientHeight < sc.scrollHeight - 1;
  sc.querySelectorAll('.w, .tray').forEach((w) => {
    const r = w.getBoundingClientRect(), top = (s.top - r.top) / SC, bot = (s.bottom - r.top) / SC, h = r.height / SC;
    const cutT = sc.scrollTop > 1 && top > -F && top < h, cutB = more && bot < h + F && bot > 0;
    const m = cutT || cutB ? `linear-gradient(180deg, ${cutT ? `transparent ${top}px, #000 ${top + F}px` : '#000 0px'}, ${cutB ? `#000 ${bot - F}px, transparent ${bot}px` : '#000 100%'})` : '';
    w.style.webkitMaskImage = w.style.maskImage = m;
  });
}
/* Switching view inside the friends drawer (list, a chat, a group, settings, new group) moves like the drawer and
   the in-game mods screen: the old view leaves in 200 ms ease-in (fade + 16 px), the new one enters
   in 240 ms ease-out (fade + 20 px). The old view is a copy laid over the drawer; .mghost keeps morph off it. */
let dvKey = null, dvSwitch = false;
const drawerView = () => (S.drawer && !S.drawerOut ? S.frView || (S.chatGroup ? 'g:' + S.chatGroup : S.chatWith ? 'c:' + S.chatWith : 'list') : null);
function dvLeave() {
  const was = dvKey, now = drawerView(); dvKey = now;
  if (!was || !now || was === now) return false;
  const dr = win.querySelector('.layer > .drawer:not(.mghost)'); if (!dr) return false;
  const g = dr.cloneNode(true);
  g.className = 'drawer dvghost mghost'; g.removeAttribute('data-key');
  g.querySelectorAll('[id],[data-key],[data-a]').forEach((e) => { e.removeAttribute('id'); e.removeAttribute('data-key'); e.removeAttribute('data-a'); });
  g.style.cssText = `top:${dr.offsetTop}px;left:${dr.offsetLeft}px;right:auto;bottom:auto;width:${dr.offsetWidth}px;height:${dr.offsetHeight}px`;
  dr.parentNode.appendChild(g); setTimeout(() => g.remove(), 220);
  return true;
}
function render() {
  const sk = {}; win.querySelectorAll('[data-sk]').forEach((e) => { sk[e.dataset.sk] = e.scrollTop; });
  const ae = document.activeElement, aid = ae && ae.id && win.contains(ae) ? ae.id : null, sel = aid && 'selectionStart' in ae ? [ae.selectionStart, ae.selectionEnd] : null;
  const motion = motionCapture();
  dvSwitch = dvLeave();
  curK = new Set();
  const removed = morph(win, Bg() + (S.ob != null ? Onboarding() : Shell()) + `<div class="layer" data-key="layer">${S.ob == null ? Drawer() + Menu() + Tour() : ''}${Dialog()}${S.toast ? `<div class="toast ${S.toast.warn ? 'warn' : ''} ${S.toast.act ? 'act' : ''} ${once('toast' + S.toast.k, 'in')}" data-key="toast${S.toast.k}"${S.toast.act ? ` role="button" tabindex="0" data-a="${S.toast.act.a}" data-v="${esc(S.toast.act.v)}"` : ''}>${S.toast.act ? ic(S.toast.act.ico, 17) : ic(S.toast.warn ? 'alert' : 'check', 17, S.toast.warn ? 2.1 : 2.6)}${S.toast.act ? `<span class="t"><b>${esc(S.toast.t)}</b><span>${esc(S.toast.act.sub)}</span></span>` : esc(S.toast.t)}</div>` : ''}</div>`);
  // The toast sits under the launch notification cards when they show (both live top right).
  if (S.toast) { const lp = document.querySelector('.lpops'); document.documentElement.style.setProperty('--toast-top', (lp && lp.offsetHeight ? 74 + lp.offsetHeight + 10 : 74) + 'px'); }
  prevK = curK;
  if (dvSwitch) { const d = win.querySelector('.layer > .drawer'); if (d) d._born = mNow; }
  const bd = win.querySelector('[data-sk="board"]'); if (bd) { if (!bd._ef) { bd._ef = 1; bd.addEventListener('scroll', () => edgeFade(bd), { passive: true }); } requestAnimationFrame(() => edgeFade(bd)); }
  const sg = win.querySelector('[data-sk="shots"]'); if (sg && !sg._pg) { sg._pg = 1; sg.addEventListener('scroll', () => { if (S.page !== 'screenshots' || !sg.querySelector('.smore')) return; if (sg.scrollTop + sg.clientHeight > sg.scrollHeight - 600) { S.shotN = (S.shotN || shotPage()) + shotPage(); render(); } }, { passive: true }); }
  win.querySelectorAll('[data-sk]').forEach((e) => { if (sk[e.dataset.sk] != null && e.scrollTop !== sk[e.dataset.sk]) e.scrollTop = sk[e.dataset.sk]; });
  if (aid) { const n = win.querySelector('#' + aid); if (n && n !== document.activeElement) { n.focus(); try { if (sel) n.setSelectionRange(sel[0], sel[1]); } catch (_) {} } }
  else { const af = win.querySelector('.dlg [autofocus]'); if (af) { af.focus(); try { af.select(); } catch (_) {} } }
  applyVars(); placeTour(); fitChips(); placeMenu(); if (sdrop && !win.contains(sdrop.sel)) closeSdrop();
  motionPlay(motion, removed);
  if (HOOK.afterRender) HOOK.afterRender();
}
function applyVars() {
  const st = win.style;
  st.setProperty('--frost-a', (S.frost / 100).toFixed(2)); st.setProperty('--frost-blur', S.fblur + 'px'); st.setProperty('--tint', (S.tint / 100).toFixed(2));
  st.setProperty('--vignette', (S.vig / 100).toFixed(2)); st.setProperty('--dim', (S.dim / 100).toFixed(2)); st.setProperty('--bgblur', S.bgblur + 'px');
  // One accent, three uses: the colour itself fills buttons and dots, a lighter
  // shade of it is the hover, and a readable shade (lightness at least 47%, #087815 -> about #2FC24A) is used for green text on the glass.
  const [ah, as, al] = hexHsl(S.accent || ACCENT0), hx = (h, s2, l) => { const k = (n) => (n + h / 30) % 12, a2 = s2 * Math.min(l, 1 - l), f = (n) => Math.round(255 * (l - a2 * Math.max(-1, Math.min(k(n) - 3, 9 - k(n), 1)))).toString(16).padStart(2, '0'); return '#' + f(0) + f(8) + f(4); };
  st.setProperty('--zest', S.accent); st.setProperty('--zest-hi', hx(ah, as, Math.min(1, al + .05))); st.setProperty('--zest-txt', hx(ah, Math.min(as, .62), Math.max(al, .47)));
  st.setProperty('--zest-ink', al < .42 ? '#FFFFFF' : '#06130A'); st.setProperty('--zest-wash', 'rgba(255,255,255,.07)');
}
const rel = (el) => { const r = el.getBoundingClientRect(), w = win.getBoundingClientRect(); return { x: (r.left - w.left) / SC, y: (r.top - w.top) / SC, w: r.width / SC, h: r.height / SC }; };
const ptr = (e) => { const w = win.getBoundingClientRect(); return { x: (e.clientX - w.left) / SC, y: (e.clientY - w.top) / SC }; };

/* ------------------------------------------------------------------ actions */
const focusChat = () => { const i = win.querySelector('#chatin'); if (i) { i.focus(); i.setSelectionRange(i.value.length, i.value.length); } };
const chatBottom = () => { const c = win.querySelector('.chat'); if (c) c.scrollTop = c.scrollHeight; };
function closeDetail() { if (!S.detail || S.detailOut) return; S.detailOut = true; render(); setTimeout(() => { S.detail = null; S.detailOut = false; S.browse = false; S.modPick = null; render(); }, 300); }
let toastT = 0;
// act {a, v, sub, ico}: a card that can be clicked (runs ACT[a](v)) stays up 12 s, long enough to reach it.
function toast(t, warn, act) { S.toast = { t, k: Date.now(), warn: !!warn, act: act || null }; clearTimeout(toastT); toastT = setTimeout(() => { S.toast = null; render(); }, act ? 12000 : 2400); }
function openDlg(type, extra = {}) { S.menu = null; S.closing = false; S.dialog = Object.assign({ type }, extra); }
function closeDlg(after) { if (!S.dialog) return; if (S.dialog.st && HOOK.standingClosed) { const st = S.dialog.st; S.dialog.st = null; HOOK.standingClosed(st); } S.closing = true; render(); setTimeout(() => { S.dialog = null; S.closing = false; if (after) after(); render(); }, 170); }
function closeDrawer() { S.drawerOut = true; render(); setTimeout(() => { S.drawer = null; S.drawerOut = false; S.chatWith = null; render(); }, 200); }
function go(v) {
  const [p, sub] = v.split(':');
  if (S.page === 'profiles' && S.dirty && p !== 'profiles') { openDlg('unsaved', { then: v }); return; }
  const wasDisc = S.page === 'discover';
  // Changing page closes the friends drawer. It leaves with its own motion.
  if (S.drawer && !S.drawerOut && p !== S.page) { S.drawerOut = true; setTimeout(() => { S.drawer = null; S.drawerOut = false; S.chatWith = null; render(); }, 200); }
  S.page = p; S.menu = null; S.detail = null; S.browse = false; S.modPick = null; S.gear = false; S.editing = false; S.ptAll = false; S.shotSel = null;
  if (wasDisc || p === 'discover') S.inst = {};
  // Discover is the mod browser on a page of its own: it works on S.detail like the one inside a profile,
  // so the profile it installs to is put there, and ACT.browse runs the first search (live.js wraps it).
  if (p === 'discover') discEnter();
  if (p === 'cosmetics' && sub) S.cosTab = sub === 'cloak' && !gold() ? 'wardrobe' : sub;
  if (p === 'settings' && sub) S.setSec = sub;
}
const launchT = {};
function startLaunch(id = S.sel, force = false, server = null) {
  if (HOOK.startLaunch) return HOOK.startLaunch(id, force, server);
  if (RUN(id)) return;
  const others = RUNNING();
  if (others.length && !S.prefs.multi && !force) { openDlg('another', { x: id, others }); render(); return; }
  S.runs[id] = { i: 0, p: 0 }; S.popHidden[id] = false; render();
  clearInterval(launchT[id]);
  launchT[id] = setInterval(() => {
    const L = S.runs[id]; if (!L || L === 'run') { clearInterval(launchT[id]); return; }
    L.p += 0.07 + Math.random() * 0.05;
    if (L.p >= 1) { L.p = 0; L.i++; }
    if (L.i >= STEPS.length) { clearInterval(launchT[id]); S.runs[id] = 'run'; render(); setTimeout(() => { if (S.runs[id] === 'run' && !S.popHidden[id]) { S.popHidden[id] = true; render(); } }, 1600); return; }
    win.querySelectorAll(`[data-run="${id}"]`).forEach((e) => { morph(e, statusHTML(id)); syncSpinners(e); });
  }, 120);
}
function stopRun(id) { if (HOOK.stopRun) return HOOK.stopRun(id); clearInterval(launchT[id]); delete S.runs[id]; delete S.popHidden[id]; }

const ACT = {
  go: (v) => go(v),
  pick: (v) => { S.sel = v; S.menu = null; },
  pin: (v, el, e) => { if (e) e.stopPropagation(); const on = pinned(v); S.pins = on ? S.pins.filter((x) => x !== v) : [...S.pins, v]; if (S.menu && S.menu.type === 'prof') S.menu = null; toast(on ? prof(v).name + ' unpinned' : prof(v).name + ' pinned to the bottom bar'); },
  // A second click on a starting Play cancels it - but not the second half of a double-click (S.playAt).
  play: () => { if (RUN() === 'run') openDlg('stop', { x: S.sel }); else if (!RUN()) { S.playAt = Date.now(); startLaunch(); } else if (Date.now() - (S.playAt || 0) > 700) ACT.launchcancel(S.sel); },
  launchcancel: (v) => { const L = RUN(v); if (!L || L === 'run' || L.stopping) return; stopRun(v); if (!HOOK.stopRun) toast('Launch cancelled'); },
  stopask: (v) => { openDlg('stop', { x: v }); },
  stopallask: () => { closeDlg(() => { openDlg('stopAll'); }); return false; },
  dostopall: () => { const n = RUNNING().length; closeDlg(() => { RUNNING().forEach(stopRun); toast('Stopped ' + n + ' games'); }); return false; },
  runboth: () => { const id = S.dialog.x, srv = S.dialog.srv; const on = () => closeDlg(() => { startLaunch(id, true, srv); toast('Run more than one game is enabled. You can change this in Settings.'); });
    if (HOOK.setMulti && !S.prefs.multi) { HOOK.setMulti(true).then(on, (e) => toast(e)); return false; } S.prefs.multi = true; on(); return false; },
  stopothers: () => { const id = S.dialog.x, srv = S.dialog.srv; closeDlg(() => { RUNNING().forEach(stopRun); setTimeout(() => startLaunch(id, true, srv), 1500); }); return false; },
  playp: (v) => { S.sel = v; S.menu = null; startLaunch(); },
  lpopx: (v) => { S.popHidden[v] = true; },
  dostop: () => { const id = S.dialog.x || S.sel; closeDlg(() => { stopRun(id); toast(prof(id).name + ' stopped'); }); return false; },
  open: (v) => { S.page = 'profiles'; S.detail = v; S.browse = false; S.dTab = 'mods'; S.menu = null; },
  closedetail: () => { if (S.dirty) { openDlg('unsaved', { then: 'profiles' }); return; } closeDetail(); return false; },
  dtab: (v) => { S.dTab = v; },
  // Profile right-click > Settings: open the profile as Open does (live.js wraps ACT.open to load it),
  // then land on its Settings tab instead of Mods.
  psettings: (v, el, e) => { const r = ACT.open(v, el, e); S.dTab = 'settings'; return r; },
  savep: () => { S.dirty = false; toast('Saved ' + prof(S.detail).name); },
  modsrc: (v) => { S.modSrc = v; },
  browse: (v, el) => { if (el && el.closest('[data-a="install"]')) return false; S.browse = true; S.modPick = v || null; if (S.keepQ) S.keepQ = false; else S.modQ = ''; },
  browseclose: () => { S.mbNet = null; S.cfHold = false; S.browseOut = true; render(); setTimeout(() => { S.browse = false; S.browseOut = false; S.modPick = null; render(); }, 300); return false; },
  modcat: (v) => { S.modCat = v; },
  modsort: (v) => { S.modSort = v; },
  modpick: (v) => { S.modPick = v || null; },
  install: (v, el, e) => { if (e) e.stopPropagation(); S.inst[v] = 'busy'; setTimeout(() => { S.inst[v] = 'done'; toast(v + ' added to ' + prof(S.detail).name); render(); }, 1100); },
  ptall: () => { if (S.page !== 'playtime') go('playtime'); S.ptAll = true; S.menu = null; },
  ptallback: () => { S.ptAll = false; },
  impbring: (v) => { S.impBring = S.impBring || [true, true, true, true]; S.impBring[+v] = !S.impBring[+v]; },
  pkfold: (v) => { S.pkOpen = S.pkOpen || {}; const k = S.detail + '/' + v; S.pkOpen[k] = !S.pkOpen[k]; },
  modtog: (v, el) => { el.classList.toggle('on'); return false; },
  delkeep: (v, el) => { S.delDrop = !S.delDrop; el.classList.toggle('on', !S.delDrop); return false; },
  ctxbtn: (v, el, e) => { const p = ptr(e); openMenu('prof', p.x - 200, p.y + 10, { id: v, fy: p.y - 10 }); },
  menu: (v, el) => {
    if (S.menu && S.menu.type === v) { S.menu = null; return; }
    const r = rel(el);
    if (v === 'account') openMenu(v, r.x + r.w - 290, r.y + r.h + 8, { w: 290, fy: r.y - 8 });
    else if (v === 'notifs') openMenu(v, r.x + r.w - 360, r.y + r.h + 8, { w: 360, fy: r.y - 8 });
    else if (v === 'allprof') openMenu(v, r.x - 380, H - 104 - 8 - (Math.min(532, Math.ceil((PR().length + 1) / 2) * 76 - 6) + 66), { w: 520, up: true });
    else if (v === 'morecats') openMenu(v, r.x, r.y + r.h + 6, { w: 200, fy: r.y - 6 });
    else if (v === 'proflay') openMenu(v, r.x + r.w - 220, r.y + r.h + 6, { w: 220, fy: r.y - 6 });
    else if (v === 'discprof') openMenu(v, r.x + r.w - 280, r.y + r.h + 6, { w: 280, fy: r.y - 6 });
  },
  closemenu: () => { S.menu = null; },
  pview: (v) => { UIP.pv = v; saveUIP(); },
  // Discover: install to another profile. The list is searched again for that profile's version and loader.
  // The search carries over, so the box and the list agree.
  discto: (v) => { S.menu = null; if (v === S.discP) return; S.discP = v; S.discPs = [v]; S.detail = v; S.modPick = null; S.inst = {}; S.keepQ = true; ACT.browse(); },
  // Discover's profile screen
  disctick: (v) => { const a = S.discSel || (S.discSel = []), i = a.indexOf(v); if (i >= 0) a.splice(i, 1); else a.push(v); },
  disctickall: () => { S.discSel = S.discSel && S.discSel.length === PR().length ? [] : profSorted(PR()).map((p) => p.id); },
  discgo: () => { const sel = S.discSel || []; if (!sel.length) return false;
    const same = S.browse && sel.length === discTicked().length && sel.every((id) => discTicked().includes(id));
    S.discPs = sel.slice(); UIP.dl = sel.slice(); saveUIP(); closeDlg();
    if (!same) { S.inst = {}; S.keepQ = true; discBrowse(); } return false; },
  discchange: () => { S.menu = null; S.discSel = discTicked().slice(); openDlg('discPick'); },
  // Installed -> Remove (Discover and Get mods): asks first, and names every profile it leaves.
  discrm: (v, el, e) => { if (e) e.stopPropagation(); const m = (MODS[prof(S.detail).ver] || []).find((x) => x.n === v) || mByName(v); const ids = m ? discFits(m).filter((id) => isInst(prof(id), v) && !isBund(prof(id), v)) : [];
    if (!ids.length) { delete S.inst[v]; toast(v + ' is already gone'); return; } openDlg('discRemove', { x: v, ids }); },
  setgo: (v) => { const [sec, at] = v.split(':'); go('settings:' + sec);
    if (at) setTimeout(() => { const el = document.getElementById('set-' + at); if (el) {
      // Scroll only the settings pane: scrollIntoView also scrolled the window itself and pushed the top bar off screen.
      const sc = el.closest('.scroll'); if (sc) { const d = el.getBoundingClientRect().top - sc.getBoundingClientRect().top - (sc.clientHeight - el.offsetHeight) / 2; if (Math.abs(d) > 4) sc.scrollBy({ top: d, behavior: 'smooth' }); }
      el.classList.add('setflash'); setTimeout(() => el.classList.remove('setflash'), 1600); } }, 120); },
  discmode: (v) => { UIP.dm = v; saveUIP(); },
  dkset: (v) => { UIP.dk = v; saveUIP(); },
  discmodeopen: () => { S.menu = null; S.dkSel = UIP.dk || 'def'; openDlg('discMode'); },
  dkpick: (v) => { S.dkSel = v; },
  dkgo: () => { const k = S.dkSel || 'def', was = UIP.dk; UIP.dk = k; saveUIP();
    if (k === 'def') { const start = discStart(), t = discProf(); S.discSel = start.length ? start : t ? [t.id] : []; openDlg('discPick'); return; }
    closeDlg(); if (was !== 'each' || S.discPs.length !== discAll().length) { S.discPs = discAll(); S.inst = {}; S.keepQ = true; discBrowse(); } return false; },
  discinto: (v, el, e) => { if (e) e.stopPropagation(); const m = (MODS[(prof(S.detail) || {}).ver] || []).find((x) => x.n === v) || mByName(v); const fits = m && m.fits ? m.fits.slice() : null;
    const ok = (id) => (!fits || fits.includes(id)) && !isInst(prof(id), v);
    S.diSel = ok(S.sel) ? [S.sel] : []; openDlg('discInto', { m: v, fits }); },
  ditick: (v) => { const a = S.diSel || (S.diSel = []), i = a.indexOf(v); if (i >= 0) a.splice(i, 1); else a.push(v); },
  digo: () => { const ids = (S.diSel || []).slice(), v = S.dialog.m; if (!ids.length) return false; closeDlg(); if (HOOK.addInto) HOOK.addInto(v, ids); else toast(v + ' added to ' + (ids.length > 2 ? ids.length + ' profiles' : ids.map((id) => prof(id).name).join(' and '))); return false; },
  disctdef: (v) => { UIP.dt = v; saveUIP(); },
  psort: (v) => { UIP.ps = v; saveUIP(); S.menu = null; },
  pgroup: (v) => { UIP.pg = v; saveUIP(); S.menu = null; },
  prail: (v) => { UIP.rail = v; saveUIP(); S.menu = null; toast(v === 'pinned' ? 'Bottom bar: pinned profiles only' : 'Bottom bar: pinned profiles, then recent'); },
  switchacct: (v) => { S.menu = null; toast('Switched to ' + v); },
  drawer: () => { S.menu = null; if (S.drawer) { closeDrawer(); return false; } S.drawer = 'friends'; S.chatWith = null; },
  drawerclose: () => { closeDrawer(); return false; },
  chat: (v) => { S.chatWith = v; S.frView = null; S.chatMenu = false; S.emojiOpen = false; S.chatDraft = ''; S.replyTo = null; S.grpIconOpen = false; setTimeout(chatBottom, 0); },
  chatback: () => { S.chatWith = null; S.emojiOpen = false; S.replyTo = null; S.grpIconOpen = false; },
  chatreply: (id) => {
    const log = S.chatGroup ? (grp(S.chatGroup) || {}).log || [] : chatLog(S.chatWith);
    const row = log.find((r) => r[4] === id); if (!row) return false;
    S.replyTo = { id, n: replyName(row[0]), t: String(row[1]).slice(0, 120) }; S.emojiOpen = false; setTimeout(focusChat, 0);
  },
  chatreplyx: () => { S.replyTo = null; setTimeout(focusChat, 0); },
  frmute: () => { const k = muteKey(), on = !isMuted(k); MUTED = on ? MUTED.concat(k) : MUTED.filter((x) => x !== k); try { localStorage.setItem('sour.frMuted', JSON.stringify(MUTED)); } catch (e) {} S.chatMenu = false;
    toast(on ? 'Chat muted. Notifications and unread counts are hidden.' : 'Unmuted'); },
  grpiconopen: () => { S.chatMenu = false; S.emojiOpen = false; S.emoQ = ''; S.grpIconOpen = !S.grpIconOpen; },
  grpiconset: (v) => { S.chatMenu = false; S.grpIconOpen = false; const g = grp(S.chatGroup); if (!g) return false; g.icon = v || null; if (HOOK.grpIcon) HOOK.grpIcon(g, v || ''); else toast(v ? 'Group icon set' : 'Group icon removed'); },
  frsettings: () => { S.frView = 'settings'; S.emojiOpen = false; S.chatMenu = false; },
  chatmenu: () => { S.chatMenu = !S.chatMenu; S.emojiOpen = false; },
  frx: (v) => {
    const i = v.indexOf('|'), op = v.slice(0, i), key = v.slice(i + 1), gid = key.startsWith('g:') ? key.slice(2) : null, n = gid ? null : key.slice(2);
    S.menu = null;
    if (op === 'open') return gid ? ACT.grpopen(gid) : ACT.chat(n);
    if (op === 'profile') return ACT.openurl('https://sourclient.com/player.html?u=' + encodeURIComponent(n));
    if (op === 'mute') { const on = !isMuted(key); MUTED = on ? MUTED.concat(key) : MUTED.filter((x) => x !== key); try { localStorage.setItem('sour.frMuted', JSON.stringify(MUTED)); } catch (e) {} toast(on ? 'Chat muted. Notifications and unread counts are hidden.' : 'Unmuted'); return; }
    if (op === 'report') return openDlg('frReport', gid ? { grp: gid } : { dm: n });
    if (op === 'leave' || op === 'delete') return openDlg(op === 'leave' ? 'grpLeave' : 'grpDelete', { x: gid });
    if (op === 'remove' || op === 'block' || op === 'close') return openDlg('frConfirm', { k: op, x: n });
    if (op === 'add') return ACT.frreqto(n);
  },
  frreqto: (v) => { S.menu = null; S.chatMenu = false; toast('Friend request sent to ' + v); },
  frconfirm: (v) => { S.chatMenu = false; openDlg('frConfirm', { k: v, x: S.chatWith }); },
  reportchat: () => { S.chatMenu = false; openDlg('report', { k: 'chat' }); },
  dofr: () => { const { k, x } = S.dialog; closeDlg(() => { S.chatWith = null; if (k === 'block') S.blocked = [...S.blocked, x]; toast(k === 'block' ? x + ' is blocked' : x + ' is no longer your friend'); render(); }); return false; },
  frlist: () => { S.frView = null; },
  frset: (v) => { S.frSet[v] = !S.frSet[v]; },
  unblock: (v) => { S.blocked = S.blocked.filter((n) => n !== v); toast('Unblocked ' + v); },
  emotog: () => { S.emojiOpen = !S.emojiOpen; S.emoQ = ''; setTimeout(focusChat, 0); },
  emocat: (v) => { const g = win.querySelector('[data-emogrid]'), h = g && g.querySelector(`[data-emocat="${v}"]`); if (h) g.scrollTo({ top: h.offsetTop - g.offsetTop, behavior: 'smooth' }); return false; },
  emo: (v) => { S.chatDraft += v; setTimeout(focusChat, 0); },
  emosug: (v) => { const sg = emoSuggest(S.chatDraft); if (sg) S.chatDraft = S.chatDraft.slice(0, sg.start) + EMO_CODE[v] + ' '; setTimeout(focusChat, 0); },
  chatsend: () => { const t = emoExpand(S.chatDraft.trim()); if (!t) return false; const d = new Date(); chatLog(S.chatWith).push(['me', t, d.getHours() + ':' + String(d.getMinutes()).padStart(2, '0'), null, 'm' + Date.now(), S.replyTo ? { n: S.replyTo.n, t: S.replyTo.t } : null]); S.replyTo = null; S.chatDraft = ''; S.emojiOpen = false; setTimeout(() => { chatBottom(); focusChat(); }, 0); },
  // Join from Friends / Quick launch must pick a REAL profile: the mock ids 'g' / 'modern' match none, so prof()
  // would fall back to the first profile, railProfiles() would add it again as a 5th card, the launch would go to an
  // unknown id and the friend's server would never be passed. So: a profile on the friend's game version (the
  // selected one if it fits, then a pinned one, then any), and their server goes to the launch.
  joinfriend: (v) => { const f = D.friends.find((x) => x.n === v); const want = (f && f.ver) || prof(S.sel).ver;
    const fits = (p) => p && p.ver === want; const cur = D.profiles.find((p) => p.id === S.sel);
    // a game already open on that version takes the join
    const open = D.profiles.find((p) => fits(p) && S.runs[p.id] === 'run');
    const pick = open || (fits(cur) ? cur : S.pins.map((id) => D.profiles.find((p) => p.id === id)).find(fits) || D.profiles.find(fits) || cur || D.profiles[0]);
    if (!pick) { toast('Make a ' + want + ' profile to join ' + v); return; }
    S.sel = pick.id; toast('Joining ' + v + (f && f.join ? ' on ' + f.join : '') + ' with ' + pick.name); startLaunch(pick.id, false, (f && f.join) || null); },
  quickjoin: (v) => { toast('Joining ' + v + ' on ' + prof(S.sel).name); startLaunch(S.sel, false, v); },
  quickworld: (v) => { toast('Opening ' + v + ' on ' + prof(S.sel).name); startLaunch(S.sel, false, 'world:' + v); },
  dlg: (v, el) => { openDlg(v, { x: el.dataset.x }); if (v === 'signin') S.dialog.step = 'start'; },
  dlgclose: () => { closeDlg(); return false; },
  dlgok: (v) => { closeDlg(() => toast(v)); return false; },
  sipaste: () => { S.dialog.step = 'paste'; S.dialog.pasteErr = ''; },
  sipastego: () => { S.dialog.step = 'done'; },
  signstep: (v) => { if (v === 'browser') v = 'wait'; S.dialog.step = v; if (v === 'wait') setTimeout(() => { if (S.dialog && S.dialog.type === 'signin' && S.dialog.step === 'wait') { S.dialog.step = 'done'; render(); } }, 1600); },
  dorename: (v) => { const n = (win.querySelector('#renamein') || {}).value; if (n) prof(v).name = n.trim() || prof(v).name; closeDlg(() => toast('Renamed to ' + prof(v).name)); return false; },
  dosetpic: (v, el) => { prof(v).pic = el.dataset.x; },
  picpg: (v) => { S.dialog.pg = Math.max(0, (S.dialog.pg || 0) + +v); },
  dodelete: (v) => { const p = prof(v); closeDlg(() => { D.profiles = D.profiles.filter((x) => x.id !== v); if (S.sel === v) S.sel = D.profiles[0].id; S.detail = null; toast('Deleted ' + p.name); }); return false; },
  npver: (v) => { S.dialog.v = v; },
  j8keep: () => { S.dialog.keep = !S.dialog.keep; },
  java8done: () => { const k = S.dialog.keep; closeDlg(() => toast(k ? 'Stays on Java 21' : 'Starts on Java 8')); return false; },
  npstart: (v) => {
    if (v === 'import') { openDlg('import'); return; }
    if (v === 'modpack') { openDlg('modpack', { packName: 'Fabulously Optimized', version: '9.0.0', name: 'Fabulously Optimized', mc: '1.21.11', loader: 'Fabric', mods: 42, downloadMb: 61.3, skipped: ['sodium.jar (Sour Client already includes Sodium)'], warnings: [] }); return; }
    S.dialog.start = 1; S.dialog.browse = v === 'browse';
  },
  mpick: () => { toast('Pick a .mrpack or .zip file'); },
  mpgo: () => { const n = (document.getElementById('mpname') || {}).value || 'the pack'; closeDlg(() => toast('Importing ' + n)); return false; },
  pflag: (v) => { const p = prof(S.detail); p[v] = !p[v]; S.dirty = true; },
  npadv: () => { S.dialog.adv = !S.dialog.adv; },
  npflag: (v) => { const d = S.dialog; d[v] = v === 'jnew' ? !jnOf(d, d.v || '1.8.9') : !d[v]; },
  docreate: () => { const v = S.dialog.v || '1.8.9', n = ((win.querySelector('#npname') || {}).value || '').trim() || (v === '1.8.9' ? 'Bedwars' : 'Survival');
    const id = 'p' + Date.now(); D.profiles.unshift({ id, name: n, ver: v, loader: v === '1.8.9' ? 'Forge' : 'Fabric', pic: v === '1.8.9' ? 'hypixel-tab' : 'scene-hill', mods: v === '1.8.9' ? 37 : 9, packs: 0, last: 'Never', hours: '0h', mem: 4 });
    S.sel = id; closeDlg(() => toast('Made ' + n)); return false; },
  dodiscard: () => { S.dirty = false; const t = S.dialog.then; closeDlg(() => { if (t === 'profiles') closeDetail(); else go(t); }); return false; },
  dosave: () => { S.dirty = false; const t = S.dialog.then; closeDlg(() => { toast('Saved'); if (t === 'profiles') closeDetail(); else go(t); }); return false; },
  repk: (v) => { S.dialog.k = v; },
  dorestoreall: () => { closeDlg(() => toast('Settings restored to default')); return false; },
  dorestore: () => { Object.assign(S, { bg: 'autumn', frost: 62, fblur: 40, tint: 3, vig: 50, dim: 30, bgblur: 0, accent: '#087815' }); closeDlg(() => toast('Default look restored')); return false; },
  doredeem: () => { const c = ((win.querySelector('#codein') || {}).value || '').trim().toUpperCase(); if (!c) return;
    S.dialog.code = c; S.dialog.step = 'check';
    setTimeout(() => { if (!S.dialog || S.dialog.type !== 'redeem') return; if (c === 'OLD') { S.dialog.step = 'used'; render(); } else { S.dialog = { type: 'goldWelcome' }; S.view = 'gold'; render(); } }, 1300); },
  redeemback: () => { S.dialog.step = 'enter'; S.dialog.code = ''; },
  golddo: (v) => { closeDlg(() => { if (v === 'home') { go('home'); S.editing = true; } else go('cosmetics:cloak'); }); return false; },
  toast: (v) => { S.menu = null; toast(v); },
  noop: () => false,
  stok: () => { closeDlg(); return false; },
  stgo: () => { closeDlg(); return false; },
  /* home */
  wedit: () => { if (!homeGold()) { openDlg('goldUpsell', { why: 'Arranging your home is part of Sour Gold' }); return; } S.editing = !S.editing; },
  wremove: (v) => { S.widgets = S.widgets.filter((k) => k !== v); if (S.wcell) delete S.wcell[v]; },
  // added: its default slot or the nearest free cells (wgLayout); resized: stays put if it still fits, else moves
  wadd: (v) => { S.widgets.push(v); },
  // A new size takes the widget's own cell if it fits there, else the nearest free cells; with no room anywhere the size
  // stays and says so.
  wsize: (v) => { const [k, s] = v.split(':'), old = S.wsize[k]; if (old === s) return;
    const g = wgGeo(), cur = wgLayout(g).out[k] || [0, 0], { out, used } = wgLayout(g, k);
    S.wsize[k] = s; const [sc, sr] = wgSpan(k);
    const p = wgFits(g, used, cur[0], cur[1], sc, sr) ? cur : wgNearest(g, used, cur[0], cur[1], sc, sr);
    if (!p) { S.wsize[k] = old; toast(`No free space for a ${s === 'w' ? 'wide' : 'tall'} widget. Move or remove one first`, true); return; }
    S.wcell = wgSave(g, Object.assign({}, out, { [k]: p })); },
  wreset: () => { S.wcell = null; S.widgets = ['week', 'friends', 'quick', 'news', 'shots']; S.wsize = { week: 't', friends: 's', quick: 's', news: 's', shots: 's', gold: 's', community: 's', streak: 's' }; },
  /* cosmetics */
  costab: (v) => { if (v === 'cloak' && !gold()) { openDlg('goldUpsell', { why: 'Custom cloaks are part of Sour Gold' }); return; } S.cosTab = v; S.gear = false; },
  ccback: () => { S.ccClosing = true; render(); setTimeout(() => { S.ccClosing = false; S.cosTab = 'wardrobe'; render(); }, 300); return false; },
  cat: (v) => { S.cosCat = v; S.menu = null; },
  wear: (v) => { const it = BY[v]; if (S.worn[it.type] === v && S.focus === v) return; S.worn[it.type] = v; S.focus = v; S.gear = false; },
  unwear: (v) => { S.worn[BY[v].type] = null; toast('Took off ' + BY[v].name); },
  slot: (v) => { S.cosCat = v; if (S.worn[v]) S.focus = S.worn[v]; S.gear = false; },
  gear: () => { S.gear = !S.gear; },
  pose: (v) => { opts(S.focus).pose = v; },
  tint: (v) => { opts(S.focus).tint = v === 'none' ? null : +v; },
  optreset: () => { delete S.opts[S.focus]; },
  cctog: () => { if (!gold()) return; S.ccOn = !S.ccOn; },
  ccpick: (v) => { S.ccSel = +v; S.cc = { zoom: 100, x: 0, y: 0 }; S.ccCheck = S.ccSel % 4 === 3 ? 'review' : 'good'; },
  ccsave: () => { S.ccCheck = 'checking'; setTimeout(() => { S.ccCheck = S.ccSel % 4 === 3 ? 'review' : 'good'; toast(S.ccCheck === 'good' ? 'Custom cloak saved' : 'Saved. It will be reviewed soon.'); render(); }, 1600); },
  ccpage: (v) => { const pages = Math.ceil(D.cloaks.length / CC_PER), n = Math.max(0, Math.min(pages - 1, S.ccPage + +v)); if (n === S.ccPage) return false; S.ccDir = +v; S.ccPage = n; },
  ccpageto: (v) => { if (+v === S.ccPage) return false; S.ccDir = +v > S.ccPage ? 1 : -1; S.ccPage = +v; },
  ccreset: () => { S.cc = { zoom: 100, x: 0, y: 0 }; },
  ccview: (v) => { S.ccView = v; },
  skinpick: (v) => { S.skinSel = +v; S.menu = null; },
  skinapply: () => { const s = D.skins.splice(S.skinSel, 1)[0]; D.skins.unshift(s); S.skinSel = 0; toast('Skin changed. It can take up to a minute to show on servers.'); },
  skinmodel: (v) => { S.skinModel = v; },
  skincopy: () => { const n = S.skinCopy.trim(); if (!n) return; D.skins.splice(1, 0, { n, head: 'pixelfox', shirt: '#2d6ca8', pants: '#24242c', arm: '#2d6ca8' }); S.skinSel = 1; S.skinCopy = ''; toast('Copied ' + n + "'s skin"); },
  /* misc pages */
  ptrange: (v) => { S.ptRange = v; },
  shotf: (v) => {
    if (Date.now() - sfDragEnd < 350) return false; // the click that ends a reorder drag in the folder list
    const fromList = S.menu && S.menu.type === 'shotfolders';
    S.shotF = v; S.shotN = null; S.menu = null;
    if (v !== 'All') { UIP.sfl = Object.assign({}, UIP.sfl, { [v]: Date.now() }); saveUIP(); }
    if (fromList) S.sfSnap = null; // picked from the list: it moves up into the chips now
    const e = document.querySelector('[data-sk="shots"]'); if (e) e.scrollTop = 0;
  },
  shotfmenu: (v, el) => { if (S.menu && S.menu.type === 'shotfolders') { S.menu = null; return; } const r = rel(el); openMenu('shotfolders', r.x, r.y + r.h + 6, { w: 300, fy: r.y - 6 }); },
  shotfreset: () => { UIP.sfm = false; UIP.sfo = null; saveUIP(); S.sfSnap = null; },
  shotv: (v) => { UIP.sv = v; saveUIP(); S.shotN = null; const e = document.querySelector('[data-sk="shots"]'); if (e) e.scrollTop = 0; },
  shotzoom2: (v) => { const z = Math.max(0, Math.min(4, shotZ() + +v)); if (z === shotZ()) return false; shotKeep(() => { UIP.sz = z; saveUIP(); }); return false; },
  shotyear: (v) => { UIP.sv = 'months'; saveUIP(); shotJump(`[data-shoty="${v}"]`); },
  shotmonth: (v) => {
    const [y, m] = v.slice(1).split('-').map(Number), L = shotList0();
    const i = L.findIndex((s) => { const d = new Date(shotT(s)); return d.getFullYear() === y && d.getMonth() === m; });
    UIP.sv = 'all'; saveUIP(); S.shotN = Math.max(shotPage(), i + shotPage());
    shotJump(shotZ() <= 1 ? `[data-shotg="${v}"]` : `[data-shotg^="d${y}-${m}-"]`);
  },
  shotselsec: (v) => {
    const g = shotGroups(shotList0(), v[0] === 'm').find((x) => x.key === v); if (!g) return false;
    const ids = g.rows.map((s) => s[0]), cur = S.shotSel || [];
    S.shotSel = ids.every((id) => cur.includes(id)) ? cur.filter((id) => !ids.includes(id)) : [...new Set(cur.concat(ids))];
  },
  shotcopymany: () => { toast(`Copied ${(S.shotSel || []).length} screenshots`); },
  shotexport: () => { toast(`Saved ${(S.shotSel || []).length} screenshots to the folder you picked`); },
  shotview: (v) => { if (S.shotSel) return false; openDlg('shot', { x: v }); },
  // Select mode: the header button starts it empty; the right-click "Select" starts it with that one
  shotsel: (v) => { S.menu = null; if (UIP.sv && UIP.sv !== 'all') { UIP.sv = 'all'; saveUIP(); } const cur = S.shotSel || []; S.shotSel = v ? (cur.includes(v) ? cur.filter((x) => x !== v) : cur.concat(v)) : cur; },
  shotselx: () => { S.shotSel = null; },
  shotselall: () => { const ids = shotList0().map((s) => s[0]), cur = S.shotSel || [];
    S.shotSel = ids.every((id) => cur.includes(id)) ? cur.filter((id) => !ids.includes(id)) : [...new Set(cur.concat(ids))]; },
  // The mock deletes in place; live.js swaps this for the real Recycle Bin call.
  shotdelmany: () => { const ids = S.shotSel || []; closeDlg(() => { D.shots = D.shots.filter((s) => !ids.includes(s[0])); S.shotSel = null; toast(`Moved ${ids.length} to the Recycle Bin`); render(); }); return false; },
  shotnav: (v) => { S.dialog.x = v; S.dialog.z = 1; S.dialog.px = 0; S.dialog.py = 0; },
  shotzoom: (v) => { const d = S.dialog; if (+v === 0) { d.z = 1; d.px = 0; d.py = 0; } else lbZoom(d, +v > 0 ? 1.25 : 0.8); },
  setsec: (v) => { S.setSec = v; },
  pref: (v) => { if (v === 'multi' && HOOK.setMulti) { HOOK.setMulti(!S.prefs.multi).then(render, (e) => toast(e)); return false; } S.prefs[v] = !S.prefs[v]; },
  pub: (v) => { S.pub[v] = !S.pub[v]; },
  bg: (v) => { if (!gold()) { openDlg('goldUpsell', { why: 'Backgrounds are part of Sour Gold' }); return; } S.bg = v; },
  accent: (v) => { if (!gold()) { openDlg('goldUpsell', { why: 'Accent colours are part of Sour Gold' }); return; } S.accent = v; },
  tour: () => { go('home'); S.tour = 0; },
  tournext: () => { if (S.tour >= TOUR.length - 1) { S.tour = null; toast("Tour finished"); } else S.tour++; },
  tourend: () => { S.tour = null; },
  ob: () => { S.ob = 0; S.obs = {}; S.page = 'home'; S.menu = null; S.drawer = null; },
  obsign: () => { S.obs.si = 'wait'; setTimeout(() => { if (S.ob === 0) { S.obs.si = 'done'; render(); } }, 1500); },
  obnext: () => { S.ob++; if (S.ob === 1) setTimeout(() => { S.obs.upd = true; render(); }, 1200); },
  obback: () => { S.ob = Math.max(0, S.ob - 1); },
  obterms: () => { S.obs.terms = !S.obs.terms; },
  obgame: (v) => { const g = S.obs.games = S.obs.games || { '1.8.9': true }; g[v] = !g[v]; },
  obdone: () => { S.ob = null; S.page = 'home'; S.tour = 0; toast('Imported 5 profiles'); },
  launchdemo: () => { go('home'); RUNNING().forEach(stopRun); setTimeout(() => startLaunch(), 50); },
  launchtwo: () => { go('home'); RUNNING().forEach(stopRun); S.prefs.multi = true; S.sel = 'g'; setTimeout(() => { startLaunch('g', true); setTimeout(() => { S.sel = 'modern'; startLaunch('modern', true); }, 1400); }, 50); },
  crashdemo: () => { openDlg('crash'); },
};
Object.assign(ACT, R5_ACT);
Object.assign(ACT, MOD_ACT);
Object.assign(ACT, MOD_ACT2);
modsWire();
r5Wire();
function openMenu(type, x, y, extra = {}) { S.menu = Object.assign({ type, x: Math.max(8, Math.min(W - (extra.w || 240) - 8, x)), y: Math.max(8, y) }, extra); }
/* Every menu stays inside the window. openMenu only knows the width it was promised, so after
 * each render the real box is measured: past the bottom it flips above its anchor (fy: the pointer, or the top of
 * the button that opened it), past the right it flips left of fx, and failing both it is pushed back in. A menu
 * taller than the window scrolls. */
/* Cosmetics category chips: every category is drawn, and after each render the ones that do
 * not fit on the first line are hidden and listed under More instead. More itself only shows when something is in
 * it. chipMore is what the last fit hid; null until the first fit, when More falls back to the non-main types. */
let chipMore = null;
function fitChips() {
  const row = win.querySelector('.chips[data-fit]'); if (!row) return;
  const chips = [...row.querySelectorAll('[data-cc]')], more = row.querySelector('[data-morechip]'), all = row.firstElementChild;
  // Measured ONCE, then worked out by sum: hiding a chip and reading every chip's offsetTop again forced a
  // layout of the whole Cosmetics page per chip, on every render - 367 ms of the ~830 ms Cosmetics took to open.
  chips.forEach((c) => { c.style.display = ''; }); more.style.display = '';
  const gap = parseFloat(getComputedStyle(row).columnGap) || 0, room = row.clientWidth + 0.5;
  const wAll = all.offsetWidth, wMore = more.offsetWidth, wc = chips.map((c) => c.offsetWidth);
  const fits = (k, withMore) => wAll + wc.slice(0, k).reduce((t, x) => t + gap + x, 0) + (withMore ? gap + wMore : 0) <= room;
  let keep = chips.length;
  if (!fits(keep, false)) { keep--; while (keep > 0 && !fits(keep, true)) keep--; }
  const apply = () => { chips.forEach((c, i) => { c.style.display = i < keep ? '' : 'none'; }); more.style.display = keep < chips.length ? '' : 'none'; };
  apply();
  // Whole-pixel widths can be a pixel out: one look at the line (one layout), and a chip fewer if it wrapped.
  const last = keep < chips.length ? more : chips[keep - 1];
  if (last && last.offsetTop !== all.offsetTop && keep > 0) { keep--; apply(); }
  const hidden = chips.slice(keep).map((c) => c.dataset.cc);
  const was = (chipMore || []).join(), now = hidden.join(); chipMore = hidden;
  // The More label names the picked category when it is one of the hidden ones; a change of set redraws it.
  if (was !== now && hidden.includes(S.cosCat)) requestAnimationFrame(render);
}
function placeMenu() {
  const m = S.menu, el = m && win.querySelector('[data-menu]'); if (!el) return;
  const w = el.offsetWidth, room = H - 16;
  if (el.scrollHeight > room) { el.style.maxHeight = room + 'px'; el.style.overflowY = 'auto'; }
  const h = Math.min(el.offsetHeight, room);
  let x = m.x, y = m.y;
  if (x + w > W - 8) x = m.fx != null && m.fx - w >= 8 ? m.fx - w : W - w - 8;
  if (y + h > H - 8) y = m.fy != null && m.fy - h >= 8 ? m.fy - h : H - h - 8;
  x = Math.max(8, Math.min(W - w - 8, x)); y = Math.max(8, Math.min(H - h - 8, y));
  if (x !== m.x || y !== m.y) { m.x = x; m.y = y; el.style.left = x + 'px'; el.style.top = y + 'px'; }
}

/* ------------------------------------------------------------------ events */
win.addEventListener('click', (e) => {
  if (e.target.closest('input, select, textarea, label') && !e.target.closest('[data-a]')) return;
  const t = e.target.closest('[data-a]');
  // A "…" button clicked again while its own menu is open closes it (the menu actions below toggle).
  const was = S.menu;
  if (S.menu && !e.target.closest('[data-menu]') && !(t && t.dataset.a === 'menu')) S.menu = null;
  if (t && ['ctxbtn', 'modmenu'].includes(t.dataset.a) && was && was.id === t.dataset.v && was.type === (t.dataset.a === 'modmenu' ? 'mod' : 'prof')) { e.stopPropagation(); render(); return; }
  if (S.chatMenu && !e.target.closest('[data-chatmenu]') && !(t && t.dataset.a === 'chatmenu')) S.chatMenu = false;
  if (S.emojiOpen && !e.target.closest('[data-emo]') && !(t && ['emotog', 'emo'].includes(t.dataset.a))) S.emojiOpen = false;
  if (S.gear && !e.target.closest('.gear-pop') && !(t && ['gear', 'pose', 'tint', 'optreset'].includes(t.dataset.a))) S.gear = false;
  // A click off the open Friends drawer closes it, like the menus above. Not while a dialog is up
  // (a confirm opened FROM the drawer sits outside it), not on the bell that toggles it, not on floating bits the
  // drawer owns (menus, tips, the emoji/chat pops). An action that steers the drawer itself (opens a chat from the
  // Home card, say) keeps it: the close only lands when the click left the drawer's state as it was.
  const offDrawer = S.drawer && !S.drawerOut && !S.dialog && !e.target.closest('.drawer, [data-a="drawer"], [data-menu], [data-inj], [data-chatmenu], [data-emo]');
  const drawerWas = offDrawer && [S.drawer, S.chatWith, S.chatGroup, S.frView].join('|');
  const offClose = () => offDrawer && !S.dialog && S.drawer && !S.drawerOut && [S.drawer, S.chatWith, S.chatGroup, S.frView].join('|') === drawerWas;
  if (!t) { if (offClose()) closeDrawer(); else render(); return; }
  if (t.disabled) return;
  e.stopPropagation();
  const fn = ACT[t.dataset.a];
  const r = fn ? fn(t.dataset.v, t, e) : undefined;
  if (offClose()) { closeDrawer(); return; }
  if (r !== false) render();
});
function showTip(el) {
  let box = win.querySelector('.tipbox');
  if (!el) { if (box) box.remove(); return; }
  if (!box) { box = document.createElement('div'); box.className = 'tipbox'; box.setAttribute('data-inj', ''); win.appendChild(box); }
  /* ⚠ TEXT, NEVER innerHTML. tip() escapes into the attribute and dataset hands it back
     DECODED, so innerHTML here would run any markup in the tip - a mod or friend name one day. */
  const [a, b] = el.dataset.tip.split('|');
  const tb = document.createElement('b'); tb.textContent = a;
  box.replaceChildren(tb);
  if (b) { const ts = document.createElement('span'); ts.textContent = b; box.appendChild(ts); }
  const r = rel(el), w = box.offsetWidth, h = box.offsetHeight;
  let x = r.x + r.w / 2 - w / 2, y = r.y - h - 8;
  if (y < 66) y = r.y + r.h + 8;
  x = Math.max(8, Math.min(W - w - 8, x));
  box.style.left = x + 'px'; box.style.top = y + 'px';
}
let tipEl = null;
win.addEventListener('mouseover', (e) => { const t = e.target.closest('[data-tip]'); if (t === tipEl && win.querySelector('.tipbox')) return; tipEl = t; showTip(t); });
win.addEventListener('mouseleave', () => { tipEl = null; showTip(null); });
// A store cloak's card plays its animated face while the pointer is on it (the website store does the same).
win.addEventListener('mouseover', (e) => { const c = e.target.closest('.citem'); const g = c && c.querySelector('img[data-anim]'); if (!g || g.dataset.still) return; g.dataset.still = g.getAttribute('src'); g.setAttribute('src', g.dataset.anim);
  const out = (ev) => { if (c.contains(ev.relatedTarget)) return; c.removeEventListener('mouseout', out); if (g.dataset.still) { g.setAttribute('src', g.dataset.still); delete g.dataset.still; } }; c.addEventListener('mouseout', out); });
/* Every <select class="sel-in"> opens the page's own list instead of Windows' unstyled white one. The select stays
 * the source of truth: a pick sets selectedIndex and fires
 * input + change, so app.js's and live.js's listeners run exactly as they did with the native list. The list is
 * clamped to the window like every menu: below the select, flipped above it, or pushed back in. */
let sdrop = null;
function closeSdrop() { if (!sdrop) return; sdrop.box.remove(); sdrop.sel.classList.remove('open'); document.removeEventListener('keydown', sdropKey, true); sdrop = null; }
function pickSdrop(i) {
  const s = sdrop.sel; closeSdrop(); if (s.selectedIndex === i) return;
  s.selectedIndex = i; s.dispatchEvent(new Event('input', { bubbles: true })); s.dispatchEvent(new Event('change', { bubbles: true }));
}
function sdropKey(e) {
  if (!sdrop) return; const k = e.key, opts = [...sdrop.box.querySelectorAll('.mi:not([disabled])')];
  if (k === 'Escape' || k === 'Tab') { e.preventDefault(); e.stopPropagation(); closeSdrop(); return; }
  if (k === 'ArrowDown' || k === 'ArrowUp') {
    e.preventDefault(); e.stopPropagation(); if (!opts.length) return;
    let j = opts.indexOf(sdrop.box.querySelector('.mi.kb')); if (j < 0) j = opts.indexOf(sdrop.box.querySelector('.mi.on'));
    j = Math.max(0, Math.min(opts.length - 1, j + (k === 'ArrowDown' ? 1 : -1)));
    opts.forEach((o) => o.classList.remove('kb')); opts[j].classList.add('kb'); opts[j].scrollIntoView({ block: 'nearest' }); return;
  }
  if (k === 'Enter' || k === ' ') { e.preventDefault(); e.stopPropagation(); const o = sdrop.box.querySelector('.mi.kb') || sdrop.box.querySelector('.mi.on'); if (o) pickSdrop(+o.dataset.i); else closeSdrop(); }
}
function openSdrop(sel) {
  closeSdrop();
  const box = document.createElement('div'); box.className = 'sdrop'; box.setAttribute('data-inj', '');
  let h = '';
  [...sel.options].forEach((o, i) => {
    const g = o.parentElement && o.parentElement.tagName === 'OPTGROUP' ? o.parentElement : null;
    if (g && g.querySelector('option') === o) h += `<div class="sgrp">${esc(g.label)}</div>`;
    h += `<button type="button" class="mi ${i === sel.selectedIndex ? 'on' : ''}" data-i="${i}" ${o.disabled ? 'disabled' : ''}>${esc(o.textContent)}</button>`;
  });
  box.innerHTML = h; win.appendChild(box);
  const r = rel(sel); box.style.minWidth = r.w + 'px'; box.style.left = r.x + 'px'; box.style.top = r.y + 'px';
  const w = box.offsetWidth, bh = Math.min(box.scrollHeight, 340, H - 16); box.style.maxHeight = bh + 'px';
  let y = r.y + r.h + 4; if (y + bh > H - 8) y = r.y - 4 - bh >= 8 ? r.y - 4 - bh : Math.max(8, H - bh - 8);
  box.style.left = Math.max(8, Math.min(W - w - 8, r.x)) + 'px'; box.style.top = y + 'px';
  if (y < r.y) box.style.transformOrigin = 'bottom left';
  const on = box.querySelector('.mi.on'); if (on) on.scrollIntoView({ block: 'nearest' });
  box.addEventListener('mousedown', (e) => e.preventDefault());   // the select keeps focus, so the keys keep working
  box.addEventListener('click', (e) => { e.stopPropagation(); const b = e.target.closest('.mi'); if (b) pickSdrop(+b.dataset.i); });
  sel.classList.add('open'); sdrop = { sel, box };
  document.addEventListener('keydown', sdropKey, true);
}
win.addEventListener('mousedown', (e) => {
  const s = e.target.closest('select.sel-in');
  if (sdrop && !sdrop.box.contains(e.target)) { const same = sdrop.sel === s; closeSdrop(); if (same) { e.preventDefault(); return; } }
  if (!s || s.disabled || e.button !== 0) return;
  e.preventDefault(); s.focus(); openSdrop(s);
}, true);
win.addEventListener('keydown', (e) => {
  const s = e.target; if (sdrop || !s.matches || !s.matches('select.sel-in')) return;
  if (e.key === ' ' || e.key === 'Enter' || (e.altKey && (e.key === 'ArrowDown' || e.key === 'ArrowUp'))) { e.preventDefault(); openSdrop(s); }
}, true);
win.addEventListener('wheel', (e) => { if (sdrop && !sdrop.box.contains(e.target)) closeSdrop(); }, { passive: true });
window.addEventListener('resize', closeSdrop);
win.addEventListener('contextmenu', (e) => {
  const t = e.target.closest('[data-ctx]'); if (!t) return;
  e.preventDefault(); const p = ptr(e);
  openMenu(t.dataset.ctx, p.x, p.y, { id: t.dataset.id, w: 230, fx: p.x, fy: p.y }); render();
});
win.addEventListener('keydown', (e) => {
  if (e.target.id === 'chatin') {
    const sg = emoSuggest(S.chatDraft);
    // morph() never writes the value of the FOCUSED input (it would fight the typing), and Enter/Tab leave
    // focus in the box - so a draft changed from here has to be written into the box by hand, or the sent
    // text stays sitting in it.
    if (sg && (e.key === 'Tab' || e.key === 'Enter')) { e.preventDefault(); ACT.emosug(sg.list[0][1]); e.target.value = S.chatDraft; render(); return; }
    if (e.key === 'Escape' && S.emojiOpen) { e.preventDefault(); e.stopPropagation(); S.emojiOpen = false; render(); return; }
    if (e.key === 'Enter') { e.preventDefault(); if (ACT.chatsend() !== false) { e.target.value = S.chatDraft; render(); } return; }
  }
  if (e.key === 'Escape') escKey();
  if (e.key === 'Enter' && e.target.matches('[role=button]')) e.target.click();
  if (e.key === 'Enter' && e.target.dataset.in === 'ccIn') { ACT.ccredeem(); render(); }
  if (e.key === 'Enter' && e.target.id === 'grpren') { e.preventDefault(); ACT.dogrprename(); render(); return; }
  if (e.key === 'Enter' && e.target.id === 'dccode') { e.preventDefault(); ACT.dcconfirm(); render(); return; }
  if (e.key === 'Enter' && e.target.id === 'codein') ACT.doredeem() !== false && render();
});
// Esc with nothing inside the window focused lands on <body>, outside #win: dialogs, menus and the tour close then too.
function escKey() { if (S.dialog) closeDlg(); else if (S.menu) { S.menu = null; render(); } else if (S.tour != null) { S.tour = null; render(); } else if (S.shotSel) { S.shotSel = null; render(); } }
document.addEventListener('keydown', (e) => { if (e.key === 'Escape' && !win.contains(e.target)) escKey(); });
win.addEventListener('input', (e) => {
  if (e.target.id === 'grpren') { grpRenameCheck(); return; }
  const t = e.target, k = t.dataset.in; if (!k) return;
  const v = t.value;
  const pct = () => { if (t.type === 'range') t.style.setProperty('--p', ((v - t.min) / (t.max - t.min)) * 100 + '%'); };
  if (k === 'chat') { S.chatDraft = v; render(); return; }
  if (k === 'grpName' || k === 'ccIn') { S[k] = v; return; }
  if (k === 'emoQ') { S.emoQ = v; render(); return; }
  if (k === 'glQ') { S.glQ = v; if (window.LIVE_GLOG) window.LIVE_GLOG.filter(); return; }
  if (k === 'rpq') { S.dialog.q = v; render(); return; }
  if (k === 'gldays') { const n = Math.max(1, Math.min(3650, +v || 1)); S.dialog.days = n; const e = new Date(TODAY); e.setDate(e.getDate() + n); const o = win.querySelector('#glend'); if (o) o.textContent = 'days from today — ends ' + fmtDay(e); return; }
  if (k === 'admd') { if (S.dialog) S.dialog[t.dataset.k] = v; if (t.dataset.r) render(); return; }
  if (k === 'clQ') { S.clQ = v; render(); return; }
  if (k === 'cosQ' || k === 'profQ' || k === 'modQ' || k === 'skinCopy') { S[k] = v; if (k !== 'skinCopy') render(); return; }
  const dirty = () => { S.dirty = true; const b = win.querySelector('#savebtn'); if (b) b.hidden = false; };
  if (k === 'dirty') { if (t.id === 'pname' && v.trim()) prof(S.detail).name = v.trim(); dirty(); return; }
  if (k === 'mem') { pct(); prof(S.detail).mem = +v; win.querySelector('#memo').textContent = v + ' GB'; dirty(); return; }
  if (k === 'npname' || k === 'npargs') { if (S.dialog) S.dialog[k === 'npname' ? 'name' : 'args'] = v; return; }
  if (k === 'npmem') { pct(); S.dialog.mem = +v; win.querySelector('#npmemo').textContent = v + ' GB'; return; }
  if (k === 'accentc') { if (!gold()) return; S.accent = v.toUpperCase(); applyVars(); const l = t.closest('.accown'); if (l) l.style.background = v; return; }
  if (k === 'dmem') { pct(); win.querySelector('#dmemo').textContent = v + ' GB'; return; }
  if (k === 'opt') { pct(); const o = opts(S.focus); o[t.dataset.k] = +v; win.querySelector('#go-' + t.dataset.k).textContent = t.dataset.k === 'size' ? (+v).toFixed(2) : v;
    const fig = win.querySelector('#figure'); if (fig) { const crouch = o.pose === 'crouched' ? 16 : 0; fig.style.transform = `translate(${o.lr * 1.4}px, ${-o.up * 1.4 + crouch}px) scale(${o.size * (1 + o.fb / 220)}) ${o.pose === 'flying' ? 'rotate(-7deg)' : ''} ${o.pose === 'crouched' ? 'scaleY(.92)' : ''}`; } return; }
  if (k === 'ap') { pct(); S[t.dataset.k] = +v; win.querySelector('#apo-' + t.dataset.k).textContent = v + t.dataset.u; applyVars(); return; }
  if (k === 'cc') { pct(); S.cc[t.dataset.k] = +v; win.querySelector('#cco-' + t.dataset.k).textContent = v + t.dataset.u; paintCC(); return; }
});
win.addEventListener('change', (e) => { if (e.target.dataset.in === 'close') S.prefs.close = e.target.value; });
function paintCC() {
  const ci = win.querySelector('#cropimg'); if (ci) ci.style.cssText = ccImgStyle();
  const img = ccImg(S.ccSel);
  ['#tex1', '#tex2', '#cape3d'].forEach((s) => { const n = win.querySelector(s); if (n) { const base = s === '#cape3d' ? 'width:80px;height:128px;transform:rotateY(180deg);' : ''; n.style.cssText = base + ccTexStyle(img); } });
  if (HOOK.ccChanged) HOOK.ccChanged();
  ['x', 'y', 'zoom'].forEach((k) => { const r = win.querySelector('#cc-' + k), o = win.querySelector('#cco-' + k); if (r && +r.value !== S.cc[k]) { r.value = S.cc[k]; r.style.setProperty('--p', ((S.cc[k] - r.min) / (r.max - r.min)) * 100 + '%'); } if (o) o.textContent = S.cc[k] + (k === 'zoom' ? '%' : ''); });
}
// Scroll on the cloak image (or the previews) to zoom it, 5% a notch, the same range as the slider.
win.addEventListener('wheel', (e) => {
  if (!e.target.closest('#crop, .cc .prev-b')) return;
  e.preventDefault();
  const z = Math.max(CC_ZMIN, Math.min(CC_ZMAX, Math.round((S.cc.zoom + (e.deltaY < 0 ? 5 : -5)) / 5) * 5));
  if (z !== S.cc.zoom) { S.cc.zoom = z; paintCC(); }
}, { passive: false });
let drag = null;
win.addEventListener('pointerdown', (e) => {
  const t = e.target.closest('[data-drag]'); if (!t) return;
  drag = { k: t.dataset.drag, x: e.clientX, y: e.clientY, cx: S.cc.x, cy: S.cc.y, rot: S.ccRot }; t.setPointerCapture(e.pointerId); e.preventDefault();
});
win.addEventListener('pointermove', (e) => {
  if (!drag) return;
  const dx = (e.clientX - drag.x) / SC, dy = (e.clientY - drag.y) / SC;
  if (drag.k === 'crop') { S.cc.x = Math.max(-100, Math.min(100, Math.round(drag.cx + dx / 1.2))); S.cc.y = Math.max(-100, Math.min(100, Math.round(drag.cy + dy / 1.2))); paintCC(); }
  else if (drag.k === 'rot') { S.ccRot = drag.rot + dx * 0.6; const p = win.querySelector('#p3d'); if (p) p.style.transform = `rotateX(-8deg) rotateY(${S.ccRot}deg)`; }
});
win.addEventListener('pointerup', () => { drag = null; });
/* Screenshot paint-select. In select mode a press on a screenshot flips it and
   dragging across others sets them the same way. Outside it, holding one still for 420 ms starts select mode with it
   picked, and the same press keeps painting. Classes flip in place while dragging; one render on release. */
let sdrag = null, shold = 0;
const shotSet = (el, on) => {
  const id = el.dataset.id, cur = S.shotSel || [], has = cur.includes(id);
  if (on && !has) S.shotSel = cur.concat(id); else if (!on && has) S.shotSel = cur.filter((x) => x !== id); else S.shotSel = cur;
  el.classList.toggle('sel', on);
  const n = win.querySelector('#shotseln'); if (n) n.textContent = selN(S.shotSel.length);
};
win.addEventListener('pointerdown', (e) => {
  if (e.button !== 0) return;
  const el = e.target.closest('.sgrid .shot'); if (!el) return;
  if (S.shotSel) {
    // shift-click: everything from the last one clicked to this one, the way the last one went
    const tiles = [...win.querySelectorAll('.sgrid .shot')], a = S.shotAnchor && tiles.findIndex((n) => n.dataset.id === S.shotAnchor.id), b = tiles.indexOf(el);
    if (e.shiftKey && a != null && a >= 0 && b >= 0) { tiles.slice(Math.min(a, b), Math.max(a, b) + 1).forEach((n) => shotSet(n, S.shotAnchor.on)); e.preventDefault(); render(); return; }
    const on = !S.shotSel.includes(el.dataset.id); S.shotAnchor = { id: el.dataset.id, on }; sdrag = { on, last: el }; shotSet(el, on); e.preventDefault(); return;
  }
  const x0 = e.clientX, y0 = e.clientY, id = el.dataset.id;
  clearTimeout(shold);
  const stop = (ev) => {
    if (ev.type === 'pointermove' && Math.hypot(ev.clientX - x0, ev.clientY - y0) < 6) return;
    clearTimeout(shold); window.removeEventListener('pointermove', stop); window.removeEventListener('pointerup', stop);
  };
  shold = setTimeout(() => {
    window.removeEventListener('pointermove', stop); window.removeEventListener('pointerup', stop);
    S.shotSel = [id]; render();
    sdrag = { on: true, last: win.querySelector(`.sgrid .shot[data-id="${CSS.escape(id)}"]`) };
  }, 420);
  window.addEventListener('pointermove', stop); window.addEventListener('pointerup', stop);
});
win.addEventListener('pointermove', (e) => {
  if (!sdrag) return;
  const sc = win.querySelector('[data-sk="shots"]');
  if (sc) { const r = sc.getBoundingClientRect(); if (e.clientY > r.bottom - 50) sc.scrollTop += 14; else if (e.clientY < r.top + 50) sc.scrollTop -= 14; }
  const hit = document.elementFromPoint(e.clientX, e.clientY), el = hit && hit.closest('.sgrid .shot');
  if (el && el !== sdrag.last) { sdrag.last = el; shotSet(el, sdrag.on); }
});
window.addEventListener('pointerup', () => { if (sdrag) { sdrag = null; render(); } });
// Ctrl + scroll sizes the screenshots like a pinch; one step per notch, not per pixel of a trackpad.
let szWheel = 0;
win.addEventListener('wheel', (e) => {
  if (!e.ctrlKey || S.page !== 'screenshots' || S.dialog || !e.target.closest('[data-sk="shots"]')) return;
  e.preventDefault(); if (performance.now() - szWheel < 160) return; szWheel = performance.now();
  ACT.shotzoom2(e.deltaY < 0 ? 1 : -1);
}, { passive: false });
// Select mode keys: Ctrl+A picks every screenshot in the folder, Ctrl+C copies them, Delete asks to delete them.
document.addEventListener('keydown', (e) => {
  if (S.page !== 'screenshots' || !S.shotSel || S.dialog || (e.target.matches && e.target.matches('input, textarea'))) return;
  const k = e.key.toLowerCase();
  if ((e.ctrlKey || e.metaKey) && k === 'a') { e.preventDefault(); S.shotSel = shotList0().map((x) => x[0]); render(); }
  else if ((e.ctrlKey || e.metaKey) && k === 'c' && S.shotSel.length) { e.preventDefault(); ACT.shotcopymany(); render(); }
  else if (e.key === 'Delete' && S.shotSel.length) { e.preventDefault(); openDlg('deleteShots'); render(); }
});
/* The folder list reorders by dragging its grip. The row follows the pointer between the others; on
   release the order is saved and from then on the list keeps it ("Sort by last picked" goes back). */
let sfd = null;
win.addEventListener('pointerdown', (e) => {
  if (e.button !== 0) return;
  const g = e.target.closest('.sfgrip'), row = g && g.closest('.sfrow'); if (!row) return;
  e.preventDefault(); e.stopPropagation();
  sfd = { row, list: row.parentNode, y0: e.clientY, on: false };
}, true);
win.addEventListener('pointermove', (e) => {
  const d = sfd; if (!d) return;
  if (!d.on) { if (Math.abs(e.clientY - d.y0) < 4) return; d.on = true; d.row.classList.add('sfdrag'); }
  const rows = [...d.list.children].filter((n) => n !== d.row);
  const before = rows.find((n) => { const r = n.getBoundingClientRect(); return e.clientY < r.top + r.height / 2; });
  const first = new Map([...d.list.children].map((n) => [n, n.getBoundingClientRect().top]));
  if (before ? d.row.nextSibling !== before : d.list.lastChild !== d.row) {
    d.list.insertBefore(d.row, before || null);
    // slide the rows that moved, so the list does not jump
    [...d.list.children].forEach((n) => { if (n === d.row) return; const dy = first.get(n) - n.getBoundingClientRect().top; if (dy) n.animate([{ transform: `translateY(${dy}px)` }, { transform: 'none' }], { duration: 160, easing: 'cubic-bezier(.22,1,.36,1)' }); });
  }
});
window.addEventListener('pointerup', () => {
  const d = sfd; sfd = null; if (!d || !d.on) return;
  d.row.classList.remove('sfdrag'); sfDragEnd = Date.now();
  UIP.sfo = [...d.list.children].map((n) => n.dataset.sf); UIP.sfm = true; saveUIP(); render();
});
/* Pinned profiles on the bottom bar reorder by dragging. A press on a pinned card that moves more than
   6px picks it up: it follows the pointer, the other pinned cards slide aside, and the order is saved on release. The
   click that ends a drag does not also pick the profile. Unpinned cards are not draggable. */
let pdrag = null;
win.addEventListener('pointerdown', (e) => {
  if (e.button !== 0) return;
  const el = e.target.closest('.rail > .pcard'); if (!el || !pinned(el.dataset.id)) return;
  const cards = [...win.querySelectorAll('.rail > .pcard')].filter((c) => pinned(c.dataset.id));
  e.preventDefault(); // a press on the card's picture would otherwise start the browser's own image drag
  pdrag = { el, x0: e.clientX, on: false, cards, rects: cards.map((c) => c.getBoundingClientRect()), i: cards.indexOf(el), to: cards.indexOf(el), pid: e.pointerId };
});
win.addEventListener('pointermove', (e) => {
  const d = pdrag; if (!d) return;
  const dx = e.clientX - d.x0;
  if (!d.on) { if (Math.abs(dx) < 6) return; d.on = true; d.el.setPointerCapture(d.pid); d.el.classList.add('pdrag'); win.classList.add('pdragging'); }
  const r = d.rects, i = d.i, lo = r[0].left - r[i].left, hi = r[r.length - 1].left - r[i].left;
  const x = Math.max(lo, Math.min(hi, dx)), mid = r[i].left + r[i].width / 2 + x;
  // a card counts as passed once the dragged card's centre reaches its centre (<= on the right, so the clamped last slot is reachable)
  let to = 0; r.forEach((q, k) => { const c = q.left + q.width / 2; if (k < i ? c < mid : k > i && c <= mid) to++; });
  d.to = to; d.el.style.transform = `translateX(${x}px)`;
  const step = r.length > 1 ? r[1].left - r[0].left : 0;
  d.cards.forEach((c, k) => { if (k === i) return; const sh = i < to && k > i && k <= to ? -step : i > to && k >= to && k < i ? step : 0; c.style.transform = sh ? `translateX(${sh}px)` : ''; });
});
const pdragEnd = () => {
  const d = pdrag; pdrag = null; if (!d || !d.on) return;
  d.cards.forEach((c) => { c.style.transform = ''; c.classList.remove('pdrag'); }); win.classList.remove('pdragging');
  // one click after a real drag is swallowed (it would pick the profile that was just moved)
  const eat = (ev) => { ev.stopPropagation(); ev.preventDefault(); };
  win.addEventListener('click', eat, { capture: true, once: true });
  setTimeout(() => win.removeEventListener('click', eat, { capture: true }), 0);
  setTimeout(() => { if (S.pins) render(); }, 0);
  if (d.to === d.i) return;
  const shown = d.cards.map((c) => c.dataset.id), moved = shown.splice(d.i, 1)[0];
  shown.splice(d.to, 0, moved);
  S.pins = shown.concat(S.pins.filter((id) => !shown.includes(id)));
  if (HOOK.pinsChanged) HOOK.pinsChanged();
};
win.addEventListener('pointerup', pdragEnd);
win.addEventListener('pointercancel', pdragEnd);
/* widget drag (the home grid, see WidgetGrid) */
var wgDrag = null; // var, not let: wgKeepDrag reads it from renders that can run before this line
win.addEventListener('pointerdown', (e) => {
  if (e.button !== 0 || !S.editing || !homeGold() || S.page !== 'home') return;
  const el = e.target.closest('.wgl > .w[data-w]'); if (!el || e.target.closest('button, a, input, [data-a]:not(.w)')) return;
  wgDrag = { k: el.dataset.w, el, x0: e.clientX, y0: e.clientY, on: false, pid: e.pointerId, sx: el.offsetLeft, sy: el.offsetTop };
  e.preventDefault(); // no native image drag or text selection under the pointer
});
// where the dragged widget would land: the cell under its top-left corner, or the nearest free cells
function wgTarget(d, x, y) {
  const g = wgGeo(), [sc, sr] = wgSpan(d.k), { used } = wgLayout(g, d.k);
  const c = Math.round(x / (g.cw + WG_GAP)), r = Math.round(y / (WG_ROWH + WG_GAP));
  const cc = Math.max(0, Math.min(g.cols - sc, c)), rr = Math.max(0, Math.min(g.rows - sr, r));
  const p = wgFits(g, used, cc, rr, sc, sr) ? [cc, rr] : wgNearest(g, used, cc, rr, sc, sr);
  return p ? { p, box: wgBox(g, p[0], p[1], sc, sr) } : null;
}
/* Hover to swap: hold the dragged widget over another for a moment and that one slides into the
   dragged widget's old place; let go and they have traded. Move off where it was and it slides back. */
const WG_SWAP_MS = 350;
function wgSwapPlan(k, k2) {
  const g = wgGeo(), { out } = wgLayout(g), a = out[k], b = out[k2]; if (!a || !b) return null;
  const used = wgBlocked(g);
  Object.keys(out).forEach((x) => { if (x !== k && x !== k2) { const [sc, sr] = wgSpan(x); wgTake(used, out[x][0], out[x][1], sc, sr); } });
  const [sa, ra] = wgSpan(k), [sb, rb] = wgSpan(k2);
  const pa = wgFits(g, used, b[0], b[1], sa, ra) ? b : null; if (!pa) return null;
  wgTake(used, pa[0], pa[1], sa, ra);
  const pb = wgFits(g, used, a[0], a[1], sb, rb) ? a : wgNearest(g, used, a[0], a[1], sb, rb); if (!pb) return null;
  return { k2, pa, pb, box: wgBox(g, pa[0], pa[1], sa, ra), ob: wgBox(g, pb[0], pb[1], sb, rb), b0: wgBox(g, b[0], b[1], sb, rb), orig: [b[0], b[1]] };
}
function wgUnswap(d) {
  clearTimeout(d.hT); d.hT = null;
  const o = d.hk && win.querySelector(`.wgl > .w[data-w="${d.hk}"]`);
  if (o) {
    // slide (and unshrink) back rather than snap
    o.classList.add('wswapback'); clearTimeout(o._wsb); o._wsb = setTimeout(() => o.classList.remove('wswapback'), 320);
    o.classList.remove('wswapwait'); if (d.swap) { o.classList.remove('wswapped'); o.style.left = d.swap.b0[0] + 'px'; o.style.top = d.swap.b0[1] + 'px'; }
  }
  d.swap = null; d.hk = null;
}
function wgHover(d, e) {
  const lay = win.querySelector('.wgl'); if (!lay) return;
  const r = lay.getBoundingClientRect(), lx = (e.clientX - r.left) / SC, ly = (e.clientY - r.top) / SC;
  if (d.swap) { const [x, y, w, h] = d.swap.b0; if (lx >= x && lx <= x + w && ly >= y && ly <= y + h) return; wgUnswap(d); }
  const under = document.elementsFromPoint(e.clientX, e.clientY).map((n) => n.closest && n.closest('.wgl > .w[data-w]')).find((n) => n && n.dataset.w !== d.k);
  const k2 = under ? under.dataset.w : null;
  if (k2 === d.hk) return;
  wgUnswap(d); if (!k2) return;
  d.hk = k2; under.classList.add('wswapwait');
  d.hT = setTimeout(() => {
    d.hT = null; under.classList.remove('wswapwait');
    const plan = wgDrag === d && wgSwapPlan(d.k, k2); if (!plan) return;
    d.swap = plan; under.classList.add('wswapped'); under.style.left = plan.ob[0] + 'px'; under.style.top = plan.ob[1] + 'px';
    d.t = { p: plan.pa, box: plan.box }; const [gx, gy, gw, gh] = plan.box; Object.assign(d.ghost.style, { left: gx + 'px', top: gy + 'px', width: gw + 'px', height: gh + 'px', display: '' });
  }, WG_SWAP_MS);
}
win.addEventListener('pointermove', (e) => {
  const d = wgDrag; if (!d) return;
  if (!d.on) {
    if (Math.hypot(e.clientX - d.x0, e.clientY - d.y0) < 5) return;
    d.on = true; d.el.classList.add('wmoving'); d.el.style.zIndex = '30'; win.classList.add('pdragging');
    d.ghost = document.createElement('div'); d.ghost.className = 'wgghost'; d.ghost.setAttribute('data-inj', ''); d.el.parentNode.appendChild(d.ghost);
    try { d.el.setPointerCapture(d.pid); } catch (_) {}
  }
  const x = d.sx + (e.clientX - d.x0) / SC, y = d.sy + (e.clientY - d.y0) / SC;
  d.x = x; d.y = y; d.el.style.left = x + 'px'; d.el.style.top = y + 'px';
  wgHover(d, e);
  if (d.swap) return; // the ghost stays on the swapped widget's place
  d.t = wgTarget(d, x, y);
  if (d.t) { const [gx, gy, gw, gh] = d.t.box; Object.assign(d.ghost.style, { left: gx + 'px', top: gy + 'px', width: gw + 'px', height: gh + 'px', display: '' }); }
  else d.ghost.style.display = 'none';
});
const wgEnd = () => {
  const d = wgDrag; wgDrag = null; if (!d) return; clearTimeout(d.hT);
  if (!d.on) return;
  const sw = d.swap, o = d.hk && win.querySelector(`.wgl > .w[data-w="${d.hk}"]`); if (o) o.classList.remove('wswapwait', 'wswapped');
  if (!sw && d.hk) wgUnswap(Object.assign({}, d, { swap: null }));
  win.classList.remove('pdragging'); win.querySelectorAll('.wgghost').forEach((n) => n.remove());
  d.el.classList.remove('wmoving'); // z-index stays until it has settled, so it lands over the others
  if (d.t) {
    // freeze where everything is now, so moving one widget never shuffles the others
    const g = wgGeo(), { out } = wgLayout(g);
    S.wcell = wgSave(g, Object.assign({}, out, { [d.k]: d.t.p }, sw ? { [sw.k2]: sw.pb } : {}));
    d.el.classList.add('wsettle'); d.el.style.left = d.t.box[0] + 'px'; d.el.style.top = d.t.box[1] + 'px';
  } else { d.el.classList.add('wsettle'); d.el.style.left = d.sx + 'px'; d.el.style.top = d.sy + 'px'; }
  setTimeout(() => { d.el.classList.remove('wsettle'); d.el.style.zIndex = ''; render(); }, 230);
};
win.addEventListener('pointerup', wgEnd);
win.addEventListener('pointercancel', wgEnd);
// Widgets use the grid drag only. In Edit layout nothing in the grid starts a native drag at all.
win.addEventListener('dragstart', (e) => { if (S.editing && e.target.closest && e.target.closest('.wgl')) e.preventDefault(); }, true);

/* ------------------------------------------------------------------ fit */
function fit() {
  // The drawn canvas is 1440 x 880. Scale it by whichever side is tighter and let the other side grow,
  // so a window of any shape shows the layout exactly as drawn, never stretched.
  SC = Math.min(window.innerWidth / 1440, window.innerHeight / 880) * (window.UI_SCALE || 1);
  W = Math.round(window.innerWidth / SC); H = Math.round(window.innerHeight / SC);
  win.style.width = W + 'px'; win.style.height = H + 'px'; win.style.transform = `scale(${SC})`;
  placeTour();
}
window.addEventListener('resize', () => { fit(); render(); });
let SC = 1, W = 1440, H = 880;
fit();
// live.js fills D and S from the launcher, swaps the example actions for real ones, then starts it.
window.V2 = { WDEF, railRow, discRows, discFits, discTicked, discMulti, discEach, isInst, isBund, UIP, rankOf, grpRenameErr, BUND, BUND_LIB, MOD_TOTAL, rel, STORIES, GOLD_AD, HOOK, ME, pic, statusHTML, morph, syncSpinners, S, D, ACT, IT, BY, render, toast, openDlg, closeDlg, closeDrawer, closeDetail, go, openMenu, startLaunch, stopRun, gold, prof, esc, ic, im, head, emoExpand, chatBottom, focusChat, grp, isMuted };
if (window.V2_READY) window.V2_READY.then(render); else render();
})();
