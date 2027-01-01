(() => {
'use strict';
const win = document.getElementById('win');
// What this computer is called in the page's own words.
const PCW = window.PCW = /Mac/i.test(navigator.platform || '') ? 'Mac' : 'PC', BIN = window.BINW = PCW === 'Mac' ? 'Trash' : 'Recycle Bin';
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
window.__fb = (el) => { const f = FB[el.getAttribute('src')]; if (f && el.getAttribute('src') !== f) el.setAttribute('src', f); else el.classList.add('ld'); };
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
let pic = (p, sq) => p.icon || shot(p.pic + (sq ? '-sq' : ''));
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
  setSec: 'appearance', bg: 'profile', frost: 62, fblur: 40, tint: 3, vig: 50, dim: 30, bgblur: 0, accent: '#087815',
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
const UIP_DEF = { rail: 'both', hsize: 'large', pv: 'cards', ps: 'mine', pg: 'none', dm: 'screen', dt: 'play', dl: [] };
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
function railProfiles() {
  // Pinned only (Settings > Launcher): the bar holds the pins and nothing else, however few
  if (UIP.rail === 'pinned') return S.pins.map((id) => D.profiles.find((p) => p.id === id)).filter(Boolean).slice(0, 5);
  const list = [...S.pins.map(prof).filter(Boolean), ...PR().filter((p) => !pinned(p.id)).sort((a, b) => (b.lastT || 0) - (a.lastT || 0))].slice(0, 5);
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
  const steps = L.steps || STEPS, step = steps[Math.min(L.i, steps.length - 1)] || L.label || '', pct = L.pct != null ? Math.round(L.pct) : Math.round(((L.i + L.p) / steps.length) * 100);
  return `<b><span class="spin" style="width:13px;height:13px;border-width:2px"></span><span class="lsl">${esc(step)}</span></b>${L.label && L.label !== step ? `<span class="lsd" title="${esc(L.label)}">${esc(L.label)}</span>` : ''}<div class="track"><i style="width:${pct}%"></i></div><span class="num">Step ${Math.min(L.i, steps.length - 1) + 1} of ${steps.length} · ${pct}%</span>`;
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
function widgetBody0(k, sz0) {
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
  if (k === 'shots' && D.shotsLoading) return `<div class="shotstrip ${sz === 'w' ? 'six' : ''}">${'<i class="shot-ph skel"></i>'.repeat(sz === 's' ? 3 : 6)}</div>`;
  if (k === 'shots') return `<div class="shotstrip ${sz === 'w' ? 'six' : ''}">${D.shots.slice(0, sz === 's' ? 3 : 6).map((s) => `<button data-a="shotview" data-v="${s[0]}">${im(shotSrc(s, 1))}</button>`).join('')}</div>`;
  if (k === 'gold' && !gold()) return `<div class="wgold art ${sz === 'w' ? 'wide' : ''}"><div class="gad-pile ${once('wgpile', 'in')}" aria-hidden="true">${gold3d('ad')}</div><span class="gt20"><b>Want a custom cloak?</b><small>Turn any image or GIF into a cloak with Sour Gold.</small></span>
      <button class="btn sm gold" data-a="dlg" data-v="goldUpsell" data-x="cloak">See Sour Gold</button></div>`;
  if (k === 'gold') return gold() ? `<div style="display:flex;flex-direction:column;gap:6px"><b style="font-family:var(--display);font-size:18px;color:var(--gold-hi)">Lifetime member</b><span style="font-size:12.5px;color:var(--mute);line-height:1.45">Custom cloak, home layout, backgrounds and accent colours are unlocked.</span></div><button class="btn sm" style="margin-top:auto;align-self:flex-start" data-a="go" data-v="cosmetics:cloak">${ic('image', 14)}Edit custom cloak</button>`
    : `<div style="display:flex;flex-direction:column;gap:6px"><b style="font-family:var(--display);font-size:18px;color:var(--gold-hi)">Try Sour Gold</b><span style="font-size:12.5px;color:var(--mute);line-height:1.45">Upload your own cloak, arrange this page, pick any background.</span></div><button class="btn sm gold" style="margin-top:auto;align-self:flex-start" data-a="dlg" data-v="goldUpsell">See what you get</button>`;
  if (k === 'community') return `<div style="display:flex;flex-direction:column;gap:6px"><b style="font-family:var(--display);font-size:18px">Sour Client Discord</b><span style="font-size:12.5px;color:var(--mute)">Get help, find a party and see new cosmetics.</span></div><button class="btn sm" style="margin-top:auto;align-self:flex-start;background:#5865F2;box-shadow:none" data-a="${window.sour ? 'openurl' : 'toast'}" data-v="${window.sour ? 'https://discord.gg/HNhbhrHRtW' : 'Opens the Sour Client Discord'}">Open Discord ${ic('ext', 13)}</button>`;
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

/* Home widget grid: sorted by default, never on the greeting. The whole home below the Edit layout row is a
   grid of widget-sized slots (as many ~374px columns as fit, stretched to fill the width, and 166px rows); a small widget
   takes one slot, tall 1x2, wide 2x1, so there are no half-offset positions. S.wcell keeps each moved widget's [col, row]; anything without a valid cell
   (new, never moved, or pushed off by a smaller window) goes to its default slot or the nearest free one. Cells the
   greeting covers are never used. In Edit layout a widget follows the pointer and a ghost shows the cells it will
   take; dropped on taken cells it goes to the nearest free ones. Reset layout clears S.wcell. */
const WG_MINW = 300, WG_GAP = 12, WG_ROWH = 130, WG_HEAD = 42;
// the default (the old board): two columns against the right edge, counted from the right so a wide window keeps it there
const WG_DEF = { week: [-2, 0], friends: [-1, 0], quick: [-1, 1], news: [-2, 2], shots: [-1, 2] };
// free accounts: News beside the tall week card, the Gold banner across the row under both
const WG_FREE = { week: [-2, 0], friends: [-1, 0], news: [-1, 1], gold: [-2, 2] };
const wgSpan = (k) => { const sz = (!homeGold() && FREE_WSIZE[k]) || S.wsize[k]; return sz === 'w' ? [2, 1] : sz === 't' ? [1, 2] : [1, 1]; };
let wgHero = null; // the greeting's box in grid-layer px, measured after each render (wgMeasure)
function wgGeo() {
  const h = win.querySelector('.home'), rw = h ? h.clientWidth - 56 : W - 56, rh = (h ? h.clientHeight - 46 : H - 212) - WG_HEAD;
  const cols = Math.min(3, Math.max(2, Math.floor((rw + WG_GAP) / (WG_MINW + WG_GAP)))), cw = (rw - (cols - 1) * WG_GAP) / cols;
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
    { n: 'Jade', a: 'Snownee', d: 'Shows what you’re looking at', dl: '75M', c: '#3ad68b', src: 'cf', cat: ['hud'], up: '3 days ago' },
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
  else if (S.dTab === 'packs') body = `<div class="dbody ${once('db-' + p.id + S.dTab, 'ob-anim')}" style="grid-template-columns:minmax(0,1fr)"><section class="mlist frost"><div class="mlist-h"><b style="font-family:var(--display);font-size:15px">Resource packs</b><span class="pill">${p.packs}</span><div style="flex:1"></div><button class="btn sm" data-a="packfolder">${ic('folder', 14)}Open folder</button><button class="btn sm" data-a="packadd">Add files</button><button class="btn sm pri" data-a="browsepacks">${ic('search', 14, 2.3)}Discover packs</button></div>
    <div class="scroll" style="flex:1">${PackList(p)}</div></section></div>`;
  else body = `<div class="dbody ${once('db-' + p.id + S.dTab, 'ob-anim')}" style="grid-template-columns:minmax(0,1fr) minmax(0,1fr)">
    <section class="mlist frost"><div class="mlist-h"><b style="font-family:var(--display);font-size:15px">Game</b></div>
      <div class="kv"><span class="t"><b>Name</b><span>Shown on the profile row and in Playtime</span></span><input class="sel-in" id="pname" style="width:200px" value="${esc(p.name)}" data-in="dirty"></div>
      <div class="kv"><span class="t"><b>Version</b><span>Changing it keeps your worlds and settings</span></span><select class="sel-in" id="pver" data-in="dirty">${(p.vers || [p.ver, modern ? '1.8.9' : '1.21.11']).map((v) => `<option ${v === p.ver ? 'selected' : ''}>${v}</option>`).join('')}</select></div>
      <div class="kv"><span class="t"><b>Mod loader</b><span>${p.loader} is set up for you</span></span><span class="pill">${p.loader}</span></div>
      <div class="kv" style="grid-template-columns:1fr"><div class="slab"><label for="mem">Memory</label><output id="memo">${p.mem} GB</output><input id="mem" type="range" class="range" min="2" max="12" value="${p.mem}" style="--p:${((p.mem - 2) / 10) * 100}%" data-in="mem"></div><span style="font-size:12px;color:var(--faint)">${D.pcGb ? `Your ${PCW} has ${D.pcGb} GB. ` : ''}4 GB suits most 1.8.9 setups; 6 GB or more for shaders on 1.21.11.</span></div>
    </section>
    <section class="mlist frost"><div class="mlist-h"><b style="font-family:var(--display);font-size:15px">Advanced</b></div>
      <div class="kv"><span class="t"><b>Java</b><span>Sour Client picks the right Java for ${p.ver}</span></span><span class="pill">Automatic</span></div>
      <div class="kv"><span class="t"><b>Start in fullscreen</b><span>Opens the game in fullscreen</span></span><button class="tog ${p.full ? 'on' : ''}" data-a="pflag" data-v="full" aria-label="Start in fullscreen"></button></div>
      ${p.ver === '1.8.9' || p.ver === '1.21.11' ? `<div class="kv"><span class="t"><b>Run on ${jvLabel(p.ver)}</b><span>${jvHint(p.ver, p.ver === '1.8.9' ? p.ownMods || 0 : 0)}</span></span><button class="tog ${p.jnew ? 'on' : ''}" data-a="pflag" data-v="jnew" aria-label="Run on ${jvLabel(p.ver)}"></button></div>` : ''}
      ${GcCapRow(p)}
      <div class="kv"><span class="t"><b>Extra Java arguments</b><span>Optional</span></span><input class="sel-in" id="pargs" style="width:200px" placeholder="-XX:+UseG1GC" value="${esc(p.args || '')}" data-in="dirty"></div>
      <div class="kv"><span class="t"><b>Delete this profile</b><span>Removes its mods, worlds and screenshots from this ${PCW}</span></span><button class="btn sm danger" data-a="dlg" data-v="deleteProfile" data-x="${p.id}">${ic('trash', 14)}Delete</button></div>
    </section></div>`;
  return `<div data-key="detail-${p.id}" class="detail ${''} ${S.browse && !S.browseOut ? 'browsing' : ''}">
    ${dhead9(p)}
    ${body}${S.browse ? ModBrowse(p) : ''}</div>`;
}

/* ------------------------------------------------------------------ cosmetics */
function catItems() {
  const q = S.cosQ.toLowerCase();
  return IT.filter((i) => (!q || i.name.toLowerCase().includes(q)));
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
  let v = { checking: ['spin', 'Checking your cloak', 'This usually takes a few seconds.'], good: ['ok', 'Approved', 'Visible to everyone on Sour Client.'],
    review: ['wait', 'Waiting for review', 'Visible to you until it’s approved.'] }[S.ccCheck || 'good'];
  if (S.ccCheck === 'live' && S.ccVerdict) v = S.ccVerdict;
  // NOT class "spin": .spin is the spinner itself, and on the verdict box it turned the whole box round.
  return `<div class="verdict ${v[0] === 'spin' ? 'busy' : v[0]}">${v[0] === 'spin' ? '<span class="spin" style="width:16px;height:16px;border-width:2px"></span>' : `<i>${ic(v[0] === 'ok' ? 'check' : v[0] === 'bad' ? 'x' : 'clock', 12, 2.6)}</i>`}<span class="t"><b>${v[1]}</b><span>${v[2]}</span></span></div>`;
}
/* The editor frames the picture exactly as the launcher cuts it (cloakimg.rs frame_for_cape): cover a 250 x 400 window, then zoom and move. */
const CCN = {};
const ccImgStyle = (img) => { const [w, h] = CCN[img] || [250, 400], k = Math.max(250 / w, 400 / h) * S.cc.zoom / 100; return `width:${w * k / 2.5}%;height:${h * k / 4}%;object-fit:fill;margin:${S.cc.y * .4}% 0 0 ${S.cc.x * .4}%;transform:translate(-50%, -50%)`; };
win.addEventListener('load', (e) => { const i = e.target; if (i.id !== 'cropimg') return; CCN[i.getAttribute('src')] = [i.naturalWidth, i.naturalHeight]; i.style.cssText = ccImgStyle(i.getAttribute('src')); }, true);
// The two faces are cut from the finished 64 x 32 cape sheet: outside at 1,1 and inside at 12,1, each 10 x 16.
const ccTexStyle = (inside) => (S.ccFlat ? `background:url(${S.ccFlat}) ${(inside ? 12 : 1) / 54 * 100}% 6.25%/640% 200% no-repeat` : '');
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
      <i class="face" id="cape3d" style="width:80px;height:128px;transform:rotateY(180deg);background:url(${img}) center/cover"></i>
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
    return `<div style="margin:14px 16px;padding:18px;border-radius:12px;border:1.5px dashed rgba(255,255,255,.12);text-align:center;color:var(--faint);font-size:12.5px">${window.PACKS_FAIL && window.PACKS_FAIL(p) ? 'Couldn’t read your packs. Open this tab again to retry.' : 'No resource packs yet. Find some with Discover packs, or add .zip files from this PC.'}</div>`;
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
    return `<div class="mcfig" style="zoom:${z}">${s.headUrl || s.head ? `<img class="hd head" src="${s.headUrl || `a/head/${s.head}.png`}" alt="">` : '<i class="hd" style="background:#b3825f"></i>'}<i class="al" style="background:${bg(P && (slim ? P.armRs : P.armR), s.arm)};${slim ? 'width:18px;justify-self:end' : ''}"></i><i class="bd" style="background:${bg(P && P.body, s.shirt)}"></i><i class="ar" style="background:${bg(P && (slim ? P.armLs : P.armL), s.arm)};${slim ? 'width:18px' : ''}"></i><div class="lg"><i style="background:${bg(P && P.legR, s.pants)}"></i><i style="background:${bg(P && P.legL, s.pants)};${P ? '' : 'filter:brightness(.85)'}"></i></div></div>`; };
  /* Laid out like the in-game Skins screen: copy-a-player above the saved skins on the left,
     the preview on the right with the arms pill on top and the name + Use bar under it. Every saved skin has its own
     delete button on hover, easier to find than the right-click menu. */
  const dirty = S.skinSel || (window.LIVE_SKINDIRTY && window.LIVE_SKINDIRTY()), busy = window.LIVE_SKINBUSY && window.LIVE_SKINBUSY();
  const arms = (s, i) => (i === S.skinSel ? S.skinModel === 'slim' : s.slim) ? 'Slim arms' : 'Classic arms';
  return `<div class="${once('tab-skins', 'ob-anim')} skins">
    <section class="clist frost sklist">
      <div class="skhead"><b>Find a player’s skin</b></div>
      <div class="skfind"><div class="search" style="flex:1">${ic('search', 15)}<input id="skincopy" class="field" placeholder="Search by Minecraft name" maxlength="16" spellcheck="false" autocomplete="off" data-in="skinCopy" value="${esc(S.skinCopy)}"></div><button class="btn pri" data-a="skincopy" ${S.skF && S.skF.st === 'busy' ? 'disabled' : ''}>Search</button></div>
      ${(() => { const f = S.skF; if (!f) return ''; const spin = '<span class="spin" style="width:18px;height:18px;border-width:2px"></span>';
        return `<div class="skres" role="status">${f.sk ? `<span class="skfig">${fig(f.sk, 0.62)}</span>` : f.st === 'busy' ? spin : ''}<span class="t"><b>${f.st === 'busy' ? `Searching for ${esc(f.q)}` : esc(f.n || 'No skin found')}</b><small>${f.st === 'err' ? esc(f.say) : f.sk ? (f.sk.slim ? 'Slim arms' : 'Classic arms') : ''}</small></span>${f.sk ? `<button class="btn pri" data-a="skinkeep" ${f.st === 'save' ? 'disabled' : ''}>${f.st === 'save' ? 'Saving' : 'Save skin'}</button>` : ''}${f.st === 'busy' ? '' : `<button class="ibtn" data-a="skinfx" title="Close">${ic('x', 15)}</button>`}</div>`; })()}
      <div class="skhead sv"><b>Saved skins</b>${D.skWait ? '' : `<span class="pill">${D.skins.length}</span>`}<i class="sp"></i><button class="btn" data-a="${window.sour ? 'skinupload' : 'toast'}" data-v="Pick a 64 × 64 skin file">${ic('upload', 15)}Upload skin</button></div>
      <div class="scroll" style="flex:1"><div class="skgrid">${D.skWait ? '<div class="sk skc" aria-hidden="true"><span class="skfig skel"></span><i class="skel b"></i></div>'.repeat(4) : D.skins.map((s, i) => `<div class="sk ${S.skinSel === i ? 'on' : ''}" role="button" tabindex="0" data-a="skinpick" data-v="${i}" data-ctx="skin" data-id="${i}">
          <span class="skfig">${fig(s, 0.62)}</span><span class="sknm"><b>${esc(s.n)}</b><span>${i === 0 ? 'Equipped' : 'Saved'} · ${arms(s, i)}</span></span>
          ${i === 0 ? `<span class="skok">${ic('check', 13, 3)}</span>` : `<button class="skdel" data-a="dlg" data-v="deleteSkin" data-x="${i}" title="Delete this skin">${ic('trash', 15)}</button>`}</div>`).join('')}
        <button class="sk add" data-a="${window.sour ? 'skinupload' : 'toast'}" data-v="Pick a skin file to save">${ic('plus', 24, 2)}<b>Add a skin</b></button></div></div>
    </section>
    <section class="skin-stage frost">
      <div class="sktop"><div class="seg" style="width:170px">${['classic', 'slim'].map((m) => `<button class="${S.skinModel === m ? 'on' : ''}" data-a="skinmodel" data-v="${m}">${m[0].toUpperCase() + m.slice(1)}</button>`).join('')}</div></div>
      ${window.LIVE_SK3D && window.LIVE_SK3D() && sk.src ? '<div class="stage3d" id="skstage3d" style="flex:1"></div>' : `<div class="stage" style="flex:1">${fig(sk, 1.9)}<div class="floor" style="bottom:9%"></div></div>`}
      <div class="skbar"><b>${esc(sk.n)}</b>${S.skinSel === 0 && window.LIVE_SKINREVERT && window.LIVE_SKINREVERT() ? `<button class="btn ghost" data-a="skinrevert" ${busy ? 'disabled' : ''} ${tip('Revert to original', 'Restores the skin this account had before you changed it here')}>${ic('reset', 15)}Revert</button>` : ''}${dirty ? `<button class="btn pri" data-a="skinapply" ${busy ? 'disabled' : ''}>${busy ? 'Changing skin' : S.skinSel === 0 ? 'Save skin' : 'Use this skin'}</button>` : `<span class="btn skeq">${ic('check', 15, 2.4)}Equipped</span>`}</div>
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
      return `<i style="background:${m ? `rgba(24,146,42,${(H ? .18 + .8 * Math.min(1, H.m / L.heatMax) : .18 + v * .8).toFixed(2)})` : 'rgba(255,255,255,.05)'}" ${tip(m ? hm(m) : 'Did not play', [back === 0 ? 'Today' : dayName(back)].concat(m ? (H ? H.tip.split(' · ').slice(1) : [`${sessOf(m)} session${sessOf(m) > 1 ? 's' : ''}`]) : []).join(' · '))}></i>`; }).join(''); }).join('');
  const tsum = TS.reduce((a, x) => a + x[1], 0) || 1, psum = BP.reduce((a, x) => a + x[1], 0) || 1;
  const tmax = (TS[0] || [0, 1])[1] || 1, pmax = (BP[0] || [0, 1])[1] || 1;
  return `<div data-key="pg-pt" class="page y9 ${once('pg-pt', 'enter')}">${YouHead(`<div class="seg" style="width:300px">${[['7', 'Last 7 days'], ['30', 'Last 30 days'], ['all', 'All time']].map(([k, n]) => `<button class="${S.ptRange === k ? 'on' : ''}" data-a="ptrange" data-v="${k}">${n}</button>`).join('')}</div>`)}<div class="scroll" data-sk="pt">
    <div class="pt">
      <div style="display:flex;flex-direction:column;gap:16px;min-width:0">
        <div class="stat3">${(L ? L.stats : [['Played', '14h 02m', 'Was 19h 35m the week before'], ['Sessions', '45', 'Longest: 1h 48m on Friday'], ['Streak', '46 days', 'Since 24 Sep. Play today to keep it going.'], ['Average session', '19m', 'Up 3m on the week before']]).map(([a, b, h]) => `<div class="frost" ${tip(a, h)}><span>${a}</span><b class="num">${b}</b></div>`).join('')}</div>
        <section class="pt-card frost"><div style="display:flex;justify-content:space-between;align-items:baseline"><h3>${L ? L.dayTitle : 'By day'}</h3><span style="font-size:12.5px;color:var(--faint)">${L ? L.dayNote : '5h 33m less than the week before'}</span></div>
          ${L ? area9(L.bars.map((b) => b.m), L.bars.map((b) => b.l), L.bars.map((b) => [b.t, b.m ? b.h : 'Did not play']), L.bars.findIndex((b) => b.on), { card: 1 }) : area9(D.week.map((d) => d[1]), ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'], D.week.map(([, m], i) => [i === 6 ? 'Today' : dayName(6 - i), hm(m)]), 6, { card: 1 })}</section>
        <section class="pt-card frost"><div style="display:flex;justify-content:space-between;align-items:baseline"><h3>Last 6 months</h3><span class="legend">Less<i style="background:rgba(255,255,255,.05)"></i><i style="background:rgba(47,194,74,.3)"></i><i style="background:rgba(47,194,74,.55)"></i><i style="background:rgba(47,194,74,.8)"></i><i style="background:rgba(47,194,74,.98)"></i>More</span></div>
          <div class="heat" style="--hw:${HW}">${heat}</div>
          <div class="heatnote">${(L ? L.notes : [['Best day', 'Saturday, 7 Nov', '3h 41m on Hypixel'], ['Most active', 'Evenings', '7 to 10 pm'], ['Days played', '139 of 182', '76% of days'], ['Longest streak', '46 days', 'Still going']]).map(([a, b, c]) => `<div><b>${a}</b><span>${b}</span><small>${c}</small></div>`).join('')}</div></section>
      </div>
      <div style="display:flex;flex-direction:column;gap:16px">
        <section class="pt-card frost"><h3>Top servers</h3>${TS.map(([n, m]) => `<div class="hbar" ${tip(n, `${hm(m)} · ${Math.round((m / tsum) * 100)}% of your time`)}><b style="font-size:13px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${n}</b><i style="width:${(m / tmax) * 100}%"></i><span>${hm(m)}</span></div>`).join('') || '<p class="anote">No playtime yet</p>'}</section>
        <section class="pt-card frost"><h3>By profile</h3>${BP.map(([n, m, mod]) => `<div class="hbar" ${tip(n, `${hm(m)} · ${Math.round((m / psum) * 100)}% of your time`)}><b style="font-size:13px">${n}</b><i style="width:${(m / pmax) * 100}%;background:${(L ? mod : n === 'Modern') ? 'var(--v1211)' : 'var(--zest)'}"></i><span>${hm(m)}</span></div>`).join('') || '<p class="anote">No playtime yet</p>'}</section>
        <section class="pt-card frost" style="gap:0"><div style="display:flex;align-items:center;justify-content:space-between;margin-bottom:8px"><h3 style="margin:0">Recent sessions</h3><button class="btn sm ghost" data-a="ptall">All sessions${ic('right', 13, 2.4)}</button></div>${SE.map((s) => `<div class="srow"><span class="t"><b>${esc(s.srv)}</b><span>${s.when} · ${esc(s.prof)}</span></span><b class="num" style="font-size:13px">${s.len}</b></div>`).join('') || '<p class="anote">No playtime yet</p>'}</section>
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
  const rm = (f) => `<button class="ibtn sfx" data-a="dlg" data-v="rmShotFolder" data-x="${esc(f)}" title="Remove folder" aria-label="Remove ${esc(f)}">${ic('x', 14, 2.2)}</button>`;
  const chip = (f) => `<button class="chip ${S.shotF === f ? 'on' : ''}" data-a="shotf" data-v="${esc(f)}">${esc(f)}<small>${shotCount(f)}</small></button>${S.shotF === f && f !== 'All' ? rm(f) : ''}`;
  const folderRow = `<div class="chips shotfs">${chip('All')}${pills.map(chip).join('')}${fs.length > SHOT_PILLS || fs.length ? `<button class="chip ${moreOn ? 'on' : ''}" data-a="shotfmenu" ${tip('Folders', 'Every folder, in your order. Drag to reorder.')}>${moreOn ? esc(S.shotF) + `<small>${shotCount(S.shotF)}</small>` : more.length ? `More<small>${more.length}</small>` : 'Folders'}${ic('down', 13, 2.4)}</button>${moreOn ? rm(S.shotF) : ''}` : ''}</div>`;
  const zoom = view === 'all' ? `<div class="shotzoom" ${tip('Size', 'Ctrl + scroll works too')}><button class="ibtn" data-a="shotzoom2" data-v="-1" ${z === 0 ? 'disabled' : ''} aria-label="Smaller">${ic('minus', 15, 2.4)}</button><button class="ibtn" data-a="shotzoom2" data-v="1" ${z === 4 ? 'disabled' : ''} aria-label="Bigger">${ic('plus', 15, 2.4)}</button></div>` : '';
  const views = `<div class="seg shotviews">${[['years', 'Years'], ['months', 'Months'], ['all', 'All']].map(([k, n]) => `<button class="${view === k ? 'on' : ''}" data-a="shotv" data-v="${k}">${n}</button>`).join('')}</div>`;
  const head = sel
    ? `<span class="shotseln" id="shotseln">${selN(sel.length)}</span><button class="btn" data-a="shotselall">${list.length && list.every((s) => sel.includes(s[0])) ? 'Select none' : 'Select all'}</button>
       <button class="btn" data-a="shotcopymany" ${sel.length ? '' : 'disabled'} ${tip('Copy', 'Paste into a folder, Discord or a chat')}>${ic('copy', 15)}Copy</button>
       <button class="btn" data-a="shotexport" ${sel.length ? '' : 'disabled'} ${tip('Save to folder', 'Copies them into a folder you pick')}>${ic('download', 15)}Save to folder</button>
       <button class="btn danger" data-a="dlg" data-v="deleteShots" ${sel.length ? '' : 'disabled'}>${ic('trash', 15)}Delete</button><button class="btn" data-a="shotselx">Done</button>`
    : `${views}${zoom}<button class="btn" data-a="shotsel" ${tip('Select', 'Click, drag across, or shift-click a run')}>${ic('check', 15, 2.3)}Select</button><button class="btn" data-a="${window.sour ? 'shotaddfolder' : 'toast'}" data-v="Pick a folder to include">${ic('plus', 15, 2.3)}Add folder</button>`;
  let body;
  if (!list.length) body = `<div class="shotempty">${S.shotF === 'All' ? 'No screenshots yet. Press F2 in game to take one.' : 'No screenshots in this folder.'}</div>`;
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
  return `<div data-key="pg-shots" class="page y9 ${once('pg-shots', 'enter')}">${YouHead()}
    <div class="shotbar">${folderRow}<i class="sp"></i>${head}</div><div class="scroll" data-sk="shots">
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
    ['Your ' + PCW, [['Processor', pc.cpu + ', ' + pc.threads + ' threads'], ['Graphics card', pc.gpu], ['Graphics driver', pc.driver], ['Memory', pc.ramGb + ' GB'], ['System', PERF_OS[pc.os] || pc.os]]],
    ['Game', [['Version', r.game + ', Sour Client ' + r.client], ['Settings', s.width + ' x ' + s.height + ', ' + s.chunks + ' chunks, shaders ' + (s.shaders ? 'on' : 'off') + ', ' + (s.vulkan ? 'Vulkan' : 'OpenGL')]]],
  ];
}
const perfReport = (r) => perfRows(r).map(([h, rows]) => `<div class="sbox" style="flex:none"><div class="sbox-h" style="padding:4px 0 2px"><h3>${h}</h3></div>${rows.map(([k, v]) => `<div class="kv" style="padding:6px 0"><span style="color:var(--mute);font-size:13px">${k}</span><b style="font-size:13px;text-align:right">${esc(String(v))}</b></div>`).join('')}</div>`).join('');
const SETS = [['account', 'Account', 'users'], ['gold', 'Sour Gold', 'crown'], ['appearance', 'Appearance', 'image'], ['launcher', 'Launcher', 'monitor'], ['game', 'Game', 'play'], ['privacy', 'Privacy', 'shield'], ['notifications', 'Notifications', 'bell'], ['about', 'About', 'info']];
const tg = (k, label, hint) => `<div class="kv"><span class="t"><b>${label}</b><span>${hint}</span></span><button class="tog ${S.prefs[k] ? 'on' : ''}" data-a="pref" data-v="${k}" aria-label="${label}"></button></div>`;
function Settings() {
  const sec = S.setSec;
  let main = '';
  if (sec === 'account') main = `<div class="sbox frost"><div class="sbox-h"><h3>Accounts on this ${PCW}</h3><p>Switch from the account menu at the top right.</p></div>
    ${D.accounts.map((a) => `<div class="kv"><span style="display:flex;align-items:center;gap:12px">${head(a.n, 'acc-h')}<span class="t"><b>${a.n}${a.n === 'NovaRunner' ? ' <span class="pill z" style="height:18px">Playing as</span>' : ''}</b><span style="${a.gold ? 'color:var(--gold)' : ''}">${a.sub}</span></span></span><button class="btn sm ghost" data-a="dlg" data-v="signout" data-x="${a.n}">Sign out</button></div>`).join('')}
    <div style="padding:12px 18px 16px"><button class="btn" data-a="dlg" data-v="signin" data-x="add">${ic('plus', 15, 2.3)}Add account</button></div></div>
    <div class="sbox frost"><div class="sbox-h"><h3>Your sourclient.com account</h3><p>Linked to NovaRunner. Cosmetics, friends and playtime are saved to this account.</p></div><div style="padding:8px 18px 16px;display:flex;gap:8px"><button class="btn" data-a="${window.sour ? 'openurl' : 'toast'}" data-v="${window.sour ? 'https://sourclient.com/account' : 'Opens your account page'}">Account page ${ic('ext', 14)}</button></div></div>`;
  else if (sec === 'gold') main = gold() ? `<div class="sbox frost"><div class="sbox-h"><h3 style="color:var(--gold-hi);display:flex;gap:8px;align-items:center">${ic('crown', 18, 2)}${planNow()[0]}</h3><p>${planNow()[1]}</p></div>
      <div style="padding:10px 18px 16px">${perks()}</div><div style="padding:0 18px 16px;display:flex;gap:8px"><button class="btn" data-a="${window.sour ? 'openurl' : 'toast'}" data-v="${window.sour ? 'https://sourclient.com/account' : 'Opens your plan on sourclient.com'}">Manage plan ${ic('ext', 14)}</button></div></div>${codeBoxes()}`
    : `<div class="sbox frost"><div class="sbox-h"><h3>Free plan</h3><p>Sour Gold adds the extras below. All game features are free.</p></div><div style="padding:10px 18px 16px">${perks()}</div><div style="padding:0 18px 16px;display:flex;gap:8px"><button class="btn gold" data-a="dlg" data-v="goldUpsell">${ic('crown', 15, 2)}Get Sour Gold</button></div></div>${codeBoxes()}`;
  else if (sec === 'appearance') { const lk = !gold(), GL = lk ? '<span class="pill g" style="margin-left:6px">Sour Gold</span>' : '';
    // The whole page is Sour Gold: free players see it, every control asks for Gold.
    const ACC = ['#087815', '#3FD7A0', '#9BE04A', '#33B9E0', '#7FA6FF', '#E0A63F', '#E05A8B'], own = !ACC.includes(String(S.accent).toUpperCase());
    main = `${lk ? `<div class="sbox frost lookgate"><span class="lg-t"><b>${ic('crown', 16, 2.1)}Make the launcher yours with Sour Gold</b><span>Pick a background, glass style and accent colour.</span></span><button class="btn gold" data-a="dlg" data-v="goldUpsell" data-x="look">${ic('crown', 15, 2)}Get Sour Gold</button></div>` : ''}
    <div class="sbox frost"><div class="sbox-h"><h3>Background</h3><p>Shown on Home and blurred behind other pages.</p></div>
      <div class="bgpick">${D.bgs.map((b) => `<button class="${S.bg === b.k ? 'on' : ''}" style="background-image:url('${esc(b.k === 'profile' ? bigArt(prof(S.sel)) : `a/bg/${b.k}.jpg`)}')" data-a="bg" data-v="${b.k}"><span>${b.n}</span></button>`).join('')}${UPS().map((u) => `<div class="up9"><button class="${S.bg === 'custom' && S.bgUrl === u.url ? 'on' : ''}" style="background-image:url('${u.url}')" data-a="bg" data-v="custom" data-x="${esc(u.k)}"><span>${esc(u.n)}</span></button>${upDel(u)}</div>`).join('')}<button class="add9" ${gold() ? 'data-a="setbgpick"' : 'data-a="dlg" data-v="goldUpsell"'}>${ic(gold() ? 'upload' : 'lock', 18)}Upload picture</button></div></div>
    <div class="sbox frost ${lk ? 'locked' : ''}"><div class="sbox-h"><h3>Glass and light${GL}</h3><p>Changes apply immediately.</p></div>
      <div class="sliders">${[['frost', 'Glass darkness', 40, 100, '%'], ['fblur', 'Glass blur', 0, 60, 'px'], ['tint', 'Green tint', 0, 30, '%'], ['vig', 'Vignette', 0, 100, '%'], ['dim', 'Background dim', 0, 85, '%'], ['bgblur', 'Background blur', 0, 16, 'px']].map(([k, n, mn, mx, u]) => `<div class="slab"><label for="ap-${k}">${n}</label><output id="apo-${k}">${S[k]}${u}</output><input type="range" class="range" id="ap-${k}" min="${mn}" max="${mx}" value="${S[k]}" style="--p:${((S[k] - mn) / (mx - mn)) * 100}%" data-in="ap" data-k="${k}" data-u="${u}" ${lk ? 'disabled' : ''}></div>`).join('')}</div>
      <div style="padding:0 18px 16px"><button class="btn sm ghost" data-a="dlg" data-v="restore">${ic('reset', 14)}Restore defaults</button></div></div>
    <div class="sbox frost ${lk ? 'locked' : ''}"><div class="sbox-h"><h3>Accent colour${GL}</h3><p>Used for buttons, selections and progress.</p></div>
      <div style="padding:10px 18px 18px" class="swatches acc">${ACC.map((c) => `<button class="${String(S.accent).toUpperCase() === c ? 'on' : ''}" style="background:${c}" data-a="accent" data-v="${c}" title="${c}"></button>`).join('')}
        <span class="accsep"></span>
        ${lk ? `<button class="accown" data-a="accent" data-v="#087815" title="Pick any colour">${ic('plus', 16, 2.2)}</button>`
          : `<label class="accown ${own ? 'on' : ''}" title="Pick any colour" style="${own ? `background:${esc(S.accent)}` : ''}">${own ? '' : ic('plus', 16, 2.2)}<input type="color" value="${esc(own ? S.accent : '#2FC24A')}" data-in="accentc"></label>`}
        <span class="acclabel">${own ? `Your colour <b>${esc(String(S.accent).toUpperCase())}</b>` : 'Or pick any colour'}</span></div></div>`; }
  else if (sec === 'launcher') main = `<div class="sbox frost"><div class="sbox-h"><h3>Launcher</h3></div>
      ${tg('startup', 'Start with Windows', 'Open Sour Client when you sign in to Windows')}
      <div class="kv"><span class="t"><b>While you play</b><span>What the launcher does when the game starts</span></span><select class="sel-in" data-in="close">${['Keep open', 'Minimize launcher', 'Hide to system tray'].map((o) => `<option ${S.prefs.close === o ? 'selected' : ''}>${o}</option>`).join('')}</select></div>
      ${tg('autoupd', 'Update automatically', 'Install new launcher builds when Sour Client starts')}${tg('rpc', 'Discord status', 'Show your server and profile on Discord')}${railRow()}
      <div class="kv"><span class="t"><b>Version ${esc((window.LIVE_UPD || { ver: '1.1.13', next: '1.1.14', notes: ['Profile row along the bottom', 'Mods from Modrinth and CurseForge', 'Skins live inside Cosmetics'] }).ver)}</b><span>${S.hasUpdate ? esc((window.LIVE_UPD || { ver: '1.1.13', next: '1.1.14', notes: ['Profile row along the bottom', 'Mods from Modrinth and CurseForge', 'Skins live inside Cosmetics'] }).next) + ' is downloaded and ready' : 'Up to date'}</span></span><button class="btn sm" data-a="${S.hasUpdate ? 'dlg' : window.LIVE_UPD ? 'updcheck' : 'toast'}" data-v="${S.hasUpdate ? 'update' : 'Checked. Up to date'}">${S.hasUpdate ? 'Restart to update' : 'Check for updates'}</button></div>
      ${window.LIVE_CL && window.LIVE_CL.has() ? `<div class="kv"><span class="t"><b>Changelog</b><span>What changed in every version</span></span><button class="btn sm" data-a="changelog">${ic('list', 14)}Open</button></div>` : ''}</div>`;
  else if (sec === 'game') main = `<div class="sbox frost"><div class="sbox-h"><h3>All profiles</h3><p>Each profile can change memory and window size on its Settings tab.</p></div>
      <div class="kv" style="grid-template-columns:1fr"><div class="slab"><label for="dmem">Default memory for new profiles</label><output id="dmemo">4 GB</output><input id="dmem" type="range" class="range" min="2" max="12" value="4" style="--p:20%" data-in="dmem"></div></div>
      ${tg('multi', 'Run more than one game', 'Lets you open two profiles at once')}${tg('verify', 'Check files before launch', 'Checks game files before Minecraft starts')}${tg('repair', 'Repair broken files', 'Re-downloads files that fail the check')}${tg('console', 'Show the game log', 'Opens a live log window beside the game')}</div>
    <div class="sbox frost"><div class="sbox-h"><h3>Mods</h3><p>Updates mods from Modrinth and CurseForge, including ones you added yourself. Each profile can change this on its Mods tab.</p></div>
      <div class="kv"><span class="t"><b>Mod updates</b><span>${S.prefs.modUpd === 'auto' ? 'Installs updates before the game starts' : S.prefs.modUpd === 'ask' ? 'Shows available updates before the game starts' : 'Updates are installed from the Mods tab'}</span></span><div class="seg" style="padding:2px">${[['auto', 'Automatic'], ['ask', 'Ask first'], ['off', 'Manual']].map(([k, n]) => `<button class="${S.prefs.modUpd === k ? 'on' : ''}" style="padding:4px 10px" data-a="modupd" data-v="${k}">${n}</button>`).join('')}</div></div>
      ${tg('modFix', 'Fix broken mods', 'Repairs damaged files, adds missing dependencies and disables mods that crash the game')}${tg('modBackup', 'Back up before changing a mod', 'Old files are kept in the profile’s Backups folder for 30 days')}</div>`;
  else if (sec === 'privacy') main = `<div class="sbox frost"><div class="sbox-h"><h3>Your public profile</h3><p>Choose what the players page on sourclient.com shows about you.</p></div>
      ${[['on', 'Appear on the players page', 'Players can find you by name'], ['playtime', 'Playtime', 'Hours you have played'], ['plan', 'Plan', 'Free or Sour Gold'], ['cosmetics', 'Cosmetics', 'What you own and wear'], ['joined', 'Join date', 'When you first played']].map(([k, n, h]) => `<div class="kv"><span class="t"><b>${n}</b><span>${h}</span></span><button class="tog ${S.pub[k] ? 'on' : ''}" data-a="pub" data-v="${k}"></button></div>`).join('')}</div>`;
  else if (sec === 'notifications') main = `<div class="sbox frost"><div class="sbox-h"><h3>Notifications</h3></div>${tg('nfReq', 'Friend requests', 'When someone adds you')}${tg('nfOnline', 'Friends come online', 'Only friends you have starred')}${tg('nfMsg', 'Messages', 'New chats while the launcher is open')}${tg('nfUpd', 'Updates', 'When a new version is ready')}${tg('nfSound', 'Sounds', 'Play a sound with each one')}</div>`;
  else main = `<div class="sbox frost"><div class="sbox-h"><h3>Sour Client ${esc((window.LIVE_UPD && window.LIVE_UPD.ver) || '1.1.13')}</h3><p>Launcher, 1.8.9 client and 1.21.11 client.</p></div>
      <div class="kv"><span class="t"><b>About Sour Client</b><span>Version, channel and legal information</span></span><button class="btn sm" data-a="dlg" data-v="about">${ic('info', 14)}About</button></div>
      <div class="kv"><span class="t"><b>Welcome tour</b><span>A short tour of the launcher</span></span><button class="btn sm" data-a="tour">${ic('play', 12)}Replay tour</button></div>
      <div class="kv"><span class="t"><b>Setup guide</b><span>Repeat the first-time setup</span></span><button class="btn sm" data-a="ob">Open setup guide</button></div>
      <div class="kv"><span class="t"><b>Legal</b><span>Terms of Use, Privacy Policy and third party notices</span></span><span style="display:flex;gap:6px"><button class="btn sm ghost" data-a="toast" data-v="Opens Terms of Use">Terms</button><button class="btn sm ghost" data-a="toast" data-v="Opens Privacy Policy">Privacy</button><button class="btn sm ghost" data-a="toast" data-v="Opens third party notices">Third party</button></span></div></div>`;
  if (window.LIVE_SET && window.LIVE_SET[sec]) main = window.LIVE_SET[sec](main);
  return `<div data-key="pg-set" class="page ${once('pg-set', 'enter')}"><div class="phead" style="padding-top:18px"><h1>Settings</h1></div>
    <div class="set"><nav class="set-nav frost">${SETS.map(([k, n, i]) => `<button class="${sec === k ? 'on' : ''}" data-a="setsec" data-v="${k}">${ic(i, 17)}${n}${k === 'gold' && gold() ? '<span class="pill g" style="margin-left:auto;height:18px">' + (window.LIVE_SET ? window.LIVE_SET.goldPill() : 'Lifetime') + '</span>' : ''}</button>`).join('')}</nav>
      <div class="scroll" data-sk="set-${sec}" style="min-height:0"><div class="set-main ${once('set-' + sec, 'ob-anim')}">${main}</div></div></div></div>`;
}
/* Settings > Launcher: what the bottom bar shows. Same switch as the Profiles page's sort menu. */
const railRow = () => `<div class="kv"><span class="t"><b>Profiles on Home</b><span>${UIP.rail === 'pinned' ? 'Pinned profiles only' : 'Pinned profiles, then recently played'}</span></span><div class="seg" style="padding:2px">${[['both', 'Pinned and recent'], ['pinned', 'Pinned only']].map(([k, n]) => `<button class="${UIP.rail === k ? 'on' : ''}" style="padding:4px 10px" data-a="prail" data-v="${k}">${n}</button>`).join('')}</div></div>
  <div class="kv"><span class="t"><b>Profile cards</b><span>${UIP.hsize === 'small' ? 'Small cards beside Play' : 'Large cards below Play'}</span></span><div class="seg" style="padding:2px">${[['large', 'Large'], ['small', 'Small']].map(([k, n]) => `<button class="${UIP.hsize === k ? 'on' : ''}" style="padding:4px 10px" data-a="hsize" data-v="${k}">${n}</button>`).join('')}</div></div>`;
const PERKS = [['image', 'Your own cloak'], ['cape', 'Gold cloaks'], ['crown', 'Gold name and icons'], ['wand', 'Accent colours'], ['monitor', 'Your own background'], ['move', 'Your own home layout'], ['play', 'Several games at once'], ['coin', '10% off the store'], ['ban', 'No launcher ads'], ['chat', 'Priority support']];
/* What the Gold pop-up says, by what was pressed: title, line, and the perk it is about (left out of the list below). */
const GOLD_WHY = {
  all: ['Get more with Sour Gold', 'Extras for your player and your launcher. All game features are free.'],
  cloak: ['Wear your own cloak', 'Upload any image or GIF and wear it in game with Sour Gold. Other Sour Client players see it too.', 'Your own cloak'],
  home: ['Arrange your Home page', 'Add, move and resize widgets with Sour Gold.', 'Your own home layout'],
  accent: ['Pick your accent colour', 'Change the colour of buttons, selections and progress bars with Sour Gold.', 'Accent colours'],
  background: ['Use your own background', 'Set any picture as the launcher background with Sour Gold.', 'Your own background'],
  look: ['Change the launcher’s look', 'Pick a background, glass style and accent colour with Sour Gold.', 'Accent colours'],
  multi: ['Play several games at once', 'Open more than one profile at the same time with Sour Gold.', 'Several games at once'],
};
const perks = (skip) => `<div class="perks">${PERKS.filter((p) => p[1] !== skip).map(([i, t]) => `<div>${ic(i, 16)}<span>${t}</span></div>`).join('')}</div>`;
/* What this account's plan is, from the server's own answer (standing.get, kept in window.LIVE_PLAN): [title, line]. */
const planNow = () => { const p = window.LIVE_PLAN || (window.sour ? {} : { lifetime: true }), dev = window.sour && D.me && D.me.tier === 'developer';
  if (p.lifetime || dev) return ['Sour Gold, lifetime', 'Your plan has no end date.'];
  return ['Sour Gold', p.expiresAt ? 'Active until ' + new Date(p.expiresAt).toLocaleDateString('en-GB', { day: 'numeric', month: 'long', year: 'numeric' }) + '.' : 'Your plan is on your sourclient.com account page.']; };
const codeBoxes = () => codeBoxes2();

/* ------------------------------------------------------------------ menus */
function Menu() {
  const m = S.menu; if (!m) return '';
  const st = `left:${m.x}px;top:${m.y}px;${m.up ? 'transform-origin:bottom left;' : ''}${m.w ? 'width:' + m.w + 'px;' : ''}`;
  let h = '';
  if (m.type === 'account') h = AcctMenu();
  else if (m.type === 'notifs' && window.LIVE_NT) { const nt = window.LIVE_NT(); h = `<div style="display:flex;justify-content:space-between;align-items:center;padding:8px 10px 6px"><b style="font-family:var(--display);font-size:15px">Notifications</b><span style="display:flex;gap:2px">${nt.items.length ? '<button class="btn sm ghost" data-a="ntclearnow">Clear all</button>' : ''}<button class="ibtn" style="width:32px;height:32px" data-a="go" data-v="settings:notifications" title="Notification settings">${ic('gear', 16)}</button></span></div>
    ${nt.items.length ? `<div style="max-height:420px;overflow-y:auto">${nt.items.map((n) => `<div class="notif" data-a="ntread" data-v="${esc(n.id)}" style="cursor:${n.link ? 'pointer' : 'default'}"><span class="dlg-ico${n.type === 'creator' ? ' gold' : ''}" style="width:34px;height:34px;border-radius:9px;flex-shrink:0">${ic(n.icon, 16)}</span><div class="t" style="flex:1;min-width:0"><b>${esc(n.title)}</b>${n.body ? `<span style="color:var(--mute)">${esc(n.body)}</span>` : ''}<span>${esc(n.ago)}</span></div><button class="nt-x" data-a="ntdel" data-v="${esc(n.id)}" title="Clear">${ic('x', 13)}</button></div>`).join('')}</div>` : `<div style="padding:22px 12px 26px;text-align:center;color:var(--faint);font-size:13px">${nt.error ? 'Notifications couldn’t be loaded. Try again later.' : 'No notifications yet. Friend requests, creator news and announcements show here.'}</div>`}`; }
  else if (m.type === 'notifs') h = `<div style="display:flex;justify-content:space-between;align-items:center;padding:8px 10px 6px"><b style="font-family:var(--display);font-size:15px">Notifications</b><span style="display:flex;gap:2px"><button class="btn sm ghost" data-a="closemenu">Clear all</button><button class="ibtn" style="width:32px;height:32px" data-a="go" data-v="settings:notifications" title="Notification settings">${ic('gear', 16)}</button></span></div>
    <div class="notif">${head('mossy_rook')}<div class="t" style="flex:1"><b>mossy_rook wants to be friends</b><span>4 minutes ago</span><span style="display:flex;gap:6px;margin-top:6px"><button class="btn sm pri" data-a="toast" data-v="You and mossy_rook are friends">Accept</button><button class="btn sm ghost" data-a="closemenu">Ignore</button></span></div></div>
    <div class="notif"><span class="dlg-ico" style="width:34px;height:34px;border-radius:9px">${ic('download', 16)}</span><div class="t"><b>Sour Client 1.1.14 is ready</b><span>Restart when you’re done playing</span></div></div>
    <div class="notif">${head('pixelfox')}<div class="t"><b>pixelfox: did the texture mixer work?</b><span>1 hour ago</span></div></div>
    <div class="notif"><span class="dlg-ico gold" style="width:34px;height:34px;border-radius:9px">${ic('spark', 16)}</span><div class="t"><b>Guardian Bear wings are in the store</b><span>Yesterday</span></div></div>`;
  else if (m.type === 'prof') h = ProfMenu(m);
  else if (m.type === 'allprof') h = `<div style="display:flex;justify-content:space-between;align-items:center;padding:6px 8px 10px"><b style="font-family:var(--display);font-size:15px">Pick a profile</b><button class="btn sm ghost" data-a="go" data-v="profiles">Manage ${ic('right', 14)}</button></div>
    <div class="apgrid">${[...PR().filter((p) => pinned(p.id)), ...PR().filter((p) => !pinned(p.id))].map((p) => `<div class="apwrap" data-flip="ap-${p.id}"><button class="pcard ${S.sel === p.id ? 'on' : ''}" style="width:100%" data-a="pick" data-v="${p.id}" data-ctx="prof" data-id="${p.id}">${im(pic(p, 1))}<span class="t"><b>${esc(p.name)}</b>${ver(p)}</span></button><button class="pinb ${pinned(p.id) ? 'on' : ''}" data-a="pin" data-v="${p.id}" title="${pinned(p.id) ? 'Unpin' : 'Pin to Home'}">${ic('pin', 14, 2.2)}</button></div>`).join('')}
      <button class="pcard" style="width:auto;justify-content:center;color:var(--mute)" data-a="dlg" data-v="newProfile">${ic('plus', 18, 2.3)}<b style="font-family:var(--display)">New profile</b></button></div>`;
  else if (m.type === 'discprof') h = ToMenu();
  else if (m.type === 'proflay') { const chk = (on) => on ? `<span style="margin-left:auto;color:var(--zest-txt)">${ic('check', 15, 2.4)}</span>` : '';
    h = `<div class="mhead">View</div><div class="seg" style="margin:2px 6px 6px">${PVIEW.map(([k, n]) => `<button class="${UIP.pv === k ? 'on' : ''}" data-a="pview" data-v="${k}">${n}</button>`).join('')}</div><div class="msep"></div><div class="mhead">Sort</div>${PSORT.map(([k, l]) => `<button class="mi" data-a="psort" data-v="${k}">${l}${chk(UIP.ps === k)}</button>`).join('')}<div class="msep"></div>
      <div class="mhead">Group</div>${PGROUP.map(([k, l]) => `<button class="mi" data-a="pgroup" data-v="${k}">${l}${chk(UIP.pg === k)}</button>`).join('')}<div class="msep"></div>
      <div class="mhead">On Home</div>${[['both', 'Pinned, then recent'], ['pinned', 'Pinned only']].map(([k, l]) => `<button class="mi" data-a="prail" data-v="${k}">${l}${chk(UIP.rail === k)}</button>`).join('')}`; }
  else if (m.type === 'report') h = `<button class="mi" data-a="dlg" data-v="report">${ic('cape', 17)}Report a cloak…</button><button class="mi" data-a="dlg" data-v="reportPick">${ic('chat', 17)}Report a chat…</button>`;
  else if (m.type === 'mod') { const r = pmods(prof(S.detail || 'g')).find((x) => x.n === m.id) || {}; h = `${r.unknown ? '' : `<button class="mi" data-a="modvers" data-v="${esc(m.id)}">${ic('layers', 17)}Change version</button>`}<button class="mi" data-a="modpin" data-v="${esc(m.id)}">${ic('pin', 16)}${r.pin ? 'Unlock version' : 'Lock version'}</button>${!window.sour ? `<button class="mi" data-a="toast" data-v="Opens ${esc(m.id)} on modrinth.com">${ic('ext', 16)}View on Modrinth</button>` : r.site ? `<button class="mi" data-a="modview" data-v="${esc(m.id)}">${ic('search', 16)}View in Discover</button>` : ''}<button class="mi" data-a="${window.sour ? 'modsfolder' : 'toast'}" data-v="Opens the mods folder">${ic('folder', 16)}Open file location</button><div class="msep"></div><button class="mi red" data-a="dlg" data-v="removeMod" data-x="${esc(m.id)}">${ic('trash', 16)}Remove</button>`; }
  else if (m.type === 'shotfolders') { const fs = shotFolders();
    h = `<div class="mhead" style="display:flex;justify-content:space-between;align-items:center">${UIP.sfm ? 'Your order' : 'Last picked first'}${UIP.sfm ? `<button class="btn sm ghost" data-a="shotfreset" style="height:24px;padding:0 8px">Sort by last picked</button>` : ''}</div>
      <div class="sflist">${fs.map((f) => `<div class="mi sfrow ${S.shotF === f ? 'on' : ''}" role="button" data-a="shotf" data-v="${esc(f)}" data-sf="${esc(f)}"><span class="sfgrip" ${tip('Drag to reorder')}>${ic('grip', 15)}</span><span class="sfn">${esc(f)}</span><kbd>${shotCount(f)}</kbd><span class="x" data-a="dlg" data-v="rmShotFolder" data-x="${esc(f)}" title="Remove folder">${ic('x', 12, 2.4)}</span></div>`).join('')}</div>
      <div class="msep"></div><button class="mi" data-a="${window.sour ? 'shotaddfolder' : 'toast'}" data-v="Pick a folder to include">${ic('plus', 16, 2.2)}Add folder</button>`; }
  else if (m.type === 'morecats') h = D.types.filter((c) => (chipMore ? chipMore.includes(c.k) : !c.main)).map((c) => `<button class="mi" data-a="cat" data-v="${c.k}">${c.name}<kbd>${D.owned[c.k]}</kbd></button>`).join('');
  else if (m.type === 'shot') h = `<button class="mi" data-a="shotview" data-v="${m.id}">${ic('eye', 17)}View</button><button class="mi" data-a="shotsel" data-v="${m.id}">${ic('check', 17)}${S.shotSel && S.shotSel.includes(m.id) ? 'Unselect' : 'Select'}</button><button class="mi" data-a="${window.sour ? 'shotcopy' : 'toast'}" data-v="${window.sour ? m.id : 'Image copied'}">${ic('copy', 17)}Copy image</button><button class="mi" data-a="${window.sour ? 'shotreveal' : 'toast'}" data-v="${window.sour ? m.id : 'Opens the screenshots folder'}">${ic('folder', 17)}Show in folder</button><button class="mi" data-a="${window.sour ? 'shotopen' : 'toast'}" data-v="${window.sour ? m.id : 'Opens in your photo viewer'}">${ic('ext', 17)}Open in photo viewer</button><div class="msep"></div><button class="mi" data-a="${window.sour ? 'shotcopytrash' : 'toast'}" data-v="${window.sour ? m.id : 'Copied and moved to the ' + BIN}" ${tip('Copy & delete', 'Copies the image, then moves the file to the Recycle Bin')}>${ic('copy', 17)}Copy & delete</button><button class="mi red" data-a="dlg" data-v="deleteShot" data-x="${m.id}">${ic('trash', 17)}Delete</button>`;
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
const hasUpd = (r) => { if (window.LIVE_PM) return !!r.upd && !r.pin; const m = mByName(r.n); return m && !r.pin && r.v !== latest(m).v; };
const isInst = (p, n) => pmods(p).some((r) => r.n === n) || isBund(p, n);
const modAuto = (p) => (S.modAutoP && S.modAutoP[p.id] != null ? S.modAutoP[p.id] : S.prefs.modUpd);

/* The browser shows mods, or resource packs for the same game version (S.mbKind). Each kind keeps its own results. */
const mbPack = () => S.mbKind === 'pack';
// CurseForge is offered for mods only; the choice made there is kept for when Mods is open again.
const mbF = () => (mbPack() ? Object.assign({}, S.mb, { src: 'mr', hideNodl: false }) : S.mb);
const mbKey = (p) => (mbPack() ? 'pack:' : '') + p.ver;
const folNum = (m) => m.foln != null ? m.foln : (parseFloat(m.fol) || 0) * (/M/.test(m.fol) ? 1e6 : /k/i.test(m.fol) ? 1e3 : 1);
function modsFilter(p) {
  const q = S.modQ.toLowerCase(), f = mbPack() ? Object.assign({}, mbF(), { env: 'any', hideClash: false, hideInst: false, hideBund: false, hideSrv: false }) : S.mb;
  const src = cfOut() ? 'mr' : f.src;
  const live = !!window.sour; // the launcher's search already answered the words, category and environment
  let list = (MODS[mbKey(p)] || []).filter((m) => (src !== 'cf' || m.cf) && (live || f.cat === 'all' || m.cats.includes(f.cat))
    && (live || f.env === 'any' || (f.env === 'client' ? m.server === 'unsupported' : m.server !== 'unsupported'))
    // The smart filter: by default only mods you can actually add. Each kind has its own switch.
    && (!f.hideClash || !modWarnOf(m)) && (!f.hideInst || !discFits(m).every((id) => isInst(prof(id), m.n)))
    && (!f.hideBund || !discFits(m).every((id) => isBund(prof(id), m.n))) && (!f.hideNodl || !m.nodl)
    && (!f.hideSrv || m.client !== 'unsupported')
    && (live || !q || (m.n + ' ' + m.d + ' ' + m.a + ' ' + m.cats.join(' ')).toLowerCase().includes(q)));
  const by = { dl: (a, b) => b.dln - a.dln, fol: (a, b) => folNum(b) - folNum(a), upd: (a, b) => b.upd.localeCompare(a.upd), az: (a, b) => a.n.localeCompare(b.n) }[f.sort];
  return by ? list.slice().sort(by) : list;
}
const srcTags = (m) => (mbF().src === 'cf' ? srcTag('cf') : srcTag('mr') + (m.cf && mbF().src === 'all' && !cfOut() ? srcTag('cf') : ''));
function addBtn0(p, m, big) {
  const st = S.inst[m.n], ids = discFits(m), have = ids.filter((id) => isInst(prof(id), m.n)), inst = ids.length > 0 && have.length === ids.length;
  if (ids.every((id) => isBund(prof(id), m.n))) return `<span class="pill" ${big ? 'style="height:38px;padding:0 14px;justify-content:center"' : ''}>${ic('lock', 12)}Comes with Sour Client</span>`;
  if (st === 'wait') return `<button class="btn ${big ? '' : 'sm'}" data-a="dlg" data-v="cfWait" data-x="${esc(m.n)}" ${tip('Waiting for the file', 'Click if the download doesn’t start')}><span class="spin" style="width:13px;height:13px;border-width:2px"></span>Waiting for the file</button>`;
  if (m.nodl && mbF().src === 'cf' && !inst && st !== 'done') return `<button class="btn ${big ? '' : 'sm'}" data-a="dlg" data-v="cfManual" data-x="${esc(m.n)}" ${tip('Download on CurseForge', 'This mod can only be downloaded from the CurseForge website')}>${ic('ext', 14)}${big ? 'Download on CurseForge' : 'On CurseForge'}</button>`;
  // Installed: under the pointer it turns into Remove (undoes an accidental add without leaving Discover).
  if (inst || (st === 'done' && !have.length)) return `<button class="btn ${big ? '' : 'sm'} instrm" data-a="discrm" data-v="${esc(m.n)}" ${big ? 'style="height:38px"' : ''}><span class="ir-a">${ic('check', 12, 2.6)}Installed</span><span class="ir-b">${ic('trash', 13)}Remove</span></button>`;
  if (st === 'err') return `<button class="btn ${big ? '' : 'sm'} danger" data-a="modadd" data-v="${esc(m.n)}">${ic('reset', 14)}Try again</button>`;
  if (st && st !== 'done') { const pr = (S.instP || {})[m.n]; return `<span class="btn ${big ? '' : 'sm'}" style="pointer-events:none"><span class="spin" style="width:13px;height:13px;border-width:2px"></span>Adding${pr ? ' ' + pr.done + ' of ' + pr.total : ''}</span>`; }
  if (discEach() && ids.length > 1) return `<button class="btn ${big ? '' : 'sm'} ${m.clash ? '' : 'pri'}" data-a="discinto" data-v="${esc(m.n)}">${ic('download', 14)}${big ? 'Add to profiles…' : 'Add…'}</button>`;
  const left = ids.length - have.length;
  const label = have.length ? (big ? `Add to the other ${left}` : `Add to ${left} more`) : big ? 'Add to ' + (ids.length === 1 ? esc(prof(ids[0]).name) : ids.length + ' profiles') : 'Add';
  return `<button class="btn ${big ? '' : 'sm'} ${m.clash ? '' : 'pri'}" data-a="modadd" data-v="${esc(m.n)}">${ic('download', 14)}${label}</button>`;
}
/* Discover's target: the profile picked there, else the one Play starts. */
let discProf = () => (S.discP && D.profiles.find((x) => x.id === S.discP)) || D.profiles.find((x) => x.id === S.sel) || D.profiles[0] || null;
/* Discover's profiles. By default it opens on a screen where you tick one or more profiles; with more
   than one, the search runs for each version + loader and every mod says which of them it fits (live.js). Settings >
   Launcher can bring back the single "Install to" dropdown instead. */
const discMulti = () => S.page === 'discover' && (S.discPs || []).length > 1;
/* The first visit asks how to work. 'def' = default profiles (the pick screen, results
   filtered to them); 'each' = no pick first, results cover every profile, and Add asks which profiles (discInto). */
const discEach = () => false; // the page always adds to a named profile; one mod can still be sent elsewhere from its details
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
  if (!p) return `<div data-key="pg-discover" class="page ${once('pg-discover', 'enter')}"><div class="phead"><h1>Discover</h1></div><p class="pnone">Create a profile to add mods.</p></div>`;
  return `<div data-key="pg-discover" class="page disc ${once('pg-discover', 'enter')}">${S.browse ? ModBrowse(p, true) : ''}</div>`;
}
const MB_ICO = { Performance: 'zap', Utility: 'sliders', Visual: 'eye', Social: 'chat', Management: 'layers', Library: 'puzzle', Adventure: 'spark', Minigame: 'play', Equipment: 'shield', Storage: 'folder', 'Game mechanics': 'gear', Maps: 'image', Food: 'spark', Mobs: 'users', Technology: 'code' };
const OPTIM_WARN = 'Sour Client already has its own optimizations. This mod can conflict with them.';
function ModPick(p, m) {
  const tab = S.pickTab || 'about', v0 = latest(m), deps = v0.deps;
  let body = '';
  if (tab === 'about') body = `<p style="margin:0;color:#d6dcd7;font-size:13.5px;line-height:1.55">${esc(m.d)}</p>
    ${deps ? `<div class="bp-note">${ic('puzzle', 15)}<span>Needs ${deps} other ${deps === 1 ? 'mod' : 'mods'} to run. Sour Client adds ${deps === 1 ? 'it' : 'them'} with it.</span></div>` : ''}
    ${OPT_DEPS[m.n] ? `<div class="bp-note">${ic('plus', 15)}<span>Works even better with ${OPT_DEPS[m.n].map(esc).join(', ')}. It’s optional, so add it if you want it.</span></div>` : ''}
    <div class="kvs">${[['Downloads', m.dl], [mbF().src === 'cf' ? 'Likes' : 'Followers', m.fol], ['Updated', fmtDate(m.upd)], ['Newest', esc(v0.v)], ['Runs on', mbF().src === 'cf' || mbPack() ? '' : envOf(m)], ['From', srcTags(m)], ['Licence', mbF().src === 'cf' ? '' : esc(m.lic || 'Unknown')]].filter(([a, b]) => b && b !== '0').map(([a, b]) => `<div><span>${a}</span><b>${b}</b></div>`).join('')}</div>
    <div class="chips">${m.cats.map((c) => `<span class="pill">${c}</span>`).join('')}</div>`;
  else if (tab === 'versions') body = `<div class="vlist">${m.versions.map((v, i) => `<div class="vrow"><span class="t"><b>${esc(v.v)}</b><span>${fmtDate(v.d)} · ${v.mb} MB${v.deps ? ' · needs ' + v.deps : ''}</span></span>${v.ch !== 'release' ? `<span class="pill" style="color:#e8b75a">${v.ch === 'beta' ? 'Beta' : 'Alpha'}</span>` : i === 0 ? '<span class="pill z">Newest</span>' : ''}
      <button class="btn sm ${i ? 'ghost' : ''}" data-a="modaddv" data-v="${esc(m.n)}" data-x="${esc(v.v)}">Add</button></div>`).join('')}</div>`;
  else body = `<div class="clog">${m.versions.slice(0, 4).map((v) => `<div><b>${esc(v.v)}</b><span>${fmtDate(v.d)}</span><ul>${(v.log.map(cleanLog).filter(Boolean).slice(0, 4).map((l) => `<li>${esc(l)}</li>`).join('')) || '<li>No notes for this version.</li>'}</ul></div>`).join('')}</div>`;
  return `<aside class="bpick frost ${once('pick-' + m.n, 'ob-anim')}"><div class="bp-h">${modIco(m, 56)}
      <span class="t"><b>${esc(m.n)}</b><span>by ${esc(m.a)}</span></span><button class="ibtn" data-a="modpick" data-v="" title="Close">${ic('x', 17)}</button></div>
    <div class="bp-a">${S.inst[m.n] === 'busy' ? (() => { const pr = (S.instP || {})[m.n], many = pr && pr.total > 1; return `<div class="iprog" role="status"><div class="ip-h"><b>Adding ${esc(many ? pr.current : m.n)}</b>${many ? `<span>${pr.done} of ${pr.total}</span>` : ''}</div><div class="track ${many ? '' : 'go'}"><i${many ? ` style="width:${Math.round((pr.done - 0.5) / pr.total * 100)}%"` : ''}></i></div>${many && pr.current !== m.n ? `<small>${esc(m.n)} needs this mod</small>` : ''}</div>`; })() : addBtn(p, m, true)}
      ${S.page === 'discover' && !mbPack() ? `<button class="btn" data-a="discinto" data-v="${esc(m.n)}">${ic('layers', 16)}Install to other profiles</button>` : ''}</div>
    ${S.inst[m.n] === 'err' ? `<div class="clash err">${ic('alert', 13)}The download didn’t finish. Try again or pick another version.</div>` : ''}
    ${!mbPack() && (m.clash || (m.optim && !isBund(p, m.n))) ? `<div class="clash">${ic('alert', 13)}${esc(m.clash || OPTIM_WARN)}</div>` : ''}
    <div class="tabs" style="align-self:stretch">${[['about', 'About'], ['versions', 'Versions'], ['log', 'Changelog']].map(([k, n]) => `<button style="flex:1;justify-content:center" class="${tab === k ? 'on' : ''}" data-a="picktab" data-v="${k}">${n}</button>`).join('')}</div>
    <div class="${once('pt-' + m.n + tab, 'ob-anim')}" style="display:flex;flex-direction:column;gap:12px">${body}</div>
    <button class="btn sm ghost" data-a="modpage" data-v="${esc(m.n)}">View on ${mbF().src === 'cf' ? 'CurseForge' : 'Modrinth'} ${ic('ext', 13)}</button></aside>`;
}

/* Asked before the download, not told after it. True = the question is open and nothing is added yet. */
const modWarnOf = (m) => (!mbPack() && !discFits(m).every((id) => isBund(prof(id), m.n)) ? m.clash || (m.optim ? OPTIM_WARN : '') : '');
function warnAdd(m, el) {
  if (!m || !modWarnOf(m)) return false;
  if (S.warnOk === m.n) { S.warnOk = null; return false; }
  openDlg('modWarn', { x: m.n, text: modWarnOf(m), from: el && el.dataset ? { a: el.dataset.a, x: el.dataset.x } : {} }); render(); return true;
}
/* --- the profile's Mods tab: installed list with updates, auto-update, auto-fix */
// Select: several added mods ticked to remove together. It belongs to one profile, and only counts mods still there.
const modPicked = (p) => (S.mSel && S.mSel.id === p.id ? pmods(p).map((r) => r.n).filter((n) => S.mSel.on.includes(n)) : []);
function ModsTab(p) {
  const net = (S.modNet || {})[p.id], rows = pmods(p), ups = net ? [] : rows.filter(hasUpd), auto = modAuto(p);
  // Mock page only: the live list comes from the launcher, and these leftover "Just added" rows outlived a Remove
  // there, drawn under the Comes with Sour Client header until the page was left.
  const extra = window.LIVE_PM ? [] : Object.keys(S.inst).filter((k) => S.inst[k] === 'done' && !rows.some((r) => r.n === k));
  const fixed = S.modFixed && S.modFixed[p.id], picked = modPicked(p), sel = !!S.mSel && S.mSel.id === p.id;
  const bund = (BUND[p.ver] || []).map((b) => bundRow(p.ver, b)), libs = (BUND_LIB[p.ver] || []).map((b) => bundRow(p.ver, b));
  const row = (r) => { const m = mByName(r.n), up = !net && hasUpd(r);
    return `<div class="mrow ${r.on ? '' : 'off'}" ${sel ? `data-a="msel" data-v="${esc(r.n)}" role="checkbox" tabindex="0" aria-checked="${picked.includes(r.n)}"` : `data-ctx="mod" data-id="${esc(r.n)}"`}>${sel ? `<span class="cbox ${picked.includes(r.n) ? 'on' : ''}">${picked.includes(r.n) ? ic('check', 14, 3) : ''}</span>` : ''}${modIco(m)}<span class="t"><b>${esc(r.n)}${r.pin ? ` <span class="pill" style="height:18px;margin-left:4px" ${tip('Version locked', 'Updates are off for this mod')}>${ic('pin', 11)}${esc(r.v)}</span>` : ''}</b><span>${[m.a, r.v].filter(Boolean).map(esc).join(' · ')}</span><small>${r.optim && r.on ? '<span style="color:#e8b75a;margin-right:6px">Can conflict with Sour Client’s own optimizations</span>' : ''}${r.unknown ? 'Not found on Modrinth or CurseForge. It stays on the version you added.' : `${r.file ? '<span style="margin-right:6px">Added from a file, found on</span>' : ''}${r.file ? srcTag(r.src || 'mr') : ''}`}</small></span>
      ${sel ? '' : `${up ? `<button class="btn sm upbtn" data-a="modup" data-v="${esc(r.n)}" ${tip('Update ' + r.n, r.v + ' to ' + (r.upd || latest(m).v))}>${ic('download', 13)}${esc((r.upd || latest(m).v).length > 12 ? 'Update' : r.upd || latest(m).v)}</button>` : ''}
      <button class="tog ${r.on ? 'on' : ''}" data-a="modon" data-v="${esc(r.n)}" title="Turn on or off"></button>
      <button class="ibtn" style="width:32px;height:32px" data-a="modmenu" data-v="${esc(r.n)}" title="More">${ic('dots', 17)}</button>`}</div>`; };
  return `<div class="dbody ${once('db-' + p.id + 'mods', 'ob-anim')}">
    <section class="mlist frost"><div class="mlist-h"><b style="font-family:var(--display);font-size:15px">Installed</b><span class="pill">${rows.length + extra.length + (window.LIVE_PM ? 1 : 2) + bund.length + libs.length + ((S.hand || {})[p.id] || []).length}</span><div style="flex:1"></div>
      ${sel ? `<button class="btn sm ghost" data-a="mselall">${picked.length === rows.length ? 'Clear' : 'Select all'}</button><button class="btn sm ghost" data-a="mseloff">Cancel</button><button class="btn sm danger" data-a="dlg" data-v="removeMods" ${picked.length ? '' : 'disabled'}>${ic('trash', 14)}Remove ${picked.length || ''}</button>` : `${net === 'offline' ? `<span class="pill warn" ${tip("Can't check for updates", 'Modrinth and CurseForge are not responding')}>${ic('alert', 12)}Not checked</span>` : net === 'checking' ? `<span class="pill"><span class="spin" style="width:11px;height:11px;border-width:2px"></span>Checking</span>` : ups.length ? `<button class="btn sm pri" data-a="dlg" data-v="modUpdates" data-x="${p.id}">${ic('download', 14)}Update all ${ups.length}</button>` : `<span class="pill z">${ic('check', 12, 2.6)}Added mods are up to date</span>`}
      ${rows.length ? `<button class="btn sm" data-a="mselon">Select</button>` : ''}<button class="btn sm ${ups.length ? '' : 'pri'}" data-a="browse">${ic('search', 14, 2.3)}Discover mods</button>`}</div>
      <div class="mstat"><label class="upd-l">Mod updates<select class="sel-in" data-upd9>${[['same', `Default (${{ auto: 'automatic', ask: 'ask first', off: 'manual' }[S.prefs.modUpd] || 'automatic'})`], ['auto', 'Automatic'], ['ask', 'Ask first'], ['off', 'Manual']].map(([k, n]) => `<option value="${k}" ${(S.modAutoP && S.modAutoP[p.id] != null ? auto : 'same') === k ? 'selected' : ''}>${n}</option>`).join('')}</select></label><i class="sp"></i><button class="btn sm ghost" data-a="modcheck">Check for updates</button><button class="btn sm ghost diag" data-a="moddiag" title="Finds damaged, duplicate and missing files">Scan for problems</button></div>
      ${net === 'offline' ? `<div class="bwarn mnet ${once('mnet-' + p.id, 'ob-anim')}">${ic('globe', 16)}<span class="t"><b>Can’t reach Modrinth or CurseForge</b><span>Updates weren’t checked. The game will start with the current mods in ${esc(p.name)}.</span></span><button class="btn sm" data-a="modcheckretry">${ic('reset', 14)}Try again</button></div>` : ''}
      ${fixed ? `<div class="mfix ${once('mfix-' + p.id, 'ob-anim')}">${ic('wand', 16)}<span class="t"><b>Sour Client fixed ${fixed.length} things before ${esc(p.name)} started</b><span>${fixed.map((x) => esc(x[0])).join(' · ')}</span></span><button class="btn sm ghost" data-a="dlg" data-v="modFixed" data-x="${p.id}">Details</button></div>` : ''}
      <div class="scroll inst" data-sk="inst" style="flex:1">
        <div class="mrow">${modIco({ n: 'S', c: '#2FC24A', icon: markSrc() })}<span class="t"><b>Sour Client Core</b><span>Sour Client · ${esc(window.LIVE_CORE ? window.LIVE_CORE(p) : '1.1.13')}</span><small>Part of Sour Client, updates with the launcher</small></span><span class="pill">${ic('lock', 12)}Always on</span></div>
        ${rows.map(row).join('')}
        ${bund.length ? `<div class="bsec" style="padding:14px 16px 4px">Comes with Sour Client<span style="font-weight:400;color:var(--faint)"> · updates with Sour Client · switches apply to all ${p.ver} profiles</span></div>
        ${bund.map((r) => { const on = bundOn(p.ver, r); return `<div class="mrow ${on ? '' : 'off'}">${modIco(r.m)}<span class="t"><b>${esc(r.n)}</b><span>${esc(r.a)}${r.v ? ' · ' + esc(r.v) : ''}</span><small>${on ? '' : 'Off in every ' + p.ver + ' profile'}</small></span><button class="tog ${on ? 'on' : ''}" data-a="bundon" data-v="${esc(r.n)}" ${tip(on ? 'Turn off' : 'Turn on', 'For all ' + p.ver + ' profiles')}></button></div>`; }).join('')}
        ${libs.length ? `<button class="mrow libs" data-a="libflip"><span class="mico" style="width:40px;height:40px;background:rgba(255,255,255,.05);color:var(--faint)">${ic('layers', 18)}</span><span class="t"><b>Libraries (${libs.length})</b><span>${S.libOpen ? 'Required by other mods. Added and removed with them.' : libs.map((r) => esc(r.n)).join(', ')}</span></span><span style="display:inline-flex;transition:transform .2s;${S.libOpen ? 'transform:rotate(180deg)' : ''}">${ic('down', 16)}</span></button>
        ${S.libOpen ? libs.map((r) => `<div class="mrow lib ${once('lib-' + r.n, 'ob-anim')}">${modIco(r.m, 32)}<span class="t"><b>${esc(r.n)}</b><span>${esc(r.a)}${r.v ? ' · ' + esc(r.v) : ''}</span></span></div>`).join('') : ''}` : ''}` : ''}
        ${extra.map((n) => { const m = mByName(n); return `<div class="mrow ${once('mi-' + n, 'ob-anim')}">${modIco(m)}<span class="t"><b>${esc(n)} <span class="pill new" style="height:18px;margin-left:4px">Just added</span></b><span>${esc(m ? m.a : '')} · ${esc(m ? latest(m).v : '')}</span><small>${srcTag('mr')}</small></span><button class="tog on"></button></div>`; }).join('')}
        ${window.LIVE_PM ? '' : `<div class="mrow">${modIco({ n: p.ver === '1.21.11' ? 'C' : 'O', c: '#b7322c' })}<span class="t"><b>${p.ver === '1.21.11' ? 'custom-hud-1.4.jar' : 'OptiFine HD U M5'}</b><span>Added from a file</span><small>Not found on Modrinth or CurseForge. It stays on the version you added.</small></span><button class="tog on" data-a="modtog"></button><button class="ibtn" style="width:32px;height:32px" data-a="dlg" data-v="removeMod" data-x="${p.ver === '1.21.11' ? 'custom-hud-1.4.jar' : 'OptiFine HD U M5'}" title="Remove">${ic('trash', 16)}</button></div>`}
        ${((S.hand || {})[p.id] || []).map(handRow).join('')}
      </div><button class="mdrop md9" data-a="modfiles">${ic('fileplus', 22)}<span><b>Add your own mods</b><small>Click to choose .jar files, or drop them here</small></span></button></section>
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
      ${d.atPlay ? `<div class="bp-note">${ic('clock', 15)}<span>${esc(p.name)} is starting with the mods it has now. Selected updates are installed the next time you press Play.</span></div>` : ''}
      <div class="ulist">${ups.map((r) => { const m = mByName(r.n), v = latest(m), on = !skip[r.n]; return `<div class="urow"><button class="cbox ${on ? 'on' : ''}" data-a="modskip" data-v="${esc(r.n)}">${on ? ic('check', 14, 3) : ''}</button>${modIco(m, 36)}<span class="t"><b>${esc(r.n)}</b><span>${esc(r.v)} ${ic('right', 12)} ${esc(r.upd || v.v)}${v.d ? ' · ' + fmtDate(v.d) : ''}</span>
        ${v.log.length ? `<small>${esc(cleanLog(v.log.filter((l) => cleanLog(l)).slice(-1)[0] || ''))}</small>` : ''}</span></div>`; }).join('')}</div>`,
      (d.atPlay ? B('ghost', 'Not now', 'dlgclose') : cancel) + `<button class="btn pri" data-a="modupall" ${ups.some((r) => !skip[r.n]) ? '' : 'disabled'}>${d.atPlay ? 'Update next time' : 'Update ' + ups.filter((r) => !skip[r.n]).length}</button>`, 540); }
  if (t === 'modVersions') { const p = prof(S.detail || 'g'), r = pmods(p).find((x) => x.n === d.x) || { v: '' }, m = mByName(d.x) || { n: d.x }, sel = d.sel || r.v, list = window.sour ? d.vers || [] : m.versions, keep = d.pin ?? (sel === r.v || sel === (list[0] || {}).v ? r.pin : true);
    return dlgFrame(`<div style="display:flex;gap:12px;align-items:center">${modIco(m, 46)}<div><h2>${esc(m.n)} versions</h2><p>Made for ${p.ver} ${p.loader}. You have ${esc(r.v)}.</p></div></div>
      ${r.pin ? `<div class="bp-note">${ic('pin', 15)}<span>Kept on ${esc(r.v)}. Turn off Keep this version to get updates again.</span></div>` : ''}
      <div class="ulist">${window.sour && !list.length ? `<p>${d.verr ? esc(d.verr) : 'Loading versions…'}</p>` : ''}${list.map((v) => `<button class="urow pick ${sel === v.v ? 'on' : ''}" data-a="modvsel" data-v="${esc(v.v)}"><span class="radio"></span><span class="t"><b>${esc(v.v)}${v.v === r.v ? ' <span class="pill z" style="height:18px">You have this</span>' : ''}</b><span>${fmtDate(v.d)}${v.ch !== 'release' ? ' · ' + (v.ch === 'beta' ? 'Beta' : 'Alpha') : ''}</span></span></button>`).join('')}</div>
      <button class="checkrow" style="background:none;box-shadow:none;padding:2px" data-a="modpinx" data-v="${keep ? 1 : ''}"><span class="cbox ${keep ? 'on' : ''}">${keep ? ic('check', 14, 3) : ''}</span><span class="t"><b>Keep this version</b><span>Updates skip ${esc(m.n)} until you change this</span></span></button>`,
      cancel + `<button class="btn pri" data-a="modvset" ${sel === r.v && !!keep === !!r.pin ? 'disabled' : ''}>${sel === r.v ? 'Save' : 'Switch to ' + esc(sel.length > 14 ? 'this version' : sel)}</button>`, 500); }
  if (t === 'cfManual') { const p = prof(S.detail || 'g'), m = cfMod(p, d.x);
    return dlgFrame(`<div style="display:flex;gap:12px;align-items:center">${modIco(m, 46)}<div><h2>Get ${esc(m.n)} from CurseForge</h2><p>by ${esc(m.a)}</p></div></div>
      <p>This mod can only be downloaded from the CurseForge website. Press Download on the page that opens, and it will be added to ${esc(p.name)} once it’s in your Downloads folder.</p>
      <div class="bp-note">${ic('shield', 15)}<span>The file is checked against CurseForge before it’s added.</span></div>`,
      cancel + B('pri', ic('ext', 15) + 'Open CurseForge', 'cfopen', m.n), 480); }
  if (t === 'cfWait' && (d.bad || (S.cfBad || {})[d.x])) { const p = prof(S.detail || 'g'), m = cfMod(p, d.x);
    return dlgFrame(`<div style="display:flex;gap:12px;align-items:center">${modIco(m, 46)}<div><h2>That file doesn’t match</h2><p>Sour Client found <b>${esc(cfFile(m))}</b>, but it is different from CurseForge’s copy of ${esc(m.n)}.</p></div></div>
      <div class="bp-note warn">${ic('alert', 15)}<span>It may still be downloading. Wait for it to finish and try again. If it still doesn’t match, download it again.</span></div>
      <p>Nothing was added to ${esc(p.name)}, and the file stays where it is.</p>`,
      B('ghost', 'Stop waiting', 'cfstop', esc(m.n)) + B('', ic('folder', 15) + 'Pick another file', 'cfpick', esc(m.n)) + B('pri', ic('reset', 15) + 'Try again', 'cfretry', esc(m.n)), 500); }
  if (t === 'cfWait') { const p = prof(S.detail || 'g'), m = cfMod(p, d.x);
    return dlgFrame(`<div style="display:flex;gap:12px;align-items:center">${modIco(m, 46)}<div><h2>Still waiting for ${esc(m.n)}</h2><p>Sour Client is watching your Downloads folder for <b>${esc(cfFile(m))}</b>.</p></div></div>
      <p>If the page asked you to pick a version, or your browser saves files somewhere else, the file may have gone to another folder. Pick the file yourself to add it to ${esc(p.name)}.</p>`,
      B('ghost', 'Stop waiting', 'cfstop', esc(m.n)) + B('', ic('ext', 15) + 'Open the page again', 'cfopen', esc(m.n)) + B('pri', ic('folder', 15) + 'Pick the file', 'cfpick', esc(m.n)), 500); }
  if (t === 'modFixed') { const p = prof(d.x), fx = (S.modFixed && S.modFixed[p.id]) || [];
    return dlgFrame(`<div class="dlg-ico">${ic('wand', 22)}</div><h2>Fixed before ${esc(p.name)} started</h2><p>These mods had problems and were fixed when you pressed Play. Replaced files are in Backups.</p>
      <div class="ulist">${fx.map(([h, s, i, u]) => `<div class="urow">${ic(i, 18)}<span class="t"><b>${esc(h)}</b><span>${esc(s)}</span>${u === false ? '<small>Use Change version to go back</small>' : ''}</span></div>`).join('')}</div>`,
      B('ghost', ic('folder', 15) + 'Open Backups', 'toast', 'Opens ' + p.name + '\\mods-backups') + B('', fx.some((x) => x[3] === false) ? 'Undo the rest' : 'Undo all', 'modfixundo', p.id) + B('pri', 'Got it', 'dlgclose'), 540); }
  return null;
}
/* The mod browser's filters. The four hide switches are the smart filter: on by default, so the list
   is the mods you can actually add. */
const MB_DEF = { src: 'all', cat: 'all', sort: 'rel', env: 'any', hideClash: true, hideInst: false, hideBund: true, hideNodl: true, hideSrv: true };
const MOD_ACT = {
  mbset: (v, el) => { S.mb[v] = el.dataset.x; if (v === 'src') S.mb.cat = 'all'; /* each site has its own categories */ },
  mbflip: (v) => { S.mb[v] = !S.mb[v]; },
  mbreset: () => { S.mb = Object.assign({}, MB_DEF); S.modQ = ''; },
  picktab: (v) => { S.pickTab = v; },
  modpick: (v) => { S.modPick = v || null; S.pickTab = 'about'; },
  mselon: () => { S.mSel = { id: S.detail, on: [] }; }, mseloff: () => { S.mSel = null; },
  msel: (v) => { const o = S.mSel; o.on = o.on.includes(v) ? o.on.filter((n) => n !== v) : [...o.on, v]; },
  mselall: () => { const p = prof(S.detail); S.mSel.on = modPicked(p).length === pmods(p).length ? [] : pmods(p).map((r) => r.n); },
  modwarnok: (v) => { const from = S.dialog.from || {}; closeDlg(() => { S.warnOk = v; ACT.modadd(v, { dataset: from }); S.warnOk = null; render(); }); return false; },
  modadd: (v, el, e) => { if (e) e.stopPropagation(); const p = prof(S.detail), m = mByName(v), n = latest(m).deps;
    if (warnAdd(m, el)) return false;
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
  modpinx: (v) => { S.dialog.pin = !v; },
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
  if (net === 'loading') return Array.from({ length: 8 }, (_, i) => `<div class="mr9 sk9" aria-hidden="true"><i class="skel"></i><span class="t"><i class="skel" style="width:${[46, 38, 54, 42][i % 4]}%"></i><i class="skel" style="width:${[62, 55, 48, 66][i % 4]}%"></i><i class="skel" style="width:${[92, 84, 96, 88][i % 4]}%"></i></span><i class="skel"></i></div>`).join('');
  return `<div class="bempty bnet">${ic('globe', 26)}<b>Can’t reach ${mbPack() ? 'Modrinth' : 'Modrinth or CurseForge'}</b><span>Check your internet connection. Your installed ${mbPack() ? 'packs' : 'mods'} will still load.</span><button class="btn sm" data-a="mbretry">${ic('reset', 14)}Try again</button></div>`;
}
function cfOut() { return S.mbNet === 'cfdown' || S.mbNet === 'cfbusy'; }
const mbCfDown = () => `<div class="bwarn ${once('bwarn', 'ob-anim')}">${ic('alert', 16)}<span class="t">${S.mbNet === 'cfbusy' ? '<b>CurseForge is busy right now</b><span>Showing Modrinth results only. CurseForge will be retried in a minute.</span>' : '<b>CurseForge isn\'t answering right now</b><span>Showing Modrinth results only. CurseForge will be retried in a minute.</span>'}</span><button class="btn sm" data-a="mbretry">${ic('reset', 14)}Try again</button></div>`;
const OPT_DEPS = { "Xaero's Minimap": ["Xaero's World Map"], "Xaero's Minimap (Fair-Play)": ["Xaero's World Map (Fair-Play)"] };
const cfMod = (p, n) => (MODS[mbKey(p)] || []).find((m) => m.n === n) || mByName(n) || { n, a: '', versions: [{ v: '' }] };
const cfFile = (m) => ((S.cfAsk || {})[m.n] || {}).fileName || `${m.slug || m.n.toLowerCase().replace(/[^a-z0-9]+/g, '-')}-${latest(m).v}.jar`;
/* mods.progress {op:'install', profileId, done, total, current}: one step per jar, required mods first */
const DEP_NAMES = { 'Shulker Box Tooltip': ['Cloth Config API'], 'Mod Menu': ['Text Placeholder API'] };
function addWithDeps(p, v) { const steps = [...DEP_NAMES[v], v]; S.instP = S.instP || {};
  steps.forEach((cur, i) => setTimeout(() => { if (S.instHold && i > 0) return; S.instP[v] = { done: i + 1, total: steps.length, current: cur }; render(); }, i * 900));
  if (S.instHold) return; setTimeout(() => { delete S.instP[v]; S.inst[v] = 'done'; pmods(p).push({ n: v, v: latest(mByName(v)).v, on: true, pin: false }); toast(`Added ${v} and ${steps.length - 1} ${steps.length === 2 ? 'mod' : 'mods'} it needs`); render(); }, steps.length * 900); }
const HAND = { '1.8.9': ['CrashPatch', 'my-keystrokes.jar'], '1.21.11': ['Mouse Tweaks', 'my-waypoints.jar'] };
const handRow = (n) => `<div class="mrow ${once('hand-' + n, 'ob-anim')}">${modIco({ n: n[0].toUpperCase(), c: '#56606a' })}<span class="t"><b>${esc(n)} <span class="pill new" style="height:18px;margin-left:4px">Just added</span></b><span>Added from a file</span><small>Not found on Modrinth or CurseForge. It stays on the version you added.</small></span><button class="tog on" data-a="modtog"></button><button class="ibtn" style="width:32px;height:32px" data-a="dlg" data-v="removeMod" data-x="${esc(n)}" title="Remove">${ic('trash', 16)}</button></div>`;
const MOD_ACT2 = {
  mbretry: () => { S.mbNet = 'loading'; setTimeout(() => { S.mbNet = null; render(); }, 1100); },
  modautoclr: () => { if (S.modAutoP) delete S.modAutoP[S.detail]; },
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
  { tab: 'Cloak drops', tag: 'Cosmetics', title: 'Cloak drops', line: 'Fresh cloaks land in the store.', btn: 'Browse the store', link: 'the store' },
  { tab: 'Discord', tag: 'Community', title: 'Join the Discord', line: 'Squads, drops and live support.', btn: 'Open Discord', link: 'the Sour Client Discord' },
];
const GOLD_AD = { tag: 'Sour Gold', title: 'Want a custom cloak?', line: 'Turn any image or GIF into a cloak with Sour Gold.', btn: 'See Sour Gold' };
function storiesBody(sz) {
  const i = S.story % STORIES.length, s = STORIES[i];
  return `<div class="stories"><div class="st-tabs">${STORIES.map((x, k) => `<button class="${k === i ? 'on' : ''}" data-a="story" data-v="${k}">${esc(x.tab)}${k === i ? `<i class="st-prog" data-key="stp-${S.storyN}"></i>` : ''}</button>`).join('')}</div>
    <div class="st-body ${once('stb-' + S.storyN, 'ob-anim')}" data-key="stb-${S.storyN}"><div class="st-txt"><b>${esc(s.title)}</b><span class="st-line">${esc(s.line)}</span>
      ${(sz === 't' || sz === 'w') && i === 0 && D.news.length ? `<ul class="st-list ${sz === 'w' ? 'wide' : ''}">${D.news.map((n) => `<li>${n}</li>`).join('')}</ul>` : ''}
      </div><button class="btn sm st-btn" data-a="openurl" data-v="${esc(s.link)}">${esc(s.btn)} ${ic('ext', 13)}</button></div></div>`;
}
/* "What Sour Gold gives you" (12-11 eve, #16): the OLD launcher's pile, ported as it was - gold cloaks fanned over
   the gold backdrop, a custom-image cloak, and the four name marks in front (next/60-overlays.js GOLD_PILE). The
   home ad uses the same fan with the Classic gold cloak in place of the custom example. */
// The three cloaks and the four marks, rendered as one picture (gold3d.py). The ad shows the Classic cloak where the pop-ups show a custom one.
// The player with a cape that changes. The picture has the first cape, capes.webp the other five.
const gold3d = (f) => `<span class="gw-3d"><img src="a/gold/${f}.webp" alt="" draggable="false">${'<i></i>'.repeat(5)}</span>`;
const goldShow = (k, cls = '', over = '') => `<div class="gw-show ${cls} ${once('gwshow-' + k, 'in')}" aria-hidden="true"><div class="gw-bg"></div>${over}${gold3d('show')}</div>`;
const goldAd = () => `<div class="gad"><span class="gad-ad">Ad</span><div class="gad-pile">${gold3d('ad')}</div>
  <div class="gad-t"><span class="gad-eb">${ic('crown', 13, 2.2)}${GOLD_AD.tag}</span><b>${GOLD_AD.title}</b><span>${GOLD_AD.line}</span>
  <button class="btn sm gold" style="align-self:flex-start;margin-top:6px" data-a="dlg" data-v="goldUpsell">${GOLD_AD.btn} ${ic('right', 14, 2.2)}</button></div></div>`;
// Free players get Week, Friends, News, then the Gold banner - no Quick join, no Latest screenshots. Free players
// cannot arrange the home (wedit is Gold), so neither a saved layout nor the Gold default applies.
const FREE_HOME = ['week', 'friends', 'news', 'gold'], FREE_WSIZE = { week: 't', friends: 's', news: 's', gold: 'w' };
let homeWidgets = () => (homeGold() ? S.widgets : FREE_HOME);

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
    <div class="lk-card frost">${err ? `<div class="dlg-ico red">${ic('alert', 22)}</div><h2>Couldn’t load your cosmetics</h2><p>Couldn’t reach the store. Your cosmetics will show here once it’s back.</p><div class="lk-b"><button class="btn pri" data-a="lkretry">${ic('refresh', 15)}Try again</button></div>`
      : `<div class="dlg-ico">${ic('hanger', 22)}</div><h2>You don’t own any cosmetics yet</h2><p>Cosmetics bought on the Sour Client store for ${esc(ME().n)} show here.</p>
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
    return { ico: 'crown', red: 1, t: rf ? 'Sour Gold refunded' : 'Sour Gold removed',
      s: (rf ? 'Your plan was refunded and has ended.' : 'Staff removed Sour Gold from this account.') + ' Cosmetics you bought stay on your account.',
      f: [['Reason', n.reason], [rf ? 'Refunded' : 'Removed', when(n.at)]], ok: 'Done', help: !rf }; }
  if (e.kind === 'item_refunded') { const names = (n.items || []).map((i) => i.name || i.id).filter(Boolean), many = names.length > 1;
    return { ico: 'coin', t: many ? 'Purchases refunded' : 'Purchase refunded',
      s: (many ? 'These cosmetics were removed from your account.' : 'This cosmetic was removed from your account.') + ' The money usually reaches your card within 5 to 10 days.',
      f: [[many ? 'Items' : 'Item', names.join(', ')], ['Refunded', when(n.at)]], ok: 'Done' }; }
  if (e.kind === 'payment_failed') return { ico: 'alert', red: 1, t: 'Payment failed', s: 'Your last Sour Gold payment was declined. Update your payment details to keep your plan.',
    f: [['Declined', when(n.at)], ['Gold ends', e.gold && e.gold.expiresAt ? when(e.gold.expiresAt) : '']], ok: 'Update payment', manage: 1 };
  return { ico: 'bell', t: n.title || 'There is a notice on your account', s: 'Open sourclient.com/account for the details.', f: [], ok: 'Continue to Sour Client' };
}
function standingDialog(d) {
  const x = standingFacts(d), blk = !!(d.e && d.e.blocking), f = x.f.filter((r) => r[1]);
  const body = `<div class="dlg-ico ${x.red ? 'red' : 'gold'}">${ic(x.ico, 22)}</div><h2>${esc(x.t)}</h2><p>${esc(x.s)}</p>
    ${f.length ? `<div class="stfacts">${f.map(([k, v]) => `<span>${esc(k)}</span><b>${esc(v)}</b>`).join('')}</div>` : ''}
    ${x.appeal ? `<p class="stappeal">Think this is a mistake? <button class="lnk" data-a="openurl" data-v="https://sourclient.com/support">Appeal this ban${ic('ext', 12)}</button></p>` : ''}
    ${x.help ? `<p class="stappeal">Think this is a mistake? <button class="lnk" data-a="openurl" data-v="https://sourclient.com/support">Contact support${ic('ext', 12)}</button></p>` : ''}`;
  const foot = (x.manage ? B('ghost', 'Not now', 'stok') : '') + B(blk ? 'danger solidd' : x.manage ? 'gold' : 'pri', x.ok, x.manage || blk ? 'stgo' : 'stok');
  if (!blk) return dlgFrame(body, foot, 470);
  // blocking: the same frame with nothing that closes it but the button
  return `<div class="scrim ${S.closing ? 'out' : once('scrim', 'in')}"></div><div class="dlg ${S.closing ? 'out' : once('dlg-standing', 'in')}" data-key="dlg-standing" style="width:470px" role="alertdialog" aria-modal="true"><div class="dlg-b">${body}</div><div class="dlg-f">${foot}</div></div>`;
}
const R5_REASONS = ['Harassment or bullying', 'Hate speech or slurs', 'Threats or violence', 'Sexual messages', 'Sharing someone’s personal info', 'Scams, selling accounts or cheats', 'Spam or flooding', 'Talk of self-harm', 'Something else'];
const confetti = () => `<div class="confetti">${Array.from({ length: 40 }, (_, i) => `<i style="left:${(i * 37) % 100}%;background:${['#D4AF37', '#2FC24A', '#E6C556', '#fff'][i % 4]};animation-delay:${(i % 10) * 0.08}s;animation-duration:${1.6 + (i % 5) * 0.25}s"></i>`).join('')}</div>`;
/* Every Gold pop-up is one of these: the picture (or an icon when something went wrong), a title, one line, the facts and
   the perks. live.js passes the real facts in d.f; the words live here. */
const GW = {
  bought: ['Welcome to Sour Gold', 'Your plan is active on this account.'], renewed: ['Sour Gold renewed', 'Your payment went through.'],
  gifted: ['You’ve been given Sour Gold', 'It’s active on this account now.'], trial: ['Your Sour Gold trial', 'Your trial has started.'],
  beta: ['Sour Gold for testers', 'Thanks for helping test the beta.'], creator: ['Sour Gold for creators', 'It’s included with your creator membership.'],
};
const GE = {
  ending: { on: 1, t: 'Trial ending soon', l: 'Keep these with a plan:', cta: 'See plans' },
  goldEnding: { on: 1, t: 'Sour Gold ending soon', l: 'Keep these with a plan:', cta: 'See plans' },
  trial: { t: 'Trial ended', s: 'Get 15% off a Monthly or Yearly plan.', l: 'Included with Sour Gold:', cta: 'Get 15% off', offer: 1 },
  trialNo: { t: 'Trial ended', s: 'Choose a plan to get Sour Gold back.', l: 'Included with Sour Gold:', cta: 'See plans' },
  expired: { t: 'Sour Gold ended', s: 'Renew your plan to get these back.', l: 'Included with Sour Gold:', cta: 'Renew' },
  payment: { red: 1, ico: 'alert', t: 'Sour Gold ended', s: 'Your last payment was declined. Update your payment details to get these back.', l: 'Included with Sour Gold:', cta: 'Update payment' },
};
const gFacts = (f) => { const l = (f || []).filter((x) => x && x[1]); return l.length ? `<div class="stfacts">${l.map(([k, v]) => `<span>${esc(k)}</span><b>${esc(v)}</b>`).join('')}</div>` : ''; };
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
  if (t === 'report') return dlgFrame(`<div class="dlg-ico red">${ic('flag', 22)}</div><h2>Report a cloak</h2>
      <label class="flab">Username<input class="field" id="rpcape" placeholder="Their Minecraft name" autocomplete="off"></label>
      <div class="rp-info">${ic('cape', 16)}<span><b>What this reports</b>The custom cloak they have equipped. Staff can take down cloaks. Report skins, names, chat or cheating to the server or to Mojang.</span></div>
      <label class="flab">Anything else (optional)<textarea id="rpnotes" class="field" style="height:70px;padding:10px 12px;resize:none" maxlength="1000"></textarea></label>`, cancel + B('danger solidd', 'Send report', 'rpcapesend'), 480);
  if (t === 'standing') return standingDialog(d);
  if (t === 'goldWelcome') { const k = GW[d.v] ? d.v : 'bought', [h, s] = GW[k];
    if (k === 'renewed') return dlgFrame(`<div class="dlg-ico gold">${ic('crown', 22)}</div><h2>${h}</h2><p>${s}</p>${gFacts(d.f)}`, B('pri', 'Done', 'dlgclose'), 460);
    return dlgFrame(`${goldShow('w', '', confetti())}<h2>${h}</h2><p>${d.s ? esc(d.s) : s}</p>${gFacts(d.f)}${perks()}`,
      B('ghost', 'Later', 'dlgclose') + B('gold', 'Open wardrobe', 'golddo', 'cloak'), 520); }
  if (t === 'goldEnd' || t === 'trialEnding' || t === 'trialEnded') { const g = Object.assign({}, GE[d.v || (t === 'trialEnding' ? 'ending' : 'trial')], d.g || {});
    return dlgFrame(`${g.red ? `<div class="dlg-ico red">${ic(g.ico, 22)}</div>` : goldShow('e', g.on ? 'short' : 'short off')}<h2>${g.t}</h2>${g.s ? `<p>${g.s}</p>` : ''}
      ${g.offer ? `<div class="ge-offer"><b>15% off</b><span>Monthly or Yearly</span>${g.o ? `<span class="ge-t">${ic('clock', 13)}${esc(g.o)}</span>` : ''}</div>` : ''}${gFacts(g.f)}
      <span class="ge-l">${g.l}</span>${perks()}`,
      B('ghost', 'Not now', 'dlgclose') + (d.st ? B('gold', g.cta, 'stgo') : d.trial ? B('gold', g.cta, 'trialgo') : B('gold', g.cta, window.sour ? 'openurl' : 'toast', window.sour ? 'https://sourclient.com/pricing' : 'Opens plans on sourclient.com')), 520); }
  if (t === 'homeCards') return dlgFrame(`<h2>Choose your profile cards</h2><p>Home has a new, smaller card size. You can change this any time in Settings.</p>${homeCards()}`, B('pri', 'Done', 'dlgclose'), 560);
  if (t === 'perfAsk') return dlgFrame(`<div class="dlg-ico">${ic('gauge', 22)}</div><h2>Help us improve your FPS</h2><p>Share how the game runs on your ${PCW}, along with your ${PCW} specs and game settings. We’ll use it to see what slows the game down and improve performance in future updates.</p><p>Your name, chat and servers aren’t included.</p>`,
    B('ghost', 'See what’s shared', 'dlg', 'perfRep') + '<span style="flex:1"></span>' + B('', 'No thanks', 'dlgclose') + B('', 'Share', 'perfshare', 'on'));
  if (t === 'perfRep') return d.last ? dlgFrame(`<h2>Last report</h2><p>Sent ${esc(d.sent)}.</p>${d.last.map(perfReport).join('')}`, B('', 'Close', 'dlgclose'), 500)
    : dlgFrame(`<h2>Example report</h2><p>Sent once a week. Average FPS will be shown on sourclient.com. You can turn this off any time in Privacy settings.</p>${perfReport(PERF_EXAMPLE)}`, B('', 'Back', 'dlg', 'perfAsk'), 500);
  if (t === 'about') return dlgFrame(`<div class="about"><img src="${markSrc()}" alt=""><b>Sour Client</b><span>Build ${esc((window.LIVE_UPD && window.LIVE_UPD.ver) || '1.1.13')} · Stable</span>
      <div class="about-l">${[['Privacy Policy', 'privacy'], ['Third Party', 'third-party'], ['Terms', 'terms']].map(([n, f]) => `<button data-a="${window.sour ? 'openurl' : 'toast'}" data-v="${window.sour ? 'https://sourclient.com/' + f + '.html' : 'Opens ' + n}">${n}</button>`).join('<i></i>')}</div></div>`, B('', 'Close', 'dlgclose'), 360);
  if (t === 'grpRename') { const g = grp(d.x); return dlgFrame(`<h2>Rename group</h2><input id="grpren" class="field" maxlength="32" value="${esc(g.n)}" autocomplete="off" spellcheck="false"><p id="grprenmsg" style="margin-top:10px">Everyone in the group sees the new name.</p>`, cancel + `<button class="btn pri" id="grprenok" data-a="dogrprename" disabled>Rename</button>`); }
  if (t === 'grpDelete') { const g = grp(d.x); return dlgFrame(`<div class="dlg-ico red">${ic('trash', 22)}</div><h2>Delete ${esc(g.n)}?</h2><p>The group and its messages are deleted for everyone in it. This can’t be undone.</p>`, cancel + B('danger solidd', 'Delete group', 'dogrpdel')); }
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
  rpcapesend: () => { const n = ((win.querySelector('#rpcape') || {}).value || '').trim(); if (!n) { toast('Type their Minecraft name'); return false; } closeDlg(() => toast('Report sent. Staff will review ' + n + '’s cloak')); return false; },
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
function newProfAdv(d, v, sw) {
  const mem = d.mem || 4, max = Math.max(4, Math.min(16, D.pcGb || 12));
  const head = `<button class="np-r" data-a="npadv" aria-expanded="${!!d.adv}"><span class="t"><b>Advanced</b><span>${mem} GB memory${d.full ? ', fullscreen' : ''}${jnOf(d, v) ? ', ' + jvLabel(v) : ''}${d.args ? ', Java arguments' : ''}</span></span><i class="chev ${d.adv ? 'on' : ''}">${ic('down', 18)}</i></button>`;
  if (!d.adv) return head;
  return head + `<div class="np-a ${once('npadv', 'ob-anim')}">
    <div class="np-r"><label class="t" for="npmem"><b>Memory</b><span>${D.pcGb ? `This computer has ${D.pcGb} GB. ` : ''}Shaders on 1.21.11 need 6 GB or more.</span></label><input id="npmem" type="range" class="range" min="2" max="${max}" value="${mem}" style="--p:${((mem - 2) / (max - 2)) * 100}%" data-in="npmem"><output id="npmemo">${mem} GB</output></div>
    ${sw('full', d.full, 'Start in fullscreen', 'Opens the game in fullscreen')}${isBetaVer(v) ? '' : sw('jnew', jnOf(d, v), `Run on ${jvLabel(v)}`, jvHint(v))}
    <label class="np-r"><span class="t"><b>Java arguments</b></span><input class="field" id="npargs" placeholder="Optional" value="${esc(d.args || '')}" data-in="npargs"></label></div>`;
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
        if (si.phase === 'done') return dlgFrame(`<div style="display:flex;align-items:center;gap:14px">${si.head ? `<img class="head" src="${esc(si.head)}" style="width:56px;height:56px;border-radius:12px" alt="">` : ''}<div><h2>${si.already ? 'Already signed in' : 'Signed in as ' + esc(si.name)}</h2><p>${si.already ? esc(si.name) + ' was already on this ' + PCW + '. Its sign-in is fresh again.' : 'You can play now.'}</p></div></div>`, B('pri', 'Done', 'dlgclose'));
        if (si.phase === 'failed') return dlgFrame(`<div class="dlg-ico red">${ic('alert', 22)}</div><h2>Microsoft didn’t finish the sign-in</h2><p>${esc(si.detail || 'The window closed before Microsoft confirmed your account. Try again, or sign in with your browser.')}</p>`, `${B('ghost', 'Use my browser', 'signstep', 'browser')}${B('pri', 'Try again', 'signstep', 'wait')}`);
        return dlgFrame(`<div class="dlg-ico"><span class="spin" style="width:22px;height:22px"></span></div><h2>Finish in the Microsoft window</h2><p>Sign in in the Microsoft window. This closes automatically when you’re done.</p>`, bye + B('', 'Use my browser', 'signstep', 'browser'));
      }
      if (d.step === 'wait') return dlgFrame(`<div class="dlg-ico"><span class="spin" style="width:22px;height:22px"></span></div><h2>Finish in the Microsoft window</h2><p>Sign in in the Microsoft window. This closes automatically when you’re done.</p>`, cancel);
      if (d.step === 'done') return dlgFrame(`<div style="display:flex;align-items:center;gap:14px"><img class="head" src="a/head/NovaRunner.png" style="width:56px;height:56px;border-radius:12px" alt=""><div><h2>Signed in as ${x === 'add' ? 'lantern_jay' : 'NovaRunner'}</h2><p>You can play now.</p></div></div>`, B('pri', 'Done', 'dlgclose'));
      if (d.step === 'err') return dlgFrame(`<div class="dlg-ico red">${ic('alert', 22)}</div><h2>Microsoft didn’t finish the sign-in</h2><p>The window closed before Microsoft confirmed your account. Try again, or sign in with your browser.</p>`, `${B('ghost', 'Use my browser', 'signstep', 'wait')}${B('pri', 'Try again', 'signstep', 'wait')}`);
      return dlgFrame(`<img src="${markSrc()}" style="width:44px;height:44px" alt=""><h2>${x === 'add' ? 'Add another account' : 'Sign in to play'}</h2><p>Sign in with the Microsoft account that owns Minecraft: Java Edition.</p>
        <button class="ms-btn" data-a="signstep" data-v="wait"><svg width="20" height="20" viewBox="0 0 21 21"><rect width="10" height="10" fill="#f25022"/><rect x="11" width="10" height="10" fill="#7fba00"/><rect y="11" width="10" height="10" fill="#00a4ef"/><rect x="11" y="11" width="10" height="10" fill="#ffb900"/></svg>Sign in with Microsoft</button>
        <button class="btn ghost" style="align-self:center" data-a="signstep" data-v="browser">Use my web browser</button>
        <button class="btn ghost" style="align-self:center" data-a="sipaste">Sign in with my browser and paste the link</button>`, '', 440);
    }
    case 'modNotice': {
      const p = prof(d.x), names = (l) => l.map((n) => `<b style="color:var(--fg)">${esc(n)}</b>`).join(', '), crash = d.crash || [], optim = d.optim || [];
      return dlgFrame(`<div class="dlg-ico">${ic('alert', 22)}</div><h2>${crash.length ? 'A mod you added crashed the game' : 'Your own optimization mods can cause conflicts'}</h2>
        ${crash.map((i) => `<p>${names([i.title])}: ${esc(i.detail)}</p>`).join('')}
        ${optim.length ? `<p>You added ${names(optim)} to ${esc(p.name)}. Sour Client already has its own optimizations, and these can conflict with them. If the game crashes, looks wrong or runs slower, turn ${optim.length === 1 ? 'it' : 'them'} off first in the profile’s Mods tab.</p>` : ''}`,
        B('pri', 'Got it', 'dlgclose'), 500);
    }
    case 'optifineMissing': return dlgFrame(`<div class="dlg-ico">${ic('alert', 22)}</div><h2>OptiFine couldn’t be downloaded</h2><p>The game will start without it. Restart the game to try again.</p>`, B('pri', 'Got it', 'dlgclose'));
    case 'java8': {
      // pushed by the launcher when added mods move a default 1.8.9 profile from Java 21 to Java 8 (java189.rs)
      const mods = d.mods || [], shown = mods.slice(0, 4).map((m) => `<b style="color:var(--fg)">${esc(m.replace(/\.jar$/i, ''))}</b>`).join(', ') + (mods.length > 4 ? ` and ${mods.length - 4} more` : '');
      return dlgFrame(`<div class="dlg-ico">${ic('alert', 22)}</div><h2>Your profile was moved to Java 8</h2>
        <p>You added ${mods.length === 1 ? 'your own mod' : 'your own mods'}${shown ? ' (' + shown + ')' : ''}. Most 1.8.9 mods are made for Java 8, so this profile was moved from Java 21 to Java 8. Java 21 gives better FPS.</p>
        <div class="checkrow sm"><span class="t"><b>Keep Java 21</b><span>You can change this later in the profile’s Settings.</span></span><button class="tog ${d.keep ? 'on' : ''}" data-a="j8keep" aria-label="Keep Java 21"></button></div>
        ${d.keep ? `<div style="display:flex;gap:10px;align-items:flex-start;padding:10px 12px;border-radius:10px;background:rgba(232,72,72,.1);box-shadow:inset 0 0 0 1px rgba(232,72,72,.3);font-size:12.5px;line-height:1.5;color:var(--fg)">${ic('alert', 16)}<span>Some mods may not work on Java 21. If the game crashes before the menu, the profile switches back to Java 8.</span></div>` : ''}`,
        B('pri', d.keep ? 'Keep Java 21' : 'Use Java 8', 'java8done'), 500);
    }
    case 'signout': return dlgFrame(`<div class="dlg-ico red">${ic('logout', 22)}</div><h2>Sign out of ${esc(x || ME().n)}?</h2><p>The account is removed from this ${PCW}. Your cosmetics, friends and playtime stay on your Sour Client account.</p>`, cancel + (window.sour ? B('danger solidd', 'Sign out', 'signoutok', x || ME().n) : B('danger solidd', 'Sign out', 'dlgok', 'Signed out of ' + (x || 'NovaRunner'))));
    case 'rename': { const p = prof(x); return dlgFrame(`<h2>Rename profile</h2><p>Only the name changes. Mods, worlds and settings are kept.</p><input id="renamein" class="field" value="${esc(d.n || p.name)}" autofocus>${d.err ? `<p id="renameerr" role="alert" style="margin-top:10px;color:var(--red, #f87171)">${esc(d.err)}</p>` : ''}`, cancel + B('pri', 'Rename', 'dorename', p.id)); }
    case 'changePic': { const p = prof(x);
      // Every screenshot, ten at a time with arrows. This profile's own come first.
      const all = [...D.shots.filter((s) => s[1] === p.name), ...D.shots.filter((s) => s[1] !== p.name)], PER = 10;
      const pages = Math.max(1, Math.ceil(all.length / PER)), pg = Math.min(d.pg || 0, pages - 1);
      const nav = pages > 1 ? `<div class="picnav"><button class="ibtn" data-a="picpg" data-v="-1" ${pg ? '' : 'disabled'} title="Newer">${ic('left', 17, 2.2)}</button><span>${pg * PER + 1}–${Math.min(all.length, (pg + 1) * PER)} of ${all.length}</span><button class="ibtn" data-a="picpg" data-v="1" ${pg < pages - 1 ? '' : 'disabled'} title="Older">${ic('right', 17, 2.2)}</button></div>` : '';
      return dlgFrame(`<h2>Picture for ${esc(p.name)}</h2><p>It is also the background while ${esc(p.name)} is picked.</p><div class="scn9">${scenesOf(p).map((k) => `<button class="${!p.icon && artOf(p) === k ? 'on' : ''}" data-a="setart" data-v="${p.id}" data-x="${k}" title="${SCENES[k]}" aria-label="${SCENES[k]}">${im(sceneUrl(k, 1))}</button>`).join('')}${UPS().map((u) => `<div class="up9"><button class="${!p.icon && artOf(p) === 'up:' + u.k ? 'on' : ''}" data-a="setart" data-v="${p.id}" data-x="${esc('up:' + u.k)}" title="${esc(u.n)}" aria-label="${esc(u.n)}">${im(u.url)}</button>${upDel(u)}</div>`).join('')}<button class="add9" ${gold() ? `data-a="picupload" data-v="${p.id}"` : 'data-a="dlg" data-v="goldUpsell"'}>${ic(gold() ? 'upload' : 'lock', 18)}Upload</button></div>${all.length ? `<h3 class="scn9-h">Your screenshots${gold() ? '' : ' <span class="pill g">Sour Gold</span>'}</h3>` : ''}<div class="picgrid ${once('picpg-' + pg, 'ob-anim')}">${all.slice(pg * PER, pg * PER + PER).map((s) => `<button ${gold() ? `data-a="dosetpic" data-v="${p.id}"` : 'data-a="dlg" data-v="goldUpsell"'} data-x="${s[0]}" style="border-radius:10px;overflow:hidden;aspect-ratio:1;box-shadow:${(window.LIVE_PICSHOT ? window.LIVE_PICSHOT(p) : p.pic) === s[0] ? '0 0 0 2px var(--zest)' : 'inset 0 0 0 1px var(--line)'}">${im(shotSrc(s, 1), '', 'style="width:100%;height:100%;object-fit:cover"')}</button>`).join('')}</div>${nav}`, (p.icon ? B('ghost', ic('trash', 15) + 'Remove picture', 'picclear', p.id) : '') + B('pri', 'Done', 'dlgclose'), 520); }
    case 'deleteProfile': { const p = prof(x || S.sel); return dlgFrame(`<div class="dlg-ico red">${ic('trash', 22)}</div><h2>Delete ${esc(p.name)}?</h2><p>This removes its ${p.mods} ${p.mods === 1 ? 'mod' : 'mods'}, its worlds and its screenshots from this ${PCW}. ${window.sour ? 'The folder is moved to the ' + BIN + '.' : 'It can\'t be undone.'}</p><div class="checkrow"><span class="t"><b>Keep my screenshots</b><span>Moves them to the shared Screenshots folder</span></span><button class="tog ${S.delDrop ? '' : 'on'}" data-a="delkeep"></button></div>`, cancel + B('danger solidd', 'Delete profile', 'dodelete', p.id)); }
    case 'newProfile': { const v = d.v || '1.8.9';
      const from = prof(S.sel), sw = (k, on, t, h) => `<div class="np-r"><span class="t"><b>${t}</b><span>${h}</span></span><button class="tog ${on ? 'on' : ''}" data-a="npflag" data-v="${k}" role="switch" aria-checked="${!!on}" aria-label="${esc(t)}"></button></div>`;
      const card = (vv, l, h) => `<button class="${v === vv ? 'on' : ''}" data-a="npver" data-v="${esc(vv)}" aria-pressed="${v === vv}">${im(sceneUrl(scenesOf({ ver: vv })[0], 1))}<span class="t"><b>${esc(vv)}</b><small>${l}</small></span><span class="h">${h}</span></button>`;
      // Beta Fabric versions (26.3): a card only when this account or this machine was let in. The list is
      // the launcher's own (profiles.rs fabric_versions, via versionsByLoader), so the card and Play agree.
      return dlgFrame(`<h2>New profile</h2>
      <input class="field np-n" id="npname" aria-label="Profile name" placeholder="Name, for example ${v === '1.8.9' ? 'Bedwars' : 'Survival'}" value="${esc(d.name || '')}" data-in="npname">
      <div class="np-v" role="group" aria-label="Minecraft version">${card('1.8.9', 'Forge', 'Hypixel and PvP')}${card('1.21.11', 'Fabric', 'Newer servers and shaders')}${betaVers().map((vv) => card(vv, 'Fabric, beta', 'For testers. May have bugs')).join('')}</div>
      <div class="np-l">${from ? sw('nokeys', !d.nokeys, 'Copy keybinds', `From ${esc(from.name)}`) : ''}${sw('browse', d.browse, 'Add mods next', 'Opens the mod browser after creating')}${newProfAdv(d, v, sw)}</div>
      <div class="np-i"><span>Already have a setup?</span>${B('sm', ic('layers', 15) + 'Import a modpack', 'npstart', 'modpack')}${B('sm', ic('download', 15) + 'Import from another client', 'npstart', 'import')}</div>`, cancel + B('pri', 'Create profile', 'docreate'), 620); }
    case 'modpack': {
      if (d.busy) return dlgFrame(`<div class="dlg-ico">${ic('layers', 22)}</div><h2>Reading the pack</h2><p>Checking the pack before downloading.</p>`, cancel, 480);
      if (d.refused) return dlgFrame(`<div class="dlg-ico red">${ic('alert', 22)}</div><h2>This pack can’t be imported</h2><p>${esc(d.refused)}</p>`, cancel + B('pri', 'Pick another', 'mpick'), 500);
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
      return dlgFrame(`<h2>How do you want to add mods?</h2><p>You can change this at the top of Mods or in Settings.</p>
      <div class="dmk-list">${opt('def', 'layers', 'Pick default profiles', 'Pick the profiles your mods go to. Only mods that work on them are shown, and Add installs to all of them.')}
      ${opt('each', 'grid', 'Choose each time', 'Shows mods for all your profiles. Press Add to select the profiles.')}</div>`,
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
      return dlgFrame(`<h2>Install to profiles</h2><p>Mods are only added to compatible profiles. Each mod shows the profiles it supports.</p>
      <div class="dpk-list">${list.map((p) => { const t = on.includes(p.id); return `<button class="checkrow dpk-row ${t ? 'on' : ''}" data-a="disctick" data-v="${p.id}"><span class="cbox ${t ? 'on' : ''}">${t ? ic('check', 14, 3) : ''}</span>${im(pic(p, 1))}<span class="t"><b>${esc(p.name)}</b>${ver(p)}</span>${p.mods != null ? `<span class="dpk-n">${p.mods} ${p.mods === 1 ? 'mod' : 'mods'}</span>` : ''}</button>`; }).join('')}</div>`,
        B('ghost', on.length === list.length ? 'Clear selection' : 'Select all', 'disctickall') + '<div style="flex:1"></div>' + cancel + `<button class="btn pri" data-a="discgo" ${on.length ? '' : 'disabled'}>Show mods</button>`, 480);
    }
    case 'import': return ImportDlg();
    /* Link Discord (live.js): opened by the notification a /link in the Discord sends. d.phase: load, ask, gone. */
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
    case 'update': { const u = (window.LIVE_UPD || { ver: '1.1.13', next: '1.1.14', notes: ['Profile row along the bottom', 'Mods from Modrinth and CurseForge', 'Skins live inside Cosmetics'] }); return dlgFrame(`<div class="dlg-ico">${ic('download', 22)}</div><h2>Sour Client ${esc(u.next)} is ready</h2><p>The update is downloaded. Restart to install it.</p>${u.notes.length ? `<ul style="margin:0;padding-left:18px;color:var(--mute);line-height:1.6;font-size:13.5px">${u.notes.map((n) => `<li>${esc(n)}</li>`).join('')}</ul>` : ''}`, B('ghost', 'Later', 'dlgclose') + (window.LIVE_UPD ? B('pri', 'Restart now', 'updrestart') : B('pri', 'Restart now', 'dlgok', 'Sour Client restarts here'))); }
    case 'autoupdate': return dlgFrame(`<div class="dlg-ico">${ic('download', 22)}</div><h2>Updating to ${esc(d.next || 'the new version')}</h2><p>Sour Client installs it in <b class="num">${d.left}</b> ${d.left === 1 ? 'second' : 'seconds'} and reopens by itself.</p>`, B('ghost', 'Not now', 'autoupdnot') + B('pri', 'Update now', 'autoupdnow'));
    case 'updateToPlay':return window.LIVE_UPD ? dlgFrame(`<div class="dlg-ico">${ic('download', 22)}</div><h2>Update to play</h2><p>Sour Client ${esc(window.LIVE_UPD.next)} is ready. It installs first, then your game starts.</p>`, cancel + B('pri', 'Update and restart', 'updrestartplay')) : dlgFrame(`<div class="dlg-ico">${ic('download', 22)}</div><h2>Update to play</h2><p>Sour Client 1.1.14 fixes a problem that stops 1.8.9 from starting. Update first, then press Play again.</p><div class="track" style="width:100%"><i style="width:64%"></i></div><span style="font-size:12.5px;color:var(--faint)" class="num">Downloading 21.6 of 33.7 MB</span>`, cancel + B('pri', 'Update and restart', 'dlgok', 'Updating'));
    case 'stop': return dlgFrame(`<div class="dlg-ico red">${ic('stop', 20)}</div><h2>Stop ${esc(prof(x || S.sel).name)}?</h2><p>The game closes straight away. Unsaved singleplayer progress is lost.${RUNNING().length > 1 ? ' Your other game keeps running.' : ''}</p>`, B('ghost', 'Keep playing', 'dlgclose') + (RUNNING().length > 1 ? B('danger', 'Stop all ' + RUNNING().length, 'stopallask') : '') + B('danger solidd', 'Stop', 'dostop'), RUNNING().length > 1 ? 500 : 460);
    case 'frConfirm': { const blk = d.k === 'block';
      if (d.k === 'close') return dlgFrame(`<div class="dlg-ico red">${ic('trash', 20)}</div><h2>Delete your chat with ${esc(x)}?</h2><p>The chat is removed for both of you. Either of you can start a new one.</p>`, B('ghost', 'Cancel', 'dlgclose') + B('danger solidd', 'Delete chat', 'dofr'));
      return dlgFrame(`<div class="dlg-ico red">${ic(blk ? 'lock' : 'x', 20)}</div><h2>${blk ? 'Block' : 'Remove'} ${esc(x)}?</h2><p>${blk ? esc(x) + ' is removed as a friend and can’t send you requests or messages. They aren’t notified. You can unblock them in Friends settings.' : esc(x) + ' is removed from your friends list. Your chat stays until it expires, and either of you can send a new request.'}</p>`,
        B('ghost', 'Cancel', 'dlgclose') + B('danger solidd', blk ? 'Block' : 'Remove friend', 'dofr')); }
    case 'stopAll': return dlgFrame(`<div class="dlg-ico red">${ic('stop', 20)}</div><h2>Stop all ${RUNNING().length} games?</h2><p>${RUNNING().map((id) => esc(prof(id).name)).join(' and ')} close straight away. Unsaved singleplayer progress is lost.</p>`, B('ghost', 'Keep playing', 'dlgclose') + B('danger solidd', 'Stop all', 'dostopall'));
    case 'another': { const o = (d.others || []).map((id) => esc(prof(id).name)).join(' and ');
      return dlgFrame(`<div class="dlg-ico">${ic('layers', 20)}</div><h2>${o} is already running</h2><p>You can run ${esc(prof(x).name)} next to it, or close ${o} first. Two games at once use about twice the memory.</p>
        <div class="kv" style="padding:12px 0 0;border:0"><span class="t"><b>Always allow this</b><span>Settings, Run more than one game</span></span><button class="tog ${S.prefs.multi ? 'on' : ''}" data-a="pref" data-v="multi" aria-label="Run more than one game"></button></div>`,
        B('ghost', 'Cancel', 'dlgclose') + B('', 'Close ' + o + ' first', 'stopothers') + B('pri', 'Run both', 'runboth'), 540); }
    case 'crash': return dlgFrame(`<div class="dlg-ico red">${ic('alert', 22)}</div><h2>Minecraft closed unexpectedly</h2><p>g stopped 41 seconds after it opened. The log points at <b style="color:var(--fg)">Skytils 1.10.0</b>, which needs a newer NotEnoughUpdates.</p><div class="checkrow"><span class="t"><b>Turn off Skytils and try again</b><span>You can enable it again on the profile’s Mods tab</span></span></div>`, B('ghost', 'Copy crash report', 'toast', 'Crash report copied') + B('', 'Open log', 'toast', 'Opens the game log') + B('pri', 'Fix and play', 'dlgok', 'Skytils turned off. Starting g'), 500);
    case 'unsaved': return dlgFrame(`<h2>Save changes to ${esc(prof(S.detail || 'g').name)}?</h2><p>This profile has unsaved changes.</p>`, B('ghost', 'Discard', 'dodiscard') + B('', 'Keep editing', 'dlgclose') + B('pri', 'Save', 'dosave'));
    case 'deleteCloak': return dlgFrame(`<div style="display:flex;gap:16px;align-items:center"><img src="${ccImg(D.cloaks[x] ? x : 0)}" style="width:60px;height:96px;object-fit:cover;border-radius:8px" alt=""><div style="display:flex;flex-direction:column;gap:8px"><h2>Delete this cloak image?</h2><p>${esc(D.cloakNames[x] || '')} is removed from your saved cloaks.</p></div></div>`, cancel + (window.sour ? B('danger solidd', 'Delete', 'ccdel', x) : B('danger solidd', 'Delete', 'dlgok', 'Cloak image deleted')));
    case 'deleteSkin': return dlgFrame(`<h2>Delete the ${esc((D.skins[x] || D.skins[1]).n)} skin?</h2><p>It’s removed from your saved skins. Your current skin stays the same.</p>`, cancel + (window.sour ? B('danger solidd', 'Delete', 'skindel', x) : B('danger solidd', 'Delete', 'dlgok', 'Skin deleted')));
    case 'rmShotFolder': return dlgFrame(`<h2>Remove ${esc(x)}?</h2><p>Its screenshots won’t show here. The files stay on your computer.</p>`, cancel + (window.sour ? B('danger solidd', 'Remove', 'shotrmf', esc(x)) : B('danger solidd', 'Remove', 'dlgok', x + ' is off your screenshots')));
    case 'deleteShots': { const ids = S.shotSel || [], n = ids.length, few = ids.slice(0, 4).map((id) => D.shots.find((y) => y[0] === id)).filter(Boolean);
      return dlgFrame(`<div style="display:flex;gap:16px;align-items:center"><div class="shotstack">${few.map((s) => `<img src="${shotSrc(s, 1)}" alt="">`).join('')}</div><div style="display:flex;flex-direction:column;gap:8px"><h2>Delete ${n === 1 ? 'this screenshot' : `${n} screenshots`}?</h2><p>${n === 1 ? 'It moves' : 'They move'} to the ${BIN}.</p></div></div>`, cancel + B('danger solidd', `Delete ${n}`, 'shotdelmany')); }
    case 'deleteShot': return dlgFrame(`<div style="display:flex;gap:16px;align-items:center"><img src="${D.shots.find((y) => y[0] === x) ? shotSrc(D.shots.find((y) => y[0] === x), 1) : shot((x || 'menu') + '-sq')}" style="width:80px;height:80px;object-fit:cover;border-radius:10px" alt=""><div style="display:flex;flex-direction:column;gap:8px"><h2>Delete this screenshot?</h2><p>It moves to the ${BIN}.</p></div></div>`, cancel + (window.sour ? B('danger solidd', 'Delete', 'shotdel', x) : B('danger solidd', 'Delete', 'dlgok', 'Moved to the Recycle Bin')));
    case 'discRemove': { const ids = S.dialog.ids || [], one = ids.length === 1;
      return dlgFrame(`<h2>Remove ${esc(x)}?</h2><p>${one ? `This takes it out of ${esc(prof(ids[0]).name)}.` : `This takes it out of ${ids.slice(0, -1).map((id) => esc(prof(id).name)).join(', ')} and ${esc(prof(ids[ids.length - 1]).name)}.`} Your other profiles keep their copy.</p>`,
        cancel + B('danger solidd', 'Remove', 'dlgok', 'Removed ' + x)); }
    case 'modWarn': return dlgFrame(`<h2>Add ${esc(x)}?</h2><p>${esc(d.text)}</p>`, cancel + B('pri', 'Add anyway', 'modwarnok', esc(x)));
    case 'removeMods': { const l = modPicked(prof(S.detail)), n = l.length; return dlgFrame(`<h2>Remove ${n} ${n === 1 ? 'mod' : 'mods'}?</h2><p>${esc(l.slice(0, 6).join(', '))}${n > 6 ? ` and ${n - 6} more` : ''}. Other profiles keep their copies.</p>`, cancel + B('danger solidd', 'Remove', 'dlgok', `Removed ${n} ${n === 1 ? 'mod' : 'mods'}`)); }
    case 'removeMod': return dlgFrame(`<h2>Remove ${esc(x || 'this mod')}?</h2><p>The file is removed from this profile’s mods folder. Other profiles keep their copy.</p>`, cancel + B('danger solidd', 'Remove', 'dlgok', 'Removed ' + (x || 'the mod')));
    case 'restoreAll': return dlgFrame(`<div class="dlg-ico">${ic('reset', 22)}</div><h2>Restore every launcher setting?</h2><p>Resets launcher, game and appearance settings to default, including launcher size. Your profiles, accounts, mods and screenshots are kept.</p>`, cancel + B('pri', 'Restore', 'dorestoreall'), 470);
    case 'restore': return dlgFrame(`<h2>Restore default look?</h2><p>Resets background, glass, tint, vignette and accent to default.</p>`, cancel + B('pri', 'Restore', 'dorestore'));
    case 'goldUpsell': { const [gt, gl, own] = GOLD_WHY[d.why || x] || GOLD_WHY.all; return dlgFrame(`${goldShow('u')}<h2>${gt}</h2><p>${gl}</p>${own ? '<h3 class="gl20">Also in Sour Gold</h3>' : ''}${perks(own)}${!window.LIVE_CCOK || window.LIVE_CCOK() ? `<button class="btn ghost ge-code" data-a="dlg" data-v="redeem">${ic('gift', 15)}I have a creator code</button>` : ''}`, B('ghost', 'Not now', 'dlgclose') + B('gold', 'See plans', window.sour ? 'openurl' : 'toast', window.sour ? 'https://sourclient.com/pricing' : 'Opens plans on sourclient.com'), 520); }
    case 'redeem': {
      const st = d.step || 'enter';
      if (st === 'check') return dlgFrame(`<div class="dlg-ico gold"><span class="spin" style="width:22px;height:22px;border-top-color:var(--gold)"></span></div><h2>Checking ${esc(d.code)}</h2>`, '');
      if (st === 'done') return dlgFrame(`${goldShow('r', 'short')}<h2>Code added</h2><p>Your trial starts the next time you launch the game.</p>${gFacts([['Code', d.code], ['From', d.by], ['Length', (d.days || 3) + ' days']])}`, B('pri', 'Done', 'dlgclose'), 520);
      return dlgFrame(`<div class="dlg-ico gold">${ic('gift', 22)}</div><h2>Enter a creator code</h2><p>Accounts that are new to Sour Gold get a free trial.</p><input id="codein" class="field code-in" maxlength="20" placeholder="Code" aria-label="Creator code" value="${esc(d.code || '')}" autocomplete="off" spellcheck="false">${d.err ? `<span class="ccerr" role="alert">${ic('alert', 14, 2.2)}${esc(d.err)}</span>` : ''}`, cancel + B('gold', 'Redeem', 'doredeem'));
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
  return `<div class="emo-pop ${once(key, 'in')}" data-emo><div class="search emo-s">${ic('search', 15)}<input class="field emo-q" data-in="emoQ" placeholder="Search emoji" value="${esc(S.emoQ || '')}" autocomplete="off"></div>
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
      : '<span style="font-size:12.5px;color:var(--faint)">No blocked players. Blocking someone removes them as a friend. They aren’t notified.</span>'}
    <p style="font-size:12px;color:var(--faint);line-height:1.5;margin:18px 0 10px">Messages are kept for ${window.LIVE_FR ? window.LIVE_FR.days() : 30} days, then deleted. Staff can only read a chat if someone in it reports it.</p>
    <button class="btn sm ghost" data-a="${window.LIVE_FR ? 'openurl' : 'toast'}" data-v="${window.LIVE_FR ? 'https://sourclient.com/content-policy.html' : 'Opens sourclient.com/content-policy'}">Chat rules ${ic('ext', 13)}</button></div>`;
}
function Drawer() {
  if (!S.drawer) return '';
  const cls = (S.drawerOut ? 'out' : once('drawer', 'in') || (dvSwitch ? 'vin' : '')) + (dvBack ? ' dvb' : '');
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
      <div class="fr" style="cursor:default;position:relative"><span class="on-dot ${f.on === 2 ? 'idle' : f.on ? '' : 'off'}">${head(f.n)}</span><span class="t">${frName(f.n)}<span>${esc(f.st)}</span></span>${f.join ? `<button class="btn sm pri" data-a="joinfriend" data-v="${esc(f.n)}">Join</button>` : ''}${isFr ? '' : frReqBtn(f.n)}<button class="ibtn ${S.chatMenu ? 'on' : ''}" data-a="chatmenu" title="More">${ic('dots', 18)}</button>
        ${S.chatMenu ? `<div class="menu in chatmenu" data-chatmenu><button class="mi" data-a="grpwith">${ic('users', 16)}Make a group with ${esc(f.n)}</button><button class="mi" data-a="${window.LIVE_FR ? 'openurl' : 'toast'}" data-v="${window.LIVE_FR ? 'https://sourclient.com/player.html?u=' + encodeURIComponent(f.n) : 'Opens ' + f.n + ' on sourclient.com'}">${ic('ext', 16)}View profile</button><div class="msep"></div>
          <button class="mi" data-a="frmute">${ic(isMuted('n:' + f.n) ? 'bell' : 'belloff', 16)}${isMuted('n:' + f.n) ? 'Unmute' : 'Mute'}</button>${isFr ? `<button class="mi" data-a="frconfirm" data-v="remove">${ic('x', 16)}Remove friend</button>` : `<button class="mi" data-a="frconfirm" data-v="close">${ic('trash', 16)}Delete chat</button>`}<button class="mi red" data-a="frconfirm" data-v="block">${ic('lock', 16)}Block</button><button class="mi red" data-a="reportchat">${ic('flag', 16)}Report chat…</button></div>` : ''}</div>
      <div class="chat scroll ">${window.LIVE_FR ? '' : '<div class="day"><span>Today</span></div>'}${log.map(([who, t, at, st, id, rq]) => { if (who === 'day') { last = ''; return `<div class="day"><span>${esc(t)}</span></div>`; } if (who === 'sys') { last = ''; return `<div class="sysl">${esc(t)}</div>`; } const g = who === last; last = who; return bubH(who, t, at, st, id, rq, g); }).join('')}
        ${lastMine ? `<span class="seen">${window.LIVE_FR ? esc(window.LIVE_FR.dmSeen(f.n)) : 'Sent ' + log[log.length - 1][2]}</span>` : ''}</div>
      ${ChatCompose(f)}</div>`; }
  return FrList(cls, gearBtn, closeBtn);
}

/* ------------------------------------------------------------------ onboarding + tour */
const OB = ['Sign in', 'Updates', 'Terms', 'Public profile', 'Versions', 'Home', 'Import'];
// the picture beside each step: our own scenes, one per page
const OB_ART = ['spring', 'skies', 'monument', 'winter', 'island', 'garden', 'camp'];
/* Large or small profile cards on Home, each with a small drawing of the page. Setup and the one-time question both use it. */
const homeCards = () => { const box = (c, x, y, w, h) => `<rect class="${c}" x="${x}" y="${y}" width="${w}" height="${h}" rx="2.5"/>`, row = (y, w, h) => [0, 1, 2, 3].map((n) => box(n ? 'c' : 'c on', 8 + n * (w + 3), y, w, h)).join('');
  return `<div class="ob-v hc">${[['large', 'Large', 'Below Play', box('t', 8, 57, 46, 5) + box('p', 112, 54, 40, 11) + row(71, 33.75, 21)], ['small', 'Small', 'Beside Play', box('t', 8, 70, 46, 5) + row(81, 23, 11) + box('p', 112, 81, 40, 11)]].map(([k, n, h, d]) => { const on = (UIP.hsize === 'small' ? 'small' : 'large') === k;
    return `<button class="${on ? 'on' : ''}" data-a="hsize" data-v="${k}" aria-pressed="${on}"><img src="${sceneUrl('camp', 1)}" alt=""><svg viewBox="0 0 160 100" aria-hidden="true">${box('w', 57, 9, 46, 34)}${box('w', 106, 9, 46, 34)}${d}</svg>${on ? `<span class="cbox on">${ic('check', 14, 3)}</span>` : ''}<b>${n}</b><span>${h}</span></button>`; }).join('')}</div>`; };
function Onboarding() {
  const i = S.ob, o = S.obs;
  let main = '', next = B('pri', 'Continue', 'obnext'), back = i > 0 ? B('ghost', 'Back', 'obback') : '<span></span>';
  if (i === 0) {
    main = `<h2>Sign in to play</h2><p>Sign in with the Microsoft account that owns Minecraft: Java Edition.</p><div class="grow">${o.si === 'done' ? `<div class="checkrow"><img class="head" src="${o.who && o.who.head ? esc(o.who.head) : 'a/head/NovaRunner.png'}" style="width:44px;height:44px;border-radius:10px" alt=""><span class="t"><b>Signed in as ${esc(o.who ? o.who.n : 'NovaRunner')}</b><span>Minecraft: Java Edition</span></span><span style="color:var(--zest-txt)">${ic('check', 20, 2.6)}</span></div>`
      : o.si === 'wait' ? `<div class="checkrow"><span class="spin"></span><span class="t"><b>${o.code ? 'Enter ' + esc(o.code) + ' at microsoft.com/link' : 'Finish in the Microsoft window'}</b><span>This continues automatically</span></span></div><button class="btn ghost" style="align-self:center" data-a="sicancel">Cancel</button>` : `${o.si === 'failed' ? `<div class="checkrow"><span class="dlg-ico red" style="width:38px;height:38px">${ic('alert', 18)}</span><span class="t"><b>Sign-in didn’t finish</b><span>${esc(o.err || 'Try again, or use your web browser.')}</span></span></div>` : ''}<button class="ms-btn" data-a="obsign"><svg width="20" height="20" viewBox="0 0 21 21"><rect width="10" height="10" fill="#f25022"/><rect x="11" width="10" height="10" fill="#7fba00"/><rect y="11" width="10" height="10" fill="#00a4ef"/><rect x="11" y="11" width="10" height="10" fill="#ffb900"/></svg>Sign in with Microsoft</button><button class="btn ghost" style="align-self:center" data-a="obsign" data-v="browser">Use my web browser</button>`}</div>`;
    if (o.si !== 'done') next = `<button class="btn pri" disabled>Continue</button>`;
  } else if (i === 1) main = `<h2>Updates</h2><p>Sour Client updates automatically.</p><div class="grow">${o.upd ? (window.LIVE_OB && S.hasUpdate ? `<div class="checkrow"><span class="dlg-ico" style="width:38px;height:38px">${ic('download', 20)}</span><span class="t"><b>Sour Client ${esc(window.LIVE_UPD.next)} is ready</b><span>It installs the next time Sour Client starts</span></span></div>` : `<div class="checkrow"><span class="dlg-ico" style="width:38px;height:38px">${ic('check', 20, 2.6)}</span><span class="t"><b>Sour Client is up to date</b><span>Sour Client ${esc(window.LIVE_UPD ? window.LIVE_UPD.ver : '1.1.13')}</span></span></div>`) : `<div class="checkrow"><span class="spin"></span><span class="t"><b>Checking for updates</b><span>This only takes a moment</span></span></div>`}</div>`;
  else if (i === 2) { main = `<h2>Before you start</h2><p>Please read and accept the terms to use Sour Client. You also need to own Minecraft: Java Edition.</p><div class="grow">${[['Terms of Use', 'https://sourclient.com/terms'], ['Privacy Policy', 'https://sourclient.com/privacy'], ['Minecraft EULA', 'https://www.minecraft.net/en-us/eula']].map(([n, u]) => `<button class="checkrow" data-a="${window.LIVE_OB ? 'oblink' : 'toast'}" data-v="${window.LIVE_OB ? u : 'Opens ' + n}"><span class="t"><b>${n}</b></span>${ic('ext', 16)}</button>`).join('')}
      <button class="checkrow" style="background:none;box-shadow:none;padding-left:2px" data-a="obterms"><span class="cbox ${o.terms ? 'on' : ''}">${o.terms ? ic('check', 14, 3) : ''}</span><span class="t"><b>I have read and accept these</b></span></button></div>`; if (!o.terms) next = `<button class="btn pri" disabled>Continue</button>`; }
  else if (i === 3) main = `<h2>Your public profile</h2><p>Choose what the players page on sourclient.com shows about you. Change this any time in Settings.</p><div class="grow" style="gap:6px">${[['on', 'Appear on the players page', 'Players can find you by name'], ['playtime', 'Playtime', 'Hours you have played'], ['cosmetics', 'Cosmetics', 'What you own and wear']].map(([k, n, h]) => `<div class="checkrow"><span class="t"><b>${n}</b><span>${h}</span></span><button class="tog ${S.pub[k] ? 'on' : ''}" data-a="pub" data-v="${k}"></button></div>`).join('')}</div>`;
  else if (i === 4) { const g = o.games || { '1.8.9': true }; main = `<h2>Choose your versions</h2><p>We’ll make a profile for each one. You can add more any time.</p><div class="grow"><div class="ob-v">${[['1.8.9', 'Forge', 'Hypixel, Bed Wars and PvP servers', 'mine'], ['1.21.11', 'Fabric', 'Newer servers, singleplayer and shaders', 'trials']].map(([v, l, h, k]) => `<button class="${g[v] ? 'on' : ''}" data-a="obgame" data-v="${v}" aria-pressed="${!!g[v]}"><img src="${sceneUrl(k, 1)}" alt=""><span class="cbox ${g[v] ? 'on' : ''}">${g[v] ? ic('check', 14, 3) : ''}</span><b>${v}<small>${l}</small></b><span>${h}</span></button>`).join('')}</div></div>`; }
  else if (i === 5) main = `<h2>Choose your profile cards</h2><p>Pick how your profiles look on Home. You can change this any time in Settings.</p><div class="grow">${homeCards()}</div>`;
  else { main = `<h2>Import your setup</h2><p>Copy profiles and settings from other clients. Nothing is changed in them.</p><div class="grow" style="gap:6px">${window.LIVE_IMPORT ? window.LIVE_IMPORT().map(impRow).join('') : [['Lunar Client', '3 profiles, keybinds, 2 resource packs'], ['Badlion Client', '2 profiles, keybinds']].map(([n, h]) => `<div class="checkrow"><span class="cbox on">${ic('check', 14, 3)}</span><span class="t"><b>${n}</b><span>${h}</span></span></div>`).join('')}</div>`;
    next = B('ghost', 'Skip', 'obdone', 'skip') + B('pri', 'Import', 'obdone', 'import'); back = B('ghost', 'Back', 'obback'); }
  if (o.last != null && i === o.last && !(i === 2 && !o.terms)) next = B('pri', 'Done', 'obdone');
  const re = o.last != null, n = re ? o.last - o.first + 1 : OB.length, at = re ? i - o.first : i;
  return `<div class="ob"><header class="top9"><span class="wm9"><img src="${markSrc()}" alt=""><span><b>SOUR</b> CLIENT</span></span><i class="sp"></i>${wctl()}</header>
    <section class="ob-main"><div class="ob-p" role="progressbar" aria-valuemin="1" aria-valuemax="${n}" aria-valuenow="${at + 1}" aria-label="Setup">${Array.from({ length: n }, (_, k) => `<i class="${k <= at ? 'on' : ''}"></i>`).join('')}</div>
      <small class="ob-n">${n > 1 ? `Step ${at + 1} of ${n}` : ''}</small>
      <div class="ob-c scroll ${once('obstep' + i, 'ob-anim')}" data-key="obc-${i}">${main}</div><div class="ob-f">${back}<span>${next}</span></div></section>
    <aside class="ob-art" aria-hidden="true">${[OB_ART[i - 1], OB_ART[i]].filter(Boolean).map((k) => `<div data-key="oba-${k}" class="${k === OB_ART[i] ? once('oba-' + k, 'blurin') : ''}" style="background-image:url(${sceneUrl(k)})"></div>`).join('')}
      <p class="ob-tip"><span id="sptip">${esc(TIPS[S.tipI % TIPS.length])}</span></p></aside>
  </div>`;
}
const TOUR = [
  ['rail', 'Your profiles', 'Each profile has its own version, mods and settings. Select one to play it.'],
  ['play', 'Play', 'Starts the selected profile. The button beside it opens the profile’s settings.'],
  ['board', 'Home widgets', 'See your playtime and friends here. Sour Gold members can rearrange them.'],
  ['nav-profiles', 'Profiles', 'Create, rename and import profiles, or change their pictures.'],
  ['nav-discover', 'Discover', 'Find mods and resource packs, and add them to your profiles.'],
  ['nav-you', 'You', 'Your cosmetics, skins, screenshots and playtime.'],
  ['friends', 'Friends', 'See who’s online, chat and join their server.'],
  ['acct', 'Your account', 'Switch accounts and open Settings. You can replay this tour from Settings > About.'],
];
function Tour() {
  if (S.tour == null) return '';
  return `<div id="tour" style="position:absolute;inset:0;z-index:45"><div class="tour-hole" id="thole"></div><div class="tour-card" id="tcard">
    <small>${S.tour + 1} of ${TOUR.length}</small><h3>${TOUR[S.tour][1]}</h3><p>${TOUR[S.tour][2]}</p>
    <div class="tour-f"><div class="tdots">${TOUR.map((_, k) => `<i class="${k === S.tour ? 'on' : ''}"></i>`).join('')}</div><span style="display:flex;gap:6px">${B('ghost sm', 'Skip', 'tourend')}${S.tour ? B('ghost sm', 'Back', 'tourback') : ''}${B('pri sm', S.tour === TOUR.length - 1 ? 'Finish' : 'Next', 'tournext')}</span></div></div></div>`;
}
/* The spotlight hole. Measured only once, it came out too wide and too low: the step could be measured while the
   bottom bar or a page was still sliding in (an entrance transform moves the box), and the rail's own box runs the
   whole width up to Play. So the hole is the union of what is really drawn inside the target (cards, buttons), and
   it is measured again every frame for a moment after each step and on resize, until the layout has settled. */
function tourBox(el) {
  const kids = (el.matches('[data-tour="board"]') ? [...el.querySelectorAll('[data-w]')] : [...el.children]).filter((c) => c.offsetWidth && c.offsetHeight && getComputedStyle(c).visibility !== 'hidden');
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
const ENTER_SET = new Set(ENTER_CLS), JS_CLS = new Set(['live', 'has-pill', 'has-ring', 'dragging', 'over', 'sdo', 'sft', 'sfb']);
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
  const ghostTo = (el) => el.matches('.toast') ? 'translateY(-18px)' : el.matches('.lpop') ? 'translateX(18px)' : el.matches('.bottom') ? 'translateY(30px)' : 'translateY(-4px) scale(.97)';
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
let dvKey = null, dvSwitch = false, dvBack = false;
const dvDepth = (k) => (k === 'list' ? 0 : /^[cg]:/.test(k) ? 1 : 2);   // going deeper moves left, going back moves right
const drawerView = () => (S.drawer && !S.drawerOut ? S.frView || (S.chatGroup ? 'g:' + S.chatGroup : S.chatWith ? 'c:' + S.chatWith : 'list') : null);
function dvLeave() {
  const was = dvKey, now = drawerView(); dvKey = now;
  if (!was || !now || was === now) return false;
  dvBack = dvDepth(now) < dvDepth(was);
  const dr = win.querySelector('.layer > .drawer:not(.mghost)'); if (!dr) return false;
  const g = dr.cloneNode(true);
  g.className = 'drawer dvghost mghost' + (dvBack ? ' dvb' : ''); g.removeAttribute('data-key');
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
  const removed = morph(win, Bg() + (S.ob != null ? Onboarding() : Shell()) + `<div class="layer" data-key="layer">${S.ob == null ? Drawer() + Menu() + Tour() : ''}${Dialog()}${S.toast ? `<div class="toast ${S.toast.warn ? 'warn' : ''} ${S.toast.act ? 'act' : ''} ${once('toast' + S.toast.k, 'in')}" data-key="toast${S.toast.k}"${S.toast.act ? ` role="button" tabindex="0" data-a="${S.toast.act.a}" data-v="${esc(S.toast.act.v)}"` : ''}>${S.toast.act ? ic(S.toast.act.ico, 17) : ic(S.toast.warn ? 'alert' : 'check', 17, S.toast.warn ? 2.1 : 2.6)}${S.toast.act ? `<span class="t"><b>${esc(S.toast.t)}</b><span>${esc(S.toast.act.sub)}</span></span>` : `<span class="tx">${esc(S.toast.t)}</span>`}${S.toast.warn && !S.toast.act ? `<button class="tclose" data-a="toastx" aria-label="Close">${ic('x', 14)}</button>` : ''}</div>` : ''}</div>`);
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
// An error stays long enough to read (8 to 20 s, by length) and has a close button.
function toast(t, warn, act) { S.toast = { t, k: Date.now(), warn: !!warn, act: act || null }; clearTimeout(toastT); toastT = setTimeout(() => { S.toast = null; render(); }, act ? 12000 : warn ? Math.min(20000, Math.max(8000, String(t).length * 90)) : Math.max(2400, String(t).length * 60)); }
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
  pin: (v, el, e) => { if (e) e.stopPropagation(); const on = pinned(v); S.pins = on ? S.pins.filter((x) => x !== v) : [...S.pins, v]; if (S.menu && S.menu.type === 'prof') S.menu = null; },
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
  browseclose: () => { S.mbNet = null; S.cfHold = false; S.browseOut = true; render(); setTimeout(() => { S.browse = false; S.browseOut = false; S.modPick = null; render(); }, 120); return false; },
  modcat: (v) => { S.modCat = v; },
  modsort: (v) => { S.modSort = v; },
  modpick: (v) => { S.modPick = v || null; },
  install: (v, el, e) => { if (e) e.stopPropagation(); S.inst[v] = 'busy'; setTimeout(() => { S.inst[v] = 'done'; toast(v + ' added to ' + prof(S.detail).name); render(); }, 1100); },
  ptall: () => { if (S.page !== 'playtime') go('playtime'); S.ptAll = true; S.menu = null; },
  ptallback: () => { S.ptAll = false; },
  impbring: (v) => { S.impBring = S.impBring || [true, true, true, true, true]; S.impBring[+v] = !S.impBring[+v]; },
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
  // The search carries over (browse cleared S.modQ but the typed box kept its text, so
  // the box said "appleskin" over the whole unfiltered list).
  discto: (v) => { if (!S.menuHold) S.menu = null; if (v === S.discP) return; S.discP = v; S.discPs = [v]; S.detail = v; S.modPick = null; S.inst = {}; S.keepQ = true; ACT.browse(); },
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
  prail: (v) => { UIP.rail = v; saveUIP(); S.menu = null; },
  hsize: (v) => { UIP.hsize = v; saveUIP(); },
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
  grpiconset: (v) => { S.chatMenu = false; S.grpIconOpen = false; const g = grp(S.chatGroup); if (!g) return false; g.icon = v || null; if (HOOK.grpIcon) HOOK.grpIcon(g, v || ''); else {} },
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
  toastx: () => { clearTimeout(toastT); S.toast = null; },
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
  dorestore: () => { Object.assign(S, { bg: 'profile', frost: 62, fblur: 40, tint: 3, vig: 50, dim: 30, bgblur: 0, accent: '#087815' }); closeDlg(); return false; },
  doredeem: () => { const c = ((win.querySelector('#codein') || {}).value || '').trim().toUpperCase(); if (!c) return;
    // the prototype's answer; the launcher asks the server instead (live.js)
    Object.assign(S.dialog, { code: c, step: 'check', err: '' });
    setTimeout(() => { if (!S.dialog || S.dialog.type !== 'redeem') return; Object.assign(S.dialog, c === 'OLD' ? { step: 'enter', err: 'This account has already used a creator code.' } : { step: 'done', by: c, days: 3 }); render(); }, 900); },
  golddo: (v) => { closeDlg(() => { if (v === 'home') { go('home'); S.editing = true; } else go('cosmetics:cloak'); }); return false; },
  toast: (v) => { S.menu = null; toast(v); },
  noop: () => false,
  stok: () => { closeDlg(); return false; },
  stgo: () => { closeDlg(); return false; },
  /* home */
  wedit: () => { if (!homeGold()) { openDlg('goldUpsell', { why: 'home' }); return; } S.editing = !S.editing; },
  wremove: (v) => { S.widgets = S.widgets.filter((k) => k !== v); if (S.wcell) delete S.wcell[v]; },
  // added: its default slot or the nearest free cells (wgLayout); resized: stays put if it still fits, else moves
  wadd: (v) => { S.widgets.push(v); },
  // A new size takes the widget's own cell if it fits there, else the nearest free cells; with no room anywhere the size
  // stays and says so.
  wsize: (v) => { const [k, s] = v.split(':'), old = S.wsize[k]; if (old === s) return;
    const g = wgGeo(), cur = wgLayout(g).out[k] || [0, 0], { out, used } = wgLayout(g, k);
    S.wsize[k] = s; const [sc, sr] = wgSpan(k);
    // Back to a size it had: the cell it had then, unless it was moved in between or that cell is taken now.
    const was = (S.wprev || (S.wprev = {}))[k], same = was && String(was.at) === String(cur), home = same && was.s === s && wgFits(g, used, was.cell[0], was.cell[1], sc, sr) ? was.cell : null;
    const p = home || (wgFits(g, used, cur[0], cur[1], sc, sr) ? cur : wgNearest(g, used, cur[0], cur[1], sc, sr));
    if (!p) { S.wsize[k] = old; toast(`No free space for a ${s === 'w' ? 'wide' : 'tall'} widget. Move or remove one first`, true); return; }
    S.wprev[k] = home ? null : same ? Object.assign(was, { at: p }) : { s: old, cell: cur, at: p };
    S.wcell = wgSave(g, Object.assign({}, out, { [k]: p })); },
  wreset: () => { S.wcell = null; S.widgets = ['week', 'friends', 'quick', 'news', 'shots']; S.wsize = { week: 't', friends: 's', quick: 's', news: 's', shots: 's', gold: 's', community: 's', streak: 's' }; },
  /* cosmetics */
  costab: (v) => { if (v === 'cloak' && !gold()) { openDlg('goldUpsell', { why: 'cloak' }); return; } S.cosTab = v; S.gear = false; },
  ccback: () => { S.ccClosing = true; render(); setTimeout(() => { S.ccClosing = false; S.cosTab = 'wardrobe'; render(); }, 300); return false; },
  cat: (v) => { S.cosQ = ''; S.menu = null; catJump(v); },
  wear: (v) => { const it = BY[v]; if (S.worn[it.type] === v && S.focus === v) return; S.worn[it.type] = v; S.focus = v; S.gear = false; },
  unwear: (v) => { S.worn[BY[v].type] = null; },
  try9: (v) => { S.focus = v; S.gear = false; },
  slot: (v) => { catJump(v); if (S.worn[v]) S.focus = S.worn[v]; S.gear = false; },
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
  shotdelmany: () => { const ids = S.shotSel || []; closeDlg(() => { D.shots = D.shots.filter((s) => !ids.includes(s[0])); S.shotSel = null; toast(`Moved ${ids.length} to the ${BIN}`); render(); }); return false; },
  shotnav: (v) => { S.dialog.x = v; S.dialog.z = 1; S.dialog.px = 0; S.dialog.py = 0; },
  shotzoom: (v) => { const d = S.dialog; if (+v === 0) { d.z = 1; d.px = 0; d.py = 0; } else lbZoom(d, +v > 0 ? 1.25 : 0.8); },
  setsec: (v) => { S.setSec = v; },
  pref: (v) => { if (v === 'multi' && HOOK.setMulti) { HOOK.setMulti(!S.prefs.multi).then(render, (e) => toast(e)); return false; } S.prefs[v] = !S.prefs[v]; },
  pub: (v) => { S.pub[v] = !S.pub[v]; },
  bg: (v) => { S.bg = v; },
  accent: (v) => { if (!gold()) { openDlg('goldUpsell', { why: 'accent' }); return; } S.accent = v; },
  tour: () => { go('home'); S.tour = 0; },
  tournext: () => { if (S.tour >= TOUR.length - 1) { S.tour = null; } else S.tour++; },
  tourend: () => { S.tour = null; },
  tourback: () => { if (S.tour) S.tour--; },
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
// A store cloak's card plays its animated face while the pointer is on it (the website store does the same).
win.addEventListener('mouseover', (e) => { const c = e.target.closest('.citem'); const g = c && c.querySelector('img[data-anim]'); if (!g || g.dataset.still) return; g.dataset.still = g.getAttribute('src'); g.setAttribute('src', g.dataset.anim);
  const out = (ev) => { if (c.contains(ev.relatedTarget)) return; c.removeEventListener('mouseout', out); if (g.dataset.still) { g.setAttribute('src', g.dataset.still); delete g.dataset.still; } }; c.addEventListener('mouseout', out); });
/* Every <select class="sel-in"> opens the page's own list instead of Windows' unstyled white one. The select stays
 * the source of truth: a pick sets selectedIndex and fires
 * input + change, so app.js's and live.js's listeners run exactly as they did with the native list. The list is
 * clamped to the window like every menu: below the select, flipped above it, or pushed back in. */
let sdrop = null;
function closeSdrop() { if (!sdrop) return; const b = sdrop.box; b.classList.add('out'); setTimeout(() => b.remove(), 110); sdrop.sel.classList.remove('open', 'sdo'); document.removeEventListener('keydown', sdropKey, true); sdrop = null; }
function pickSdrop(i) {
  if (!sdrop) return; const s = sdrop.sel; closeSdrop(); if (s.selectedIndex === i) return;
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
  if (y < r.y) box.classList.add('up');
  const on = box.querySelector('.mi.on'); if (on) on.scrollIntoView({ block: 'nearest' });
  box.addEventListener('mousedown', (e) => e.preventDefault());   // the select keeps focus, so the keys keep working
  box.addEventListener('click', (e) => { e.stopPropagation(); const b = e.target.closest('.mi'); if (b) pickSdrop(+b.dataset.i); });
  sel.classList.add('open', 'sdo'); sdrop = { sel, box };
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
// The browser's own menu (Reload, Look Up, Search with Google) stays only where text is typed or marked, for copy and paste.
document.addEventListener('contextmenu', (e) => {
  if (!e.target.closest('input, textarea, [contenteditable]') && getSelection().isCollapsed) e.preventDefault();
});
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
  if (k === 'gldays') { const n = Math.max(1, Math.min(3650, +v || 1)); S.dialog.days = n; const e = new Date(TODAY); e.setDate(e.getDate() + n); const o = win.querySelector('#glend'); if (o) o.textContent = 'days from today, ends ' + fmtDay(e); return; }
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
  const ci = win.querySelector('#cropimg'); if (ci) ci.style.cssText = ccImgStyle(ci.getAttribute('src'));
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
  drag = { k: t.dataset.drag, x: e.clientX, y: e.clientY, cx: S.cc.x, cy: S.cc.y, rot: S.ccRot, f: t.offsetWidth * .004 }; t.setPointerCapture(e.pointerId); e.preventDefault();
});
win.addEventListener('pointermove', (e) => {
  if (!drag) return;
  const dx = (e.clientX - drag.x) / SC, dy = (e.clientY - drag.y) / SC;
  if (drag.k === 'crop') { S.cc.x = Math.max(-100, Math.min(100, Math.round(drag.cx + dx / drag.f))); S.cc.y = Math.max(-100, Math.min(100, Math.round(drag.cy + dy / drag.f))); paintCC(); }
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
/* ==================================================================== The look. */
// Home's background: everyone has the two in D.bgs, Gold adds its own pictures
const UPS = () => (gold() && window.LIVE_BGS ? window.LIVE_BGS() : []);
const upDel = (u) => `<button class="x" data-a="updel" data-v="${esc(u.k)}" title="Remove" aria-label="Remove ${esc(u.n)}">${ic('x', 13, 2.4)}</button>`;
IC.compass = '<circle cx="12" cy="12" r="9"/><path d="m15.5 8.5-2 5-5 2 2-5z"/>'; IC.filter = '<path d="M4 7h16M7 12h10M10 17h4"/>';
// a picture that only exists as the 128 px icon is too small to fill the window: the profile's scene stands in
const bigArt = (p) => (p.icon && window.sour && !(window.LIVE_PICFULL && window.LIVE_PICFULL(p)) ? sceneUrl(artOf(p)) : pic(p));
const heroPic = () => S.bgUrl || (S.bg === 'profile' ? bigArt(prof(S.sel)) : 'a/bg/autumn.jpg');
if (window.matchMedia && matchMedia('(prefers-reduced-motion: reduce)').matches) document.body.classList.add('no-motion');
const playBtn8 = (cls = '') => `<button class="play pl-${PLAY_LOOK} ${cls} ${RUN() === 'run' ? 'run' : RUN() ? 'busy' : ''}" id="playbtn" data-a="play" data-tour="play">${playHTML()}</button>`;
// Home shows the picked profile's progress itself, so its card would only cover the player.
function LaunchPop() {
  const ids = S.ob != null ? [] : RUNNING().filter((id) => !S.popHidden[id] && !(S.page === 'home' && id === S.sel)); if (!ids.length) return '';
  return `<div class="lpops">${ids.map((id) => { const p = prof(id), run = RUN(id) === 'run'; return `<div class="lpop ${once('lpop' + id, 'in')}" data-key="lp-${id}" role="status">${im(pic(p, 1))}<div class="t"><b class="nmw">${run ? `<span class="el">${esc(p.name)}</span> is running` : `Starting <span class="el">${esc(p.name)}</span>`}</b><div class="lstat" data-run="${id}">${statusHTML(id)}</div>${run ? `<div class="lpact"><button class="btn sm" data-a="stopask" data-v="${id}">Stop</button></div>` : RUN(id).stopping ? '' : `<div class="lpact"><button class="btn sm" data-a="launchcancel" data-v="${id}">Cancel</button></div>`}</div><button class="x" data-a="lpopx" data-v="${id}" title="Hide" aria-label="Hide">${ic('x', 15)}</button></div>`; }).join('')}</div>`;
}
win.addEventListener('click', (e) => { if (S.flt8 && !e.target.closest('.fw8,.sdrop')) { S.flt8 = false; render(); } }, true);
document.addEventListener('keydown', (e) => { if (e.key === 'Escape' && S.flt8) { S.flt8 = false; render(); } });

if (UIP.lk !== 1) { UIP.lk = 1; UIP.pv = 'list'; saveUIP(); }   // first start on this look: the profile list is the default view
UIP.dm = 'dropdown';

/* The launcher's own background, the way it ships: sharp on Home, blurred behind the glass of every other page. */
S.bg = 'profile';
/* The next picture is loaded before it is shown and fades in over the last one, so the window is never black in between. */
const bgSeen = new Map(); let bgNow = null, bgOld = null, bgWant = null, bgN = 0, bgT = 0;
function bgPics(u) {
  bgWant = u;
  if (u !== bgNow) {
    if (bgNow === null || !u || (bgSeen.get(u) || {}).ok) { if (bgNow !== null) { bgOld = bgNow; bgN++; clearTimeout(bgT); bgT = setTimeout(() => { bgOld = null; render(); }, 420); } bgNow = u; }
    else if (!bgSeen.has(u)) { const i = new Image(), s = { i, ok: false }, done = () => { s.ok = true; if (bgWant === u) render(); }; bgSeen.set(u, s); i.src = u; i.decode().then(done, done); }
  }
  return bgOld != null && bgOld !== bgNow ? [bgOld, bgNow] : [bgNow];
}
function Bg() {
  const pc = S.ob != null ? '' : heroPic(), inner = S.ob == null && S.page !== 'home';
  return `${bgPics(pc).map((u) => `<div data-key="bg-${esc(u)}" class="bg ${u ? '' : 'night'} ${inner ? 'inner' : ''} ${bgOld != null && u === bgNow ? once('bg-' + bgN, 'blurin') : ''}" style="${u ? `background-image:url('${esc(u)}')` : ''}"></div>`).join('')}<div class="bg-grade"></div><div class="bg-dim"></div><div class="bg-vig"></div>`;
}
/* Every profile has a picture of its own, and the picked one's is the background. Each version has its own set, rendered by us from the game's own blocks and mobs; Gold can add its own.
   artShare picks one for each new profile; the player can choose another. */
const SCENES = { cave: 'Cave run', mine: 'Mineshaft', monument: 'Ocean monument', island: 'Island base', forest: 'Forest cave', color: 'Wool street', winter: 'Winter village',
  '1.21.11-0': 'Coral reef', '1.21.11-1': 'Savanna sunset', mayhem: 'Castle charge', copper: 'Copper city', skies: 'Happy ghast ride', spring: 'Cherry valley', garden: 'Pale garden', trials: 'Trial chamber',
  '26.3-0': 'Dappled forest', wild: 'Wolf pack', chaos: 'Sulfur cave', takeover: 'Baby animals', camp: 'Forest camp', badlands: 'Badlands' };
const VSCENES = { '1.8.9': ['mine', 'cave', 'monument', 'island', 'forest'], '1.12.2': ['color', 'winter', 'cave', 'mine', 'monument', 'forest'],
  '1.21.11': ['trials', 'mayhem', '1.21.11-0', '1.21.11-1', 'copper', 'skies', 'spring', 'garden'], '26.3': ['26.3-0', 'wild', 'chaos', 'takeover', 'camp', 'badlands'] };
const scenesOf = (p) => VSCENES[p.ver] || VSCENES[/^1\.([0-9]|1[0-2])(\.|$)/.test(p.ver) ? '1.12.2' : '1.21.11'];
const sceneUrl = (k, sq) => (k.startsWith('up:') ? window.LIVE_UPURL(k.slice(3)) : `a/scene/${k}${sq ? '-s' : ''}.jpg`);
function artOf(p) {
  const all = UIP.art || (UIP.art = {});
  const c = all[p.id] || '', set = scenesOf(p);
  // an own picture shows while there is Gold and the file is there; the choice is kept either way
  if (c.startsWith('up:')) return UPS().some((u) => 'up:' + u.k === c) ? c : set[0];
  return set.includes(c) ? c : set[0];
}
// Pictures used to be handed out and saved by themselves, so a saved one says nothing about what the player wants. Start over once; uploads stay.
if (UIP.artv !== 2) { UIP.artv = 2; UIP.art = Object.fromEntries(Object.entries(UIP.art || {}).filter(([, k]) => String(k).startsWith('up:'))); saveUIP(); }
// p.icon is a small square; the full picture of a screenshot or an upload comes from live.js.
pic = (p, sq) => (p.icon ? (!sq && window.LIVE_PICFULL && window.LIVE_PICFULL(p)) || p.icon : sceneUrl(artOf(p), sq));
/* The first profile of a version gets that version's first picture; each one after it gets the picture used least so far. It is saved, so a profile keeps its picture. */
const artShare = () => {
  const all = Object.assign({}, UIP.art), left = D.profiles.filter((p) => !p.icon && !(String(all[p.id] || '').startsWith('up:') || scenesOf(p).includes(all[p.id])));
  left.forEach((p) => {
    const set = scenesOf(p), used = D.profiles.filter((q) => q.ver === p.ver && !q.icon).map((q) => all[q.id]), n = (k) => used.filter((u) => u === k).length;
    all[p.id] = set.reduce((a, k) => (n(k) < n(a) ? k : a), set[0]);
  });
  if (left.length) { UIP.art = all; saveUIP(); }
};
/* The top bar is the same on every page: four places on the left, you on the right. The name is on Home; elsewhere the lime is enough. */
const wctl = () => `<div class="wctl"><button data-a="wmin" title="Minimize"><svg width="12" height="12" viewBox="0 0 12 12"><path d="M1 6h10" stroke="currentColor" stroke-width="1.2"/></svg></button><button data-a="wmax" title="${S.winMax ? 'Restore' : 'Maximize'}">${S.winMax ? '<svg width="11" height="11" viewBox="0 0 11 11"><rect x=".6" y="2.6" width="7.8" height="7.8" fill="none" stroke="currentColor" stroke-width="1.2"/><path d="M2.6 2.6V.6h7.8v7.8h-2" fill="none" stroke="currentColor" stroke-width="1.2"/></svg>' : '<svg width="11" height="11" viewBox="0 0 11 11"><rect x=".6" y=".6" width="9.8" height="9.8" fill="none" stroke="currentColor" stroke-width="1.2"/></svg>'}</button><button class="x" data-a="wclose" title="Close">${ic('x', 15, 1.6)}</button></div>`;
function Top() {
  const me = ME(), r = me.n && rk9(me), is = (k) => S.page === k;
  const b = (k, n, on) => `<button class="${on ? 'on' : ''}" data-a="go" data-v="${k}" data-tour="nav-${k}" ${on ? 'aria-current="page"' : ''}>${n}</button>`;
  return `<header class="top9">
    <button class="wm9 ${is('home') ? '' : 'short'}" data-a="go" data-v="home" title="Home" aria-label="Sour Client, Home"><img src="${markSrc()}" alt=""><span><b>SOUR</b> CLIENT</span></button>
    <nav class="nav9" aria-label="Launcher">${b('home', 'Home', is('home') || is('gamelog') || is('changelog'))}${b('profiles', 'Profiles', is('profiles'))}${b('discover', 'Discover', is('discover'))}${b('you', 'You', !!YOU9[S.page])}</nav>
    <i class="sp"></i>
    ${S.hasUpdate ? `<button class="upd9" data-a="dlg" data-v="update" title="Update ready">${ic('download', 16)}<span>Update</span></button>` : ''}
    <button class="ibtn" data-a="drawer" data-v="friends" data-tour="friends" title="Friends" aria-label="Friends">${ic('users', 20)}${frAlerts() ? `<span class="dot">${frAlerts() > 9 ? '9+' : frAlerts()}</span>` : ''}</button>
    <button class="ibtn" data-a="menu" data-v="notifs" data-tour="bell" title="Notifications" aria-label="Notifications">${ic('bell', 20)}${window.LIVE_NT && !window.LIVE_NT().unread ? '' : '<span class="dot small"></span>'}</button>
    ${!me.n ? `<button class="acct" data-a="dlg" data-v="signin" data-x="add" data-tour="acct">${head('')}<span class="nm">Sign in</span></button>`
      : `<button class="acct ${S.menu && S.menu.type === 'account' ? 'open' : ''} ${['settings', 'creator'].includes(S.page) ? 'here' : ''}" data-a="menu" data-v="account" data-tour="acct" title="Account and Settings">${head(me.n)}<span class="nm"><span style="color:${esc(r.color)}">${esc(me.n)}</span><small style="color:${r.sub}">${r.label}</small></span>${ic('down', 16)}</button>`}
    ${wctl()}
  </header>`;
}
/* You: what you wear, your screenshots and your playtime, one row of tabs. The three pages keep their own addresses. */
const YOU9 = { cosmetics: 1, screenshots: 1, playtime: 1 };
function YouHead(right = '') {
  const at = S.page === 'cosmetics' ? S.cosTab : S.page;
  return `<div class="phead you9"><h1>You</h1><div class="tabs">${[['wardrobe', 'Wardrobe'], ['skins', 'Skins'], ['cloak', gold() ? 'Cloak' : 'Cloak (Gold)'], ['marks', 'Logo mark'], ['screenshots', 'Screenshots'], ['playtime', 'Playtime']].map(([k, n]) => `<button class="${at === k ? 'on' : ''}" data-a="you9" data-v="${k}" ${at === k ? 'aria-current="page"' : ''}>${n}</button>`).join('')}</div><i class="sp"></i>${right}</div>`;
}
/* The account menu: who you are, your other accounts as faces, then the few places that are not in the bar.
   Pointing at a face shows whose it is where your own name stands; pressing it swaps to that account. */
const rk9 = (a) => rankOf(a.n, window.sour && a.n === ME().n ? gold() : !!a.gold, a.tier), who9 = (a) => { const r = rk9(a); return `<b style="color:${esc(r.color)}">${esc(a.n)}</b><small style="color:${r.sub}">${r.label}</small>`; };
let who9At = null;
['pointerover', 'focusin'].forEach((ev) => win.addEventListener(ev, (e) => { if (!win.querySelector('.am9')) { who9At = null; return; } const b = e.target.closest('[data-who9]'); whoShow9(b ? b.dataset.who9 : ME().n); }));
function Shell() { return `${Top()}<main class="content9 ${S.page === 'home' ? '' : 'sheet9'}">${Page()}</main>${LaunchPop()}`; }

/* The launcher's real widgets on its real grid, on the first screen. UIP.wlow holds the ones the person sent further down.
   What a small window has no room for goes down there too instead of vanishing. */
Object.assign(WG_DEF, { week: [-2, 0], friends: [-1, 0], quick: [-2, 1], shots: [-1, 1], news: [-1, 2], gold: [-2, 2] }); Object.assign(WG_FREE, { week: [-2, 0], friends: [-1, 0], gold: [-2, 1], news: [-1, 2] });
FREE_WSIZE.week = 's'; S.wsize.week = 's';
const PAD9 = () => (W <= 1120 ? 22 : 32), ALL9 = homeWidgets, low9 = () => (homeGold() ? [] : ['news']);   // the news page is right under Home, so only a person who adds the News widget has it
homeWidgets = () => ALL9().filter((k) => !low9().includes(k));
wgGeo = () => { const b = win.querySelector('.bd9'), rw = b && b.clientWidth ? b.clientWidth : W - 2 * PAD9() - 10, rh = H - 64 - 42 - (UIP.hsize === 'small' ? 180 : H <= 760 ? 214 : 250);
  const cols = Math.max(2, Math.floor((rw + WG_GAP) / (WG_MINW + WG_GAP))); return { cols, cw: (rw - (cols - 1) * WG_GAP) / cols, rows: Math.max(1, Math.floor((rh + WG_GAP) / (WG_ROWH + WG_GAP))), rw, rh }; };
/* Widget contents, drawn for a card half the old size: one idea per card, details in the tall and wide sizes. */
const body0 = widgetBody0;
function widgetBody(k, sz) {
  const t = sz === 't', w = sz === 'w', n = t ? 7 : w ? 6 : 3, sk = (width, h = 11) => `<i class="skel b" style="width:${width};height:${h}px"></i>`;
  if (k === 'week' && (D.wait || {}).pt) return `<div class="wk9" aria-busy="true"><div>${sk('96px', 26)}${sk('130px')}</div><div class="ar9">${sk('100%', 64)}</div></div>`;
  if (k === 'friends' && (D.wait || {}).fr) return `<small class="cnt9" aria-busy="true">${sk('64px')}</small><div class="fl9 ${w ? 'two' : ''}">${Array.from({ length: n }, (_, i) => `<div class="r9"><i class="skel hd"></i>${sk([84, 66, 98][i % 3] + 'px')}${sk([120, 150, 104][i % 3] + 'px', 9)}</div>`).join('')}</div>`;
  if (k === 'week') {     const st = `<div class="wst9">${wStats().map(([a, b]) => `<span>${a}<b>${b}</b></span>`).join('')}</div>`;
    return `<div class="wk9"><div><b class="n9">${WK().total}</b><small>${esc(WK().diff)}</small></div>${area9(D.week.map((d) => d[1]), D.week.map((d) => d[0][0]), D.week.map(([, m], i) => [i === 6 ? 'Today' : dayName(6 - i), hm(m)]), 6)}${w ? st : ''}</div>${t ? st + `<div class="fl9">${D.sessions.slice(0, 2).map((s) => `<div class="r9"><b>${esc(s.srv)}</b><small>${s.when}</small><em>${s.len}</em></div>`).join('')}<button class="wsub" data-a="ptall">Recent sessions${ic('right', 13, 2.4)}</button></div>` : ''}`; }
  if (k === 'friends') { const on = D.friends.filter((f) => f.on), l = on.concat(D.friends.filter((f) => !f.on)).slice(0, n);
    return `<small class="cnt9">${on.length ? on.length + ' online' : 'Nobody online'}</small><div class="fl9 ${w ? 'two' : ''}">${l.map((f) => `<div class="r9 ${f.on ? '' : 'off'}"><span class="on-dot ${f.on === 2 ? 'idle' : f.on ? '' : 'off'}">${head(f.n)}</span><b>${esc(f.n)}</b><small>${esc(f.st)}</small>${f.join ? `<button class="lk9" data-a="joinfriend" data-v="${esc(f.n)}">Join</button>` : ''}</div>`).join('') }${l.length < (t ? 7 : 3) ? `<button class="r9 add20" data-a="drawer" data-v="friends"><i>${ic('plus', 13, 2.4)}</i><b>Add a friend</b></button>` : ''}</div>`; }
  if (k === 'quick') { const m = t ? 5 : w ? 4 : 2, ver = prof(S.sel).ver, wl = quickWorlds(S.sel, ver).slice(0, m >> 1);
    return `<div class="fl9 q ${w ? 'two' : ''}">${wl.map((x) => `<div class="r9"><span class="si9">${ic('cube', 15)}</span><b>${esc(x.f)}</b><small>World</small><button class="lk9" data-a="quickworld" data-v="${esc(x.f)}">Play</button></div>`).join('')}${quickServers(ver).slice(0, m - wl.length).map((s) => { const st = qjStatus(s.a), icon = (st && st.icon) || (D.srvIcons || {})[baseHost(s.a)]; return `<div class="r9"><span class="si9" style="color:${s.c}">${icon ? `<img src="${esc(icon)}" alt="">` : esc(s.l)}</span><b>${esc(s.n)}</b><small>${st && st.ok && st.online != null ? qjLine(st) : ''}</small><button class="lk9" data-a="quickjoin" data-v="${esc(s.a)}">Join</button></div>`; }).join('')}</div>`; }
  if (k === 'community') return `<div class="tx9"><b>Sour Client Discord</b><small>Get help, find a party and see new cosmetics.</small></div><button class="lk9 b" data-a="${window.sour ? 'openurl' : 'toast'}" data-v="${window.sour ? 'https://discord.gg/HNhbhrHRtW' : 'Opens the Sour Client Discord'}">Open Discord ${ic('ext', 13)}</button>`;
  if (k === 'gold' && gold()) return `<div class="tx9"><b>${planNow()[1].replace(/\.$/, '')}</b><small>Your cloak, home layout, background and accent colours are unlocked.</small></div><button class="lk9 b" data-a="go" data-v="cosmetics:cloak">Edit custom cloak</button>`;
  return body0(k, sz);
}
function Home() {
  const p = prof(S.sel), all = railProfiles(), list = all.slice(0, 4);
  if (p && !list.some((x) => x.id === p.id)) list[Math.min(3, list.length)] = p;
  const small = UIP.hsize === 'small', acts = `<div class="h9-a s16" style="${small ? 'width' : 'min-width'}:${Math.floor(wgGeo().cw)}px"><div class="gd17"><button class="gb9" data-a="opentab" data-v="${p.id}" data-x="settings" title="Settings for ${esc(p.name)}" aria-label="Settings for ${esc(p.name)}">${ic('gear', 21)}</button>
          ${window.LIVE_GLOG && window.LIVE_GLOG.on() ? `<button class="gb9" data-a="go" data-v="gamelog" title="Game log" aria-label="Game log">${ic('glog', 20)}</button>` : ''}</div>${playBtn8('big')}</div>`;
  return `<div class="home9 scroll" data-sk="home9">
    <section class="hero9 ${small ? 'one21' : ''}"><div class="bh9">${S.editing ? `<div class="wgadd wt17" role="group" aria-label="Widgets">${Object.keys(WDEF).map((k) => { const on = S.widgets.includes(k); return `<button class="${on ? 'on' : ''}" data-a="wtog" data-v="${k}" aria-pressed="${on}">${ic(on ? 'check' : 'plus', 14, 2.4)}${WDEF[k].n}</button>`; }).join('')}</div><i class="sp"></i><button class="btn sm ghost" data-a="wreset">Reset</button><button class="btn sm pri" data-a="wedit">Done</button>`
      : homeGold() ? `<i class="sp"></i><button class="btn sm wpb9" data-a="wedit" title="Edit widgets">Edit</button>` : ''}</div>
      <div class="home bd9 ${S.editing ? 'editing' : ''}" data-tour="board">${WidgetGrid()}</div>
      <div class="h9-r"><div class="h9-t"><h1>${greet()}, ${esc(ME().n || 'player')}</h1>${RUN(p.id) && RUN(p.id) !== 'run' ? `<div class="lstat h8-st" data-run="${p.id}" role="status">${statusHTML(p.id)}</div>` : ''}</div>
        ${small ? '' : acts}</div>
      ${small ? '<div class="row21">' : ''}<div class="shelf9" data-tour="rail" style="--n:${Math.max(1, list.length)}">${list.map((x) => `<button class="sc9 ${S.sel === x.id ? 'on' : ''}" data-key="sc-${x.id}" data-a="pick" data-v="${x.id}" data-ctx="prof" data-id="${x.id}" aria-pressed="${S.sel === x.id}" style="background-image:url(${pic(x)})"><span><b>${esc(x.name)}</b><small>${RUN(x.id) ? (RUN(x.id) === 'run' ? 'Running' : 'Starting') : `${x.ver} ${x.loader}`}</small></span></button>`).join('')}
        <button class="sc9 all" data-a="go" data-v="profiles" title="All profiles" aria-label="All profiles">${ic('grid9', 30)}</button></div>${small ? acts + '</div>' : ''}
      <button class="peek9" data-a="peek9">News${ic('down', 16)}</button>
    </section>
    <section class="news9" aria-label="News">${News()}</section>
  </div>`;
}

/* News: the page under Home. The newest release first, then older ones, the store, versions and the community. The words are the real release notes. */
const nt9 = (t) => esc(t).replace(/\*\*(.+?)\*\*/g, '<b>$1</b>').replace(/`(.+?)`/g, '<code>$1</code>');
const NK9 = [[['feature', 'feat', 'added', 'new'], 'New'], [['change'], 'Changed'], [['improvement', 'perf'], 'Improved'], [['fix'], 'Fixed']], isNew9 = (x) => NK9[0][0].includes(x.type);
const notes9 = () => (window.SOUR_RELEASE_NOTES || []).filter((r) => r && r.version && r.notes && Array.isArray(r.notes.items)).slice(0, 4).map((r) => ({ v: r.version, date: r.notes.date, summary: r.notes.summary || '', items: r.notes.items }));
const nlist9 = (its) => { const known = NK9.flatMap((g) => g[0]); return NK9.map(([k, n], i) => { const l = its.filter((x) => k.includes(x.type) || (i === 1 && !known.includes(x.type))); return l.length ? `<h4>${n}</h4><ul>${l.map((x) => `<li>${nt9(x.text)}</li>`).join('')}</ul>` : ''; }).join(''); };
const URL9 = { store: 'https://sourclient.com/store', discord: 'https://discord.gg/HNhbhrHRtW' };
function News() {
  const [r, ...old] = notes9(), more = r && S.nv === r.v, feat = r ? r.items.filter(isNew9) : [], top = (feat.length ? feat : r ? r.items : []).slice(0, 6), [a, ...rest] = D.storeNew || [], to = `data-a="openurl" data-v="${URL9.store}"`;
  const when = r && r.date && !isNaN(new Date(r.date)) ? new Date(r.date).toLocaleDateString('en-GB', { month: 'long', year: 'numeric' }) : '';
  return `<div class="nw9"><div class="phead"><h1>News</h1><i class="sp"></i><button class="btn sm ghost" data-a="peek9">Back to Home${ic('up', 15)}</button></div><div class="nw9-g scroll" data-sk="news9"><div>
      ${r ? `<article class="nf9"><div class="pic" style="background-image:url(a/scene/1.21.11-1.jpg)"><span><small>${when}</small><h2>Sour Client ${esc(r.v)}</h2><p>${esc(r.summary)}</p></span></div>
        ${more ? `<div class="nl9">${nlist9(r.items)}</div>` : `<div class="nt9">${top.map((x) => `<p>${nt9(x.text)}</p>`).join('')}</div>`}${r.items.length > top.length ? `<button class="btn sm" data-a="nv9" data-v="${esc(r.v)}" aria-expanded="${more}">${more ? 'Show less' : `Show all ${r.items.length} changes`}</button>` : ''}</article>` : ''}
      ${old.length ? `<h3>Earlier releases</h3>${old.map((o) => `<div class="no9 ${S.nv === o.v ? 'open' : ''}"><button data-a="nv9" data-v="${esc(o.v)}" aria-expanded="${S.nv === o.v}"><b>${esc(o.v)}</b><span>${esc(o.summary)}</span>${ic('down', 16)}</button>${S.nv === o.v ? `<div class="nl9">${nlist9(o.items)}</div>` : ''}</div>`).join('')}<button class="btn sm ghost" data-a="go" data-v="changelog">All releases</button>` : ''}</div>
    <aside><div class="nh16"><h3>New in the store</h3><button class="lk9" ${to}>View all</button></div>${a ? `<div class="ns16"><button class="b" ${to}><span>${im(a.face)}</span><b>${esc(a.name)}</b><small>${esc(a.kind)}</small></button>${rest.map((x) => `<button ${to} title="${esc(x.name)}">${im(x.face)}</button>`).join('')}</div>` : ''}
      <h3>Play another version</h3>${[['1.8.9', 'a/scene/mine.jpg', 'Forge'], ['1.21.11', 'a/scene/trials.jpg', 'Fabric'], ['26.3', 'a/scene/26.3-0.jpg', 'Fabric']].filter(([v]) => v !== '26.3' || !window.sour || (D.fabricVers || []).includes(v)).map(([v, s, l]) => `<button class="nv9" data-a="newver9" data-v="${v}" title="Make a ${v} profile"><i style="background-image:url(${s})"></i><span><b>${v}</b><small>${l}</small></span>${ic('plus', 16, 2.2)}</button>`).join('')}
      <h3>Community</h3><p>Get help, find a party and see new cosmetics.</p><button class="btn sm" data-a="openurl" data-v="${URL9.discord}">Open Discord ${ic('ext', 13)}</button></aside></div></div>`;
}
IC.up = IC.up || '<path d="m6 15 6-6 6 6"/>';

/* Profiles: the list on the left, the picked one on the right with its mods, packs and settings. Nothing opens on top of anything else.
   Picking here is the same pick as on Home, and the tab you are on stays while you go through the list. */
function profCard(p) {
  const pin = pinned(p.id), acts = `<button class="pinb ${pin ? 'on' : ''}" data-a="pin" data-v="${p.id}" title="${pin ? 'Unpin' : 'Pin to Home'}" aria-label="${pin ? 'Unpin' : 'Pin to Home'} ${esc(p.name)}">${ic('pin', 15, 2)}</button><button class="more" data-a="ctxbtn" data-v="${p.id}" title="More" aria-label="More for ${esc(p.name)}">${ic('dots', 18)}</button>`;
  const at = `role="button" tabindex="0" data-a="pick" data-v="${p.id}" data-ctx="prof" data-id="${p.id}" aria-pressed="${S.sel === p.id}"`, on = S.sel === p.id ? 'sel' : '', st = RUN(p.id) ? (RUN(p.id) === 'run' ? 'Running' : 'Starting') : `${p.ver} ${p.loader}`;
  if (UIP.pv === 'list') return `<div data-flip="prof-${p.id}" class="pr9 ${on}" ${at}>${im(pic(p, 1))}<span class="n"><b>${esc(p.name)}</b><small>${st}</small></span><span class="a">${acts}</span></div>`;
  return `<div data-flip="prof-${p.id}" class="pc9 ${on}" ${at}><div class="pic" style="background-image:url(${pic(p)})">${acts}</div><b>${esc(p.name)}</b><small>${st}</small></div>`;
}
function Profiles() {
  S.detail = S.sel;
  const q = S.profQ.toLowerCase(), pf = S.pf9 || 'all', vers = [...new Set(PR().map((p) => p.ver))].sort((a, b) => verKey(b).localeCompare(verKey(a))), list = profSorted(PR().filter((p) => pf === 'all' || (pf === 'pin' ? pinned(p.id) : p.ver === pf)).filter((p) => !q || p.name.toLowerCase().includes(q))), cls = UIP.pv === 'list' ? 'pl9' : 'pg9 ' + UIP.pv;
  const sec = (k, t, a) => (a.length ? `<h3 class="ph9" data-flip="psec-${esc(k)}">${esc(t)}</h3><div class="${cls}">${a.map(profCard).join('')}</div>` : ''), pins = list.filter((p) => pinned(p.id)), rest = list.filter((p) => !pinned(p.id));
  let body;
  if (UIP.pg === 'none') body = sec('all', pins.length ? 'Other profiles' : 'All profiles', rest);
  else { const of = (p) => (UIP.pg === 'version' ? p.ver : p.loader) || 'Other', keys = [...new Set(rest.map(of))].sort((a, b) => (UIP.pg === 'version' ? verKey(b).localeCompare(verKey(a)) : a.localeCompare(b))); body = keys.map((k) => sec('g-' + k, (UIP.pg === 'version' ? 'Minecraft ' : '') + k, rest.filter((p) => of(p) === k))).join(''); }
  return `<div data-key="pg-profiles" class="page ${once('pg-profiles', 'enter')}"><div class="pf9">
    <section class="pf9-l"><div class="phead"><h1>Profiles</h1><i class="sp"></i><button class="btn sm" data-a="dlg" data-v="import">Import</button><button class="btn sm pri" data-a="dlg" data-v="newProfile">${ic('plus', 15, 2.4)}New</button></div>
      <div class="tb9"><div class="search">${ic('search', 16)}<input id="profq" class="field" data-in="profQ" placeholder="Search profiles" value="${esc(S.profQ)}"></div><button class="btn sq9 ${S.menu && S.menu.type === 'proflay' ? 'on' : ''}" data-a="menu" data-v="proflay" title="View options" aria-label="View options">${ic('sliders', 17)}</button></div>
      <div class="ch9" role="group" aria-label="Show">${[['all', 'All'], ['pin', 'Pinned'], ...vers.map((v) => [v, v])].map(([v, n]) => `<button class="${pf === v ? 'on' : ''}" data-a="pf9" data-v="${v}" aria-pressed="${pf === v}">${n}</button>`).join('')}</div>
      <div class="scroll" data-sk="profiles">${sec('pin', 'Pinned to Home', pins)}${body}${list.length ? '' : `<p class="pnone">${q ? `No profiles match “${esc(S.profQ)}”.` : 'No pinned profiles'}</p>`}</div></section>${Detail()}</div></div>`;
}
/* Mods: pick the profile once at the top, then every Add goes there. One line per mod so more fit, and no made-up banners. */
const discMulti9 = () => (S.discPs || []).length > 1;
IC.fileplus = '<path d="M13.5 3.5H7A1.5 1.5 0 0 0 5.5 5v14A1.5 1.5 0 0 0 7 20.5h10a1.5 1.5 0 0 0 1.5-1.5V8.500z"/><path d="M13.500 3.500v5h5M12 11.500v5.500M9.250 14.250h5.500"/>';
/* In a list the button is one icon: arrow = get it, tick = you have it (a bin under the pointer), ring = on its way. */
/* A pack: the same button. A tick has no Remove, because the packs folder is often shared with other profiles. */
function packBtn(m, big) {
  const st = S.inst[m.n], ids = discFits(m), left = ids.filter((id) => !(m.have || []).includes(id)), sq = big ? '' : 'ic9', to = left.length === 1 ? prof(left[0]).name : left.length + ' profiles';
  if (st === 'busy') return `<span class="btn ${sq}" role="status" aria-label="Adding ${esc(m.n)}"><span class="spin"></span>${big ? 'Adding' : ''}</span>`;
  if (st === 'done' || !left.length) return big ? `<span class="pill z">${ic('check', 12, 2.6)}Added</span>` : `<span class="btn ic9 instrm" title="Added" role="img" aria-label="${esc(m.n)} is added">${ic('check', 17, 2.4)}</span>`;
  if (m.nodl) return `<button class="btn ${sq}" data-a="modpage" data-v="${esc(m.n)}" title="Download on CurseForge" aria-label="Download ${esc(m.n)} on CurseForge">${ic('ext', big ? 14 : 18)}${big ? 'Download on CurseForge' : ''}</button>`;
  if (st === 'err') return `<button class="btn ${sq} danger" data-a="modadd" data-v="${esc(m.n)}" title="Try again" aria-label="Try adding ${esc(m.n)} again">${ic('reset', big ? 14 : 18)}${big ? 'Try again' : ''}</button>`;
  return `<button class="btn pri ${sq}" data-a="modadd" data-v="${esc(m.n)}" title="Add to ${esc(to)}" aria-label="Add ${esc(m.n)} to ${esc(to)}">${ic('download', big ? 14 : 18)}${big ? 'Add to ' + esc(to) : ''}</button>`;
}
function addBtn(p, m, big) {
  if (mbPack()) return packBtn(m, big);
  const st = S.inst[m.n], ids = discFits(m), have = ids.filter((id) => isInst(prof(id), m.n)), inst = ids.length > 0 && have.length === ids.length, left = ids.filter((id) => !have.includes(id));
  if (big || st === 'wait' || st === 'err' || (m.nodl && mbF().src === 'cf' && !inst && st !== 'done')) return addBtn0(p, m, big);
  if (inst || (st === 'done' && !have.length)) return `<button class="btn ic9 instrm" data-a="discrm" data-v="${esc(m.n)}" title="Added. Click to remove" aria-label="Remove ${esc(m.n)}"><span class="ir-a">${ic('check', 17, 2.4)}</span><span class="ir-b">${ic('trash', 16)}</span></button>`;
  if (st && st !== 'done') return `<span class="btn ic9" role="status" aria-label="Adding ${esc(m.n)}"><span class="spin"></span></span>`;
  const to = left.length === 1 ? prof(left[0]).name : left.length + ' profiles';
  return `<button class="btn pri ic9" data-a="modadd" data-v="${esc(m.n)}" title="Add to ${esc(to)}" aria-label="Add ${esc(m.n)} to ${esc(to)}">${ic('download', 18)}</button>`;
}
function ModBrowse(p, disc) {
  const pk = mbPack(), what = pk ? 'resource pack' : 'mod', f = mbF(), all = MODS[mbKey(p)] || [], list = mbBusy() ? [] : modsFilter(p), tk = disc ? discTicked() : [p.id], pick = S.modPick && all.find((m) => m.n === S.modPick);
  const cats0 = [...new Set(all.flatMap((m) => m.cats))].sort(), cats = window.LIVE_MBCATS ? window.LIVE_MBCATS(cats0) : cats0, tot = window.sour && (pk || !f.hideInst) ? S.mbTotal : null, found = tot != null ? tot : list.length, srcName = f.src === 'cf' ? 'CurseForge' : f.src === 'all' ? 'Modrinth and CurseForge' : 'Modrinth';
  const kinds = [...new Set(tk.map((id) => prof(id).ver + (pk ? '' : ' ' + prof(id).loader)))], hid = mbBusy() ? 0 : all.length - list.length, hideN = (pk ? [] : ['hideBund', 'hideClash', 'hideNodl', 'hideSrv', 'hideInst']).filter((k) => f[k]).length;
  const seg = (k, o) => `<div class="seg">${o.map(([v, n]) => `<button class="${f[k] === v ? 'on' : ''}" data-a="mbset" data-v="${k}" data-x="${v}">${n}</button>`).join('')}</div>`;
  const tgl = (k, l) => `<button class="kv8" data-a="mbflip" data-v="${k}" role="switch" aria-checked="${!!f[k]}"><span>${l}</span><span class="tog ${f[k] ? 'on' : ''}"></span></button>`;
  const pop = S.flt8 ? `<div class="flt8 ${once('flt8', 'in')}" data-flt8><h3>Sort by</h3><select class="sel-in" data-sort9 aria-label="Sort by">${[['rel', 'Best match'], ['dl', 'Most downloads'], ['fol', 'Most followers'], ['upd', 'Recently updated'], ['az', 'Name']].map(([v, n]) => `<option value="${v}" ${f.sort === v ? 'selected' : ''}>${n}</option>`).join('')}</select>${pk || f.src === 'cf' ? '' : `<h3>Environment</h3>${seg('env', [['any', 'Any'], ['client', 'Client'], ['server', 'Client and server']])}`}
      ${pk ? '' : '<h3>Hide</h3>' + tgl('hideBund', 'Included with Sour Client') + tgl('hideClash', 'May conflict with Sour Client') + tgl('hideNodl', 'CurseForge website downloads') + tgl('hideSrv', 'Server-only') + tgl('hideInst', 'Already installed')}<button class="btn sm ghost" data-a="mbreset">Clear filters</button></div>` : '';
  const many = tk.length > 1, target = !disc ? '' : `<button class="to9" data-a="menu" data-v="discprof" title="Profiles that new ${what}s are installed to">${im(pic(p, 1))}<span><small>Install to</small><b>${many ? tk.length + ' profiles' : esc(p.name)}</b></span>${ic('down', 16)}</button>`;
  const row = (m) => { const r = pk ? null : pmods(p).find((x) => x.n === m.n), fits = discFits(m), bund = !pk && fits.every((id) => isBund(prof(id), m.n)), have = r || S.inst[m.n] === 'done';
    const note = S.inst[m.n] === 'err' ? `<em class="bad">The download didn’t finish</em>` : pk ? '' : m.clash || (m.optim && !bund) ? `<em class="warn">${esc(m.clash || OPTIM_WARN)}</em>` : have && r && hasUpd(r) && !many ? `<em>Update ready in the profile: ${esc(r.upd || latest(m).v)}</em>` : '';
    return `<div data-key="mc-${esc(m.n)}" class="mr9 ${S.modPick === m.n ? 'on' : ''}" role="button" tabindex="0" data-a="modpick" data-v="${esc(m.n)}">${modIco(m, 52)}<span class="t"><b>${esc(m.n)}</b><small>by ${esc(m.a)}, ${m.dl} downloads${many && fits.length < tk.length ? `, fits ${fits.length} of ${tk.length}` : ''}</small><span>${esc(m.d)}</span>${note}</span>${bund ? '<small class="inc">Included</small>' : addBtn(p, m)}</div>`; };
  return `<div data-key="browse-${disc ? 'disc' : p.id}" class="browse b9 ${S.browseOut ? 'slideout' : disc ? '' : once('browse-' + p.id, 'slidein')}">
    <div class="phead mh9 ${disc ? '' : 'in'}">${disc ? '<h1>Discover</h1>' : `<button class="back" data-a="browseclose">${ic('left', 16, 2.2)}<span class="el">${esc(p.name)}</span></button>`}<div class="search">${ic('search', 17)}<input id="modq" class="field" data-in="modQ" placeholder="Search ${srcName}" value="${esc(S.modQ)}"></div><i class="sp"></i>
      <div class="fw8"><button class="btn ${S.flt8 ? 'on' : ''}" data-a="flt8" aria-expanded="${!!S.flt8}">${ic('sliders', 16)}Filter</button>${pop}</div><button class="btn sq9" data-a="${pk ? 'packadd' : 'modfiles'}" title="Add a ${what} from this ${PCW}" aria-label="Add a ${what} from this ${PCW}">${ic('fileplus', 19)}</button>${target}</div>
    <div class="b9-b ${pick ? 'has-pick' : ''}"><div class="sd9"><nav class="side9 scroll" data-sk="bside" aria-label="Categories"><button class="${f.cat === 'all' ? 'on' : ''}" data-a="mbset" data-v="cat" data-x="all">All ${what}s</button>${cats.map((c) => `<button class="${f.cat === c ? 'on' : ''}" data-a="mbset" data-v="cat" data-x="${c}">${c}</button>`).join('')}</nav>
        <div class="side9 src9" role="group" aria-label="What to browse"><h3>Browse</h3>${[['mod', 'puzzle', 'Mods'], ['pack', 'image', 'Resource packs']].map(([k, i, n]) => `<button class="${(pk ? 'pack' : 'mod') === k ? 'on' : ''}" data-a="mbkind" data-v="${k}" aria-pressed="${(pk ? 'pack' : 'mod') === k}"><i>${ic(i, 17)}</i><span>${n}</span></button>`).join('')}</div>
        ${pk ? '' : `<div class="side9 src9" role="group" aria-label="Where ${what}s come from"><h3>Source</h3>${[['all', 'All sources'], ['mr', 'Modrinth'], ['cf', 'CurseForge']].map(([k, n]) => `<button class="${f.src === k ? 'on' : ''}" data-a="mbset" data-v="src" data-x="${k}" aria-pressed="${f.src === k}"><i>${k === 'all' ? ic('layers', 17) : srcMark(k, 17)}</i><span>${n}</span>${k === 'cf' && cfOut() ? '<small>Not answering</small>' : ''}</button>`).join('')}</div>`}</div>
      <section class="bres"><p class="b8-n">${S.mbNet === 'loading' ? 'Searching ' + srcName : S.mbNet === 'offline' ? 'Offline' : `${found.toLocaleString()} ${found === 1 ? what : what + 's'}${f.cat !== 'all' ? ' in ' + f.cat : ''} for ${kinds.map(esc).join(' and ')}`}${hid > 0 && hideN ? `, ${hid} hidden by filters <button class="lk9" data-a="mbshow">Show</button>` : ''}</p>
        ${cfOut() ? mbCfDown() : ''}<div class="scroll" data-sk="bres"><div class="ml9 ${once('ml-' + (mbBusy() ? 'wait' : f.cat + f.src + (S.mbSeq || 0)), 'ob-anim')}" data-key="ml-${mbBusy() ? 'wait' : 'rows'}">${list.map(row).join('') || (mbBusy() ? mbState(S.mbNet, srcName) : '') || (hid > 0 && hideN ? `<div class="bempty"><b>Results hidden</b><span>${hid === 1 ? `1 ${what} matches, but your filters hide it.` : `${hid} ${what}s match, but your filters hide them.`}</span><button class="btn sm" data-a="mbshow">Show hidden ${what}s</button></div>` : `<div class="bempty"><b>Nothing found</b><span>Change your search or clear the filters.</span><button class="btn sm" data-a="mbreset">Clear filters</button></div>`)}</div>
          ${!mbBusy() && window.sour && S.mbTotal != null && all.length < S.mbTotal ? `<div class="bmore"><button class="btn sm" data-a="mbmore">${S.mbMore ? 'Loading' : 'Load more'}</button></div>` : ''}</div></section>
      ${pick ? ModPick(p, pick) : ''}</div></div>`;
}

/* Wardrobe: one list says what you can wear and what you have on. Items in the middle, you on the right. */
function Wardrobe() {
  if (S.cosState !== 'ok') return lockerEmpty();
  const cats = D.types, items = catItems(), lit = S.cosQ.trim() ? 'all' : S.cosCat;
  const card = (i) => { const worn = S.worn[i.type] === i.id, r3 = window.CARD_PIC && window.CARD_PIC(i.id); return `<button class="citem ${worn ? 'worn' : ''} ${S.focus === i.id ? 'focus' : ''}" data-a="try9" data-v="${i.id}" aria-pressed="${S.focus === i.id}">${!r3 && window.CARD_WAIT && window.CARD_WAIT(i.id) ? `<span class="m t-${i.type} pend"></span>` : `<span class="m ${i.type === 'cloak' && !r3 ? 'cape' : 't-' + i.type}">${im(thumb(i.id), r3 ? 'r3' : '', i.anim && !r3 ? `data-anim="${esc(i.anim)}"` : '')}</span>`}<span class="nm">${esc(i.name)}</span><small>${worn ? 'Equipped' : D.gold.includes(i.id) ? '<i>Sour Gold</i>' : i.kind === 'own' ? 'Custom' : ''}</small></button>`; };
  const grid = D.cosWait ? skCards(12) : !S.cosQ.trim() ? cats.map((c) => { const its = items.filter((i) => i.type === c.k); return its.length ? `<div class="cgroup" data-cg="${c.k}">${c.name}</div>${its.map(card).join('')}` : ''; }).join('') : items.map(card).join('') || `<p class="pnone">${S.cosQ.trim() ? `No cosmetics match “${esc(S.cosQ.trim())}”.` : 'You don’t own any of these yet.'}</p>`;
  return `<div class="wr9"><div class="sd9"><nav class="side9 worn scroll" data-sk="wside" aria-label="Categories">${[{ k: 'all', name: 'All' }, ...cats.filter((c) => D.cosWait || IT.some((i) => i.type === c.k))].map((c) => `<button class="${lit === c.k ? 'on' : ''}" ${lit === c.k ? 'aria-current="true"' : ''} data-a="cat" data-v="${c.k}">${ic(c.k === 'all' ? 'grid' : 'c-' + c.k, 18)}<span>${c.name}</span></button>`).join('')}</nav>${Equipped()}</div>
    <section class="clist"><div class="tb9"><div class="search">${ic('search', 16)}<input id="cosq" class="field" data-in="cosQ" placeholder="Search your cosmetics" value="${esc(S.cosQ)}"></div></div><div class="scroll" data-sk="cos"><div class="cgrid">${grid}</div></div></section>
    ${Editor()}</div>`;
}
/* As in game: picking a kind scrolls to it and keeps it lit until you scroll yourself; then the kind the list is on is lit.
   Over the last screenful the line moves down, so the last kinds get their turn too. */
const cosList = () => win.querySelector('.wr9 [data-sk="cos"]');
function catJump(k) {
  S.cosCat = S.cosHold = k;
  requestAnimationFrame(() => { const sc = cosList(), h = sc && sc.querySelector(`[data-cg="${k}"]`); if (!sc || !(h || k === 'all')) return;
    const to = !h || sc.querySelector('[data-cg]') === h ? 0 : sc.scrollTop + h.getBoundingClientRect().top - sc.getBoundingClientRect().top;
    sc.scrollTo({ top: to, behavior: document.querySelector('.no-motion') || matchMedia('(prefers-reduced-motion:reduce)').matches ? 'auto' : 'smooth' }); });
}
function catSpy(sc) {
  if (S.cosHold || S.cosQ.trim()) return;
  const heads = [...sc.querySelectorAll('[data-cg]')]; if (!heads.length) return;
  const top = sc.getBoundingClientRect().top, max = sc.scrollHeight - sc.clientHeight, ramp = Math.max(1, Math.min(sc.clientHeight, max)), line = top + 12 + (max > 0 ? sc.clientHeight * Math.max(0, 1 - (max - sc.scrollTop) / ramp) : 0);
  let at = 'all'; if (sc.scrollTop >= 1) heads.forEach((h) => { if (h.getBoundingClientRect().top <= line) at = h.dataset.cg; });
  if (at === S.cosCat) return;
  S.cosCat = at;
  const side = win.querySelector('.wr9 .side9.worn');
  if (side) side.querySelectorAll('button').forEach((b) => { const on = b.dataset.v === S.cosCat; b.classList.toggle('on', on); if (on) { b.setAttribute('aria-current', 'true'); b.scrollIntoView({ block: 'nearest' }); } else b.removeAttribute('aria-current'); });
}
['wheel', 'touchmove', 'pointerdown', 'keydown'].forEach((ev) => win.addEventListener(ev, (e) => { const sc = cosList(); if (sc && sc.contains(e.target)) S.cosHold = null; }, { passive: true, capture: true }));
const skCards = (n) => `<div class="citem skc" aria-hidden="true"><span class="m skel"></span><i class="skel b"></i></div>`.repeat(n);
/* Bottom left, like Source on the Mods page: every item you have on. Pressing one shows it, the cross takes it off. */
function Equipped() {
  const l = D.types.map((c) => (BY[S.worn[c.k]] ? { a: 'eq9', v: S.worn[c.k], n: BY[S.worn[c.k]].name, pic: c.k === 'cloak' ? BY[S.worn[c.k]].face || thumb(S.worn[c.k]) : thumb(S.worn[c.k]), off: 'unwear', k: c.k } : null)).filter(Boolean);
  return `<div class="side9 eq9" role="group" aria-label="Equipped"><h3>Equipped</h3><div class="scroll" data-sk="eq9">${D.cosWait ? '<div class="skq" aria-hidden="true"><i class="skel"></i><i class="skel b"></i></div>'.repeat(3) : l.map((x) => `<div class="${S.focus === x.v ? 'on' : ''}"><button data-a="${x.a}" data-v="${esc(x.v)}"><i class="${x.k === 'cloak' ? 'cape' : ''}">${im(x.pic)}</i><span>${esc(x.n)}</span></button><button class="x" data-a="${x.off}" data-v="${esc(x.v)}" title="Unequip" aria-label="Unequip ${esc(x.n)}">${ic('x', 14)}</button></div>`).join('') || '<p>Nothing equipped</p>'}</div></div>`;
}
function Editor() {
  const f = !D.cosWait && S.focus && BY[S.focus] ? BY[S.focus] : null, o = f ? opts(f.id) : null, worn = f && S.worn[f.type] === f.id && !(window.LIVE_GOLDDIFF && window.LIVE_GOLDDIFF(f)), inc = f && D.incompat[f.id], own = f && f.kind === 'own', busy = own && S.ccCheck === 'checking';
  return `<section class="editor ed9">${window.LIVE_3D && window.LIVE_3D() ? '<div class="stage8 stage3d" id="wstage3d"></div>' : f ? `<div class="stage8 flat9">${im(thumb(f.id))}</div>` : ''}
    <div class="seg v3views">${[['front', 'Front'], ['back', 'Back'], ['whole', 'Side']].map(([k, l]) => `<button class="${S.v3view === k ? 'on' : ''}" data-a="v3view" data-v="${k}">${l}</button>`).join('')}</div>
    ${own && worn ? Verdict() : ''}${f && window.LIVE_GOLDPICK ? window.LIVE_GOLDPICK(f) : ''}${f ? `<div class="fb9"><span class="t"><b>${esc(f.name)}</b><small>${inc ? `Can’t be worn with ${esc(inc)}` : TY[f.type].slot}</small></span>${window.LIVE_NOFIT && window.LIVE_NOFIT(f) ? '' : `<button class="btn ${S.gear ? 'on' : ''}" data-a="gear" aria-expanded="${!!S.gear}">Adjust</button>`}${own ? `<button class="btn" data-a="costab" data-v="cloak">Adjust</button>` : ''}${worn ? `<button class="btn eqb" data-a="unwear" data-v="${f.id}" ${busy ? 'disabled' : ''}>Unequip</button>` : `<button class="btn pri eqb" data-a="wear" data-v="${f.id}">Save</button>`}</div>` : ''}
    ${f && S.gear ? Gear(f, o) : ''}</section>`;
}

const discgo9 = ACT.discgo, wreset9 = ACT.wreset, go9 = ACT.go, open9 = ACT.open, browse9 = ACT.browse, dodiscard9 = ACT.dodiscard, dosave9 = ACT.dosave;
// Unsaved settings: picking another profile asks first, like leaving the page does.
const leave9 = (f) => { const t = S.dialog.then; if (!/^pick:/.test(t)) return f(); S.dirty = false; closeDlg(() => { ACT.pick(t.slice(5)); }); return false; };
Object.assign(ACT, {
  // Opening a profile also picks it, so Play always starts the profile you are looking at.
  open: (v) => { S.sel = v; S.mbKind = 'mod'; return open9(v); },
  opentab: (v, el) => { S.sel = v; open9(v); S.dTab = el.dataset.x; },
  newver9: (v) => openDlg('newProfile', { v }),
  nv9: (v) => { S.nv = S.nv === v ? null : v; },
  browse: (v, el) => { if (S.page !== 'profiles') return browse9(v, el); S.mbKind = 'mod'; ACT.go('discover'); if (S.page === 'discover') S.modPick = v || null; },
  browsepacks: () => { S.mbKind = 'pack'; S.mb.cat = 'all'; ACT.go('discover'); },
  mbkind: (v) => { S.mbKind = v; S.mb.cat = 'all'; S.modPick = null; S.inst = {}; },
  dodiscard: () => leave9(dodiscard9),
  dosave: () => leave9(dosave9),
  ctxbtn: (v, el) => { const r = rel(el); openMenu('prof', r.x + r.w - 240, r.y + r.h + 6, { id: v, fy: r.y - 6 }); },
  pf9: (v) => { S.pf9 = v; },
  wreset: () => { wreset9(); S.wsize.week = 's'; S.widgets = S.widgets.filter((k) => k !== 'news'); },
  warrange: () => { S.editing = true; },
  go: (v, el) => { if (v === 'you') v = S.you || 'cosmetics'; const k = go9(v, el); if (YOU9[S.page]) S.you = S.page; return k; },
  you9: (v) => { if (v === 'screenshots' || v === 'playtime') return ACT.go(v); if (S.page !== 'cosmetics') ACT.go('cosmetics'); return ACT.costab(v); },
  setart: (v, el) => { const p = prof(v); p.icon = null; UIP.art = Object.assign({}, UIP.art, { [v]: el.dataset.x }); saveUIP(); },
  discgo: () => { if ((S.discSel || []).length) S.sel = S.discSel[0]; return discgo9(); },
  peek9: () => { const s = win.querySelector('.home9'); s.scrollTo({ top: s.scrollTop > 80 ? 0 : s.clientHeight, behavior: document.body.classList.contains('no-motion') ? 'auto' : 'smooth' }); return false; },
});
win.addEventListener('change', (e) => { const t = e.target; if (t.matches('[data-sort9]')) { ACT.mbset('sort', { dataset: { x: t.value } }); render(); } if (t.matches('[data-upd9]')) { if (t.value === 'same') ACT.modautoclr(); else ACT.modautop(t.value); render(); } });

/* One picked profile for the whole launcher: Mods adds to it, Play starts it, and changing it in either place changes both. */
discProf = () => { S.discP = S.sel; return prof(S.sel); };
const pick9 = ACT.pick, discto9 = ACT.discto;
ACT.pick = (v) => { if (S.page === 'profiles' && S.dirty && v !== S.sel) { openDlg('unsaved', { then: 'pick:' + v }); return; } const k = pick9(v); if (S.page === 'discover') ACT.discto(v); return k; };
ACT.discto = (v) => { S.sel = v; if (discMulti9()) S.discP = null; return discto9(v); };
/* The widget grid is measured from the page, so draw it again if the page turned out another width. */
let w9 = 0; const after9 = HOOK.afterRender; HOOK.afterRender = () => { after9(); const b = win.querySelector('.bd9'); if (b && b.clientWidth !== w9) { w9 = b.clientWidth; requestAnimationFrame(render); } };


/* ---- Tooltips: one card for data-tip and for every plain title. It waits a moment, then moves between neighbours without waiting again. */
let tipAt = null, tipT = 0, tipOff = 0;
/* A name that ends in "..." shows in full when its card or button is hovered. */
const CUTBOX = '.sc9,.pr9,.pc9,.play,.to16,.to9,.lpop,.nm9,.back,.glrow,.glph,.menu .mi,.menu .row';
const cutName = (el) => { if (!el.matches(CUTBOX)) return ''; const c = [...el.querySelectorAll('b,small,.el')].find((x) => x.scrollWidth > x.clientWidth + 1 && getComputedStyle(x).textOverflow === 'ellipsis'); return c ? c.textContent.trim() : ''; };
function showTip(el) {
  let box = win.querySelector('.tipbox');
  if (!el || !el.isConnected) { if (box) { box.remove(); tipOff = Date.now(); } return; }
  const cut = cutName(el), [a, b] = cut ? [cut, el.dataset.tt] : (el.dataset.tip || el.dataset.tt || '').split('|'); if (!a) return;
  if (!box) { box = document.createElement('div'); box.className = 'tipbox'; box.setAttribute('data-inj', ''); box.setAttribute('role', 'tooltip'); win.appendChild(box); }
  const n = (t, s) => { const e = document.createElement(t); e.textContent = s; return e; };   // text only, never HTML: a tip can hold a mod's or a player's name
  box.replaceChildren(n('b', a)); if (b) box.appendChild(n('span', b)); box.classList.toggle('one', !b);
  const r = rel(el), w = box.offsetWidth, h = box.offsetHeight, up = r.y - h - 8 >= 8;
  box.style.left = Math.max(8, Math.min(W - w - 8, r.x + r.w / 2 - w / 2)) + 'px'; box.style.top = (up ? r.y - h - 8 : r.y + r.h + 8) + 'px';
}
const tipGo = (t) => { if (t === tipAt) return; tipAt = t; clearTimeout(tipT); const open = win.querySelector('.tipbox') || Date.now() - tipOff < 250; showTip(null); if (t) tipT = setTimeout(() => showTip(t), open || t.closest('.heat,.wdays,.bars') ? 0 : 380); };
const tipSay = (t) => t && (t.dataset.tip || t.textContent.trim() !== t.dataset.tt) ? t : null;
win.addEventListener('mouseover', (e) => { const c = e.target.closest('[data-tip],[data-tt],' + CUTBOX); tipGo(c && cutName(c) ? c : tipSay(e.target.closest('[data-tip],[data-tt]'))); });
win.addEventListener('mouseleave', () => tipGo(null));
['mousedown', 'wheel', 'keydown'].forEach((ev) => win.addEventListener(ev, () => { clearTimeout(tipT); showTip(null); }, { passive: true, capture: true }));
/* Every scrolling area fades at the edge that has more behind it. The scroll bar's own strip stays solid (look.css). */
const fadeOf = (e) => { const m = e.scrollHeight - e.clientHeight; e.classList.toggle('sft', m > 2 && e.scrollTop > 2); e.classList.toggle('sfb', m > 2 && e.scrollTop < m - 2); };
win.addEventListener('scroll', (e) => { if (e.target.dataset && e.target.dataset.sk === 'cos') catSpy(e.target); if (e.target.matches && e.target.matches('.scroll:not(.home9)')) fadeOf(e.target); }, { passive: true, capture: true });
const after16 = HOOK.afterRender; HOOK.afterRender = () => { after16(); win.querySelectorAll('.scroll:not(.home9)').forEach(fadeOf);
  win.querySelectorAll('[title]').forEach((e) => { const t = e.getAttribute('title'); e.dataset.tt = t; e.removeAttribute('title'); if (!e.textContent.trim() && !e.hasAttribute('aria-label')) e.setAttribute('aria-label', t); });
  if (tipAt && !tipAt.isConnected) { tipAt = null; clearTimeout(tipT); showTip(null); } };

/* ---- Every search box gets a cross that empties it (hidden while it is empty, look.css). */
const after17 = HOOK.afterRender; HOOK.afterRender = () => { after17(); win.querySelectorAll('.search > .field').forEach((f) => { if (f.parentNode.querySelector('.sx')) return;
  const b = document.createElement('button'); b.type = 'button'; b.className = 'sx'; b.setAttribute('data-inj', ''); b.setAttribute('aria-label', 'Clear search'); b.dataset.tt = 'Clear'; b.innerHTML = ic('x', 14, 2.2); f.parentNode.appendChild(b); }); };
win.addEventListener('keydown', (e) => { if (e.key === 'Enter' && e.target.id === 'skincopy') { ACT.skincopy(); render(); } });
win.addEventListener('click', (e) => { const b = e.target.closest('.search > .sx'); if (!b) return; e.stopPropagation(); const f = b.parentNode.querySelector('.field'); f.value = ''; f.dispatchEvent(new Event('input', { bubbles: true })); f.focus(); }, true);

/* ---- Playtime line. Only the latest value is written on it; pointing glides along the line (see Glide). o.card: the large version. */
function area9(v, l, t, on, o = {}) {
  const f = o.fmt || hm, n = v.length, mx = Math.max(1, ...v), X = v.map((_, i) => ((i + .5) / n) * 100), Y = v.map((m) => 92 - (m / mx) * 80), h = 100 / n;
  const d = Y.slice(1).map((y, i) => (y - Y[i]) / h), m = Y.map((_, i) => (i === 0 ? d[0] || 0 : i === n - 1 ? d[n - 2] || 0 : d[i - 1] * d[i] <= 0 ? 0 : 2 * d[i - 1] * d[i] / (d[i - 1] + d[i])));
  const c = X.slice(1).map((x, i) => `C${X[i] + h / 3} ${Y[i] + m[i] * h / 3} ${x - h / 3} ${Y[i + 1] - m[i + 1] * h / 3} ${x} ${Y[i + 1]}`).join('');
  return `<div class="ar9 ${o.card ? 'big' : ''} ${n > 14 ? 'many' : ''}"><div class="p"><svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true"><defs><linearGradient id="arg9" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".2"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></linearGradient></defs><path d="M${X[0]} ${Y[0]}${c}L${X[n - 1]} 100L${X[0]} 100Z" fill="url(#arg9)"/><path class="l" d="M${X[0]} ${Y[0]}${c}" vector-effect="non-scaling-stroke"/></svg>
    ${v.map((x, i) => `<i class="${i === on ? 'on' : ''}" style="left:${X[i]}%;top:${Y[i]}%">${i === on && x ? `<em>${f(x)}</em>` : ''}</i>`).join('')}
    ${v.map((x, i) => `<div class="hv" style="left:${i * h}%;width:${h}%" data-h="${esc(t[i].join('|'))}"></div>`).join('')}</div>
    <div class="x">${v.map((_, i) => `<span class="${i === on ? 'on' : ''}"><small>${l[i]}</small></span>`).join('')}</div></div>`;
}

/* ---- Account menu: names blend into each other, and crossing the gap between two faces keeps the last name. */
function AcctMenu() {
  const me = ME(), mi = (a, v, i, n) => `<button class="mi" data-a="${a}" data-v="${v}">${ic(i, 17)}${n}</button>`;
  return `<div class="am9"><span class="t" aria-live="polite"><span class="w16">${who9(me)}</span></span><span class="f">${D.accounts.filter((a) => a.n !== me.n).map((a) => `<button data-a="switchacct" data-v="${a.n}" data-who9="${a.n}" aria-label="Switch to ${esc(a.n)}">${head(a.n)}</button>`).join('')}<button class="add" data-a="dlg" data-v="signin" data-x="add" title="Add account" aria-label="Add account">${ic('plus', 16, 2.2)}</button></span></div><div class="msep"></div>
    ${mi('go', 'settings', 'gear', 'Settings')}${window.LIVE_CREATOR && window.LIVE_CREATOR.on() ? mi('go', 'creator', 'spark', window.LIVE_CREATOR.label()) : ''}<button class="mi" data-a="amrep" aria-expanded="${!!S.menu.rep}">${ic('flag', 17)}Report<span class="go ${S.menu.rep ? 'up' : ''}">${ic('down', 15)}</span></button>${S.menu.rep ? `<div class="sub9 ${once('sub9', 'in')}">${mi('dlg', 'report', 'cape', 'Report a cloak')}${mi('dlg', 'reportPick', 'chat', 'Report a chat')}</div>` : ''}<button class="mi" data-a="dlg" data-v="signout" data-x="${esc(me.n)}">${ic('logout', 17)}Sign out</button>${mi(window.sour ? 'quit' : 'toast', 'Quits Sour Client', 'power', 'Quit Sour Client')}`;
}
function whoShow9(n) {
  const t = win.querySelector('.am9 .t'); if (!t) return;
  if (who9At === null && n === ME().n) { who9At = n; return; }
  if (who9At === n) return; who9At = n;
  const a = D.accounts.find((x) => x.n === n) || ME(), nu = document.createElement('span'); nu.className = 'w16 in'; nu.innerHTML = who9(a); t.appendChild(nu);
  [...t.children].slice(0, -1).forEach((o) => { o.classList.add('out'); setTimeout(() => o.remove(), 240); });
  requestAnimationFrame(() => requestAnimationFrame(() => nu.classList.remove('in')));
}

/* ---- One profile: Open folder is in the menu beside Play. */
function dhead9(p) {
  const n = { mods: p.mods, packs: p.packs || 0 };
  return `<div class="dhead"><button class="dpic9" data-a="dlg" data-v="changePic" data-x="${p.id}" title="Change picture" aria-label="Change picture">${im(pic(p, 1))}</button><div class="t"><h1><button class="nm9" data-a="dlg" data-v="rename" data-x="${p.id}" title="Rename"><span class="el">${esc(p.name)}</span>${ic('pencil', 17)}</button></h1>${RUN(p.id) ? `<div class="lstat ds9" data-run="${p.id}" role="status">${statusHTML(p.id)}</div>` : `<p>${p.ver} ${p.loader}${p.mins === 0 ? '<span>Not played yet</span>' : `<span>${esc(p.hours || '0h')} played</span><span>Last played ${esc(p.last)}</span>`}</p>`}</div><i class="sp"></i>
      <button class="btn pri" id="savebtn" data-a="savep" ${S.dirty ? '' : 'hidden'}>Save changes</button><button class="btn sq9" data-a="ctxbtn" data-v="${p.id}" title="More options" aria-label="More options for ${esc(p.name)}">${ic('dots', 18)}</button>${playBtn8('mini')}
      <div class="tabs">${[['mods', 'Mods'], ['packs', 'Resource packs'], ['settings', 'Settings']].map(([k, l]) => `<button class="${S.dTab === k ? 'on' : ''}" data-a="dtab" data-v="${k}">${l}${n[k] != null ? `<em>${n[k]}</em>` : ''}</button>`).join('')}</div></div>`;
}
/* More holds the rest: settings, picture and the logs folder. It opens in place, like Report in the account menu. */
function ProfMenu(m) {
  const p = prof(m.id), v = p.id, L = window.sour, mi = (a, i, n, x = '') => `<button class="mi" data-a="${a}" ${x || `data-v="${v}"`}>${ic(i, 17)}${n}</button>`, d = (k) => `data-v="${k}" data-x="${v}"`, mock = (a, t) => (L ? [a, ''] : ['toast', `data-v="${esc(t)}"`]);
  const [dup, dupx] = mock('pdup', p.name + ' duplicated'), [exp, expx] = mock('pexport', p.name + '.zip saved to Downloads'), [fo, fox] = mock('pfolder', 'Opens the ' + p.name + ' folder');
  return `${mi('playp', 'play', 'Play')}${S.page === 'profiles' ? '' : mi('open', 'right', 'Open')}${mi('pin', 'pin', pinned(v) ? 'Unpin from Home' : 'Pin to Home')}<div class="msep"></div>${mi('dlg', 'pencil', 'Rename', d('rename'))}${mi(dup, 'copy', 'Duplicate', dupx)}${mi(exp, 'upload', 'Export', expx)}${mi(fo, 'folder', 'Open folder', fox)}<button class="mi" data-a="pmore" aria-expanded="${!!m.more}">${ic('dots', 17)}More<span class="go ${m.more ? 'up' : ''}">${ic('down', 15)}</span></button>${m.more ? `<div class="sub9 ${once('sub9', 'in')}">${mi('psettings', 'gear', 'Settings')}${mi('dlg', 'image', 'Change picture', d('changePic'))}${mi(L ? 'plogs' : 'toast', 'note', 'Open logs folder')}</div>` : ''}<div class="msep"></div><button class="mi red" data-a="dlg" ${d('deleteProfile')}>${ic('trash', 17)}Delete</button>`;
}

/* ---- Install to: tick one profile or several. The menu stays open while ticking. */
const box16 = (on) => `<span class="cbox ${on === 'some' ? 'on some' : on ? 'on' : ''}">${on === 'some' ? '<i></i>' : on ? ic('check', 13, 3) : ''}</span>`;
function ToMenu() {
  const t = discTicked();
  return `<div class="mhead">Install to${t.length > 1 ? `<span>${t.length} selected</span>` : ''}</div><div class="dplist">${profSorted(PR()).map((p) => `<button class="to16" role="checkbox" aria-checked="${t.includes(p.id)}" data-a="to16" data-v="${p.id}">${box16(t.includes(p.id))}${im(pic(p, 1))}<b>${esc(p.name)}</b><small>${p.ver} ${p.loader}</small></button>`).join('')}</div>`;
}

/* ---- Import: every client and its profiles in one list, then what comes with them. */
const IMPW = [['Game settings', 'Video, sound and keybinds'], ['OptiFine settings', 'Performance and shaders'], ['Server list', 'Your saved servers'], ['HUD layout', 'Position of on-screen elements'], ['Extra mods', 'Mods you added yourself']];
function ImportDlg() {
  const rows = window.LIVE_IMPORT ? window.LIVE_IMPORT() : [], w = S.impBring = S.impBring || [true, true, true, true, true], mods = rows.some((c) => c.profs.some((p) => p.on && p.mods)), all = rows.filter((c) => c.avail), off = rows.filter((c) => !c.avail && c.k !== undefined && c.h), wait = rows.length === 1 && !rows[0].h;
  const picked = (c) => (c.profs.length ? c.profs.filter((p) => p.on).length : c.on ? 1 : 0), n = all.reduce((a, c) => a + picked(c), 0);
  return dlgFrame(`<h2>Import from another client</h2><p>Each profile you select becomes a new Sour Client profile.</p>
    ${wait ? '<p role="status">Looking for other clients</p>' : all.length ? `<h3 class="ih20">Profiles</h3><div class="im20">${all.map((c) => { const k = picked(c), t = c.profs.length || 1;
    return `<div class="row"><button class="hd" role="checkbox" aria-checked="${k === t ? true : k ? 'mixed' : false}" data-a="imp16c" data-v="${esc(c.k)}">${box16(k === t ? 1 : k ? 'some' : 0)}<b>${esc(c.n)}</b></button><div class="ch">${c.profs.map((p) => `<button class="${p.on ? 'on' : ''}" role="checkbox" aria-checked="${!!p.on}" data-a="impprof" data-v="${esc(c.k + '|' + p.id)}">${p.on ? ic('check', 13, 2.8) : ''}${esc(p.label)}</button>`).join('') || '<small>Settings only</small>'}</div></div>`; }).join('')}</div>
    <h3 class="ih20">What to copy</h3><div class="im20">${IMPW.slice(0, mods ? 5 : 4).map(([a, b], i) => `<button class="row" role="checkbox" aria-checked="${!!w[i]}" data-a="impbring" data-v="${i}">${box16(w[i])}<b>${a}</b><small>${b}</small></button>`).join('')}</div>` : '<p>No other clients were found on this PC.</p>'}
    ${off.length ? `<small class="in16">Not installed: ${off.map((c) => esc(c.n)).join(', ')}</small>` : ''}`,
    cancel + `<button class="btn pri" data-a="doimport" ${n ? '' : 'disabled'}>${n ? `Import ${n} ${n === 1 ? 'profile' : 'profiles'}` : 'Import'}</button>`, 540);
}

/* ---- Wardrobe and the custom cloak page */
function Cosmetics() {
  return `<div data-key="pg-cos" class="page ${once('pg-cos', 'enter')}">${YouHead(S.cosTab === 'wardrobe' ? `<button class="btn" data-a="openurl" data-v="${URL9.store}">Store ${ic('ext', 14)}</button>` : '')}
    ${S.cosTab === 'skins' ? Skins() : S.cosTab === 'cloak' ? CustomCloak() : S.cosTab === 'marks' ? Marks() : Wardrobe()}</div>`;
}
/* The mark beside your name: the in-game Logo Mark page's marks, sections and order (SourLogoMarks). */
const MARKS = { roles: [['maroon', 'Developer', '#B0303C', 'maroon', (m) => m.developer], ['crimson', 'Staff', '#E5484D', 'crimson', (m) => m.developer || m.staff], ['indigo', 'Creator', '#6C63FF', 'indigo', (m) => m.developer || m.staff || m.creator], ['teal', 'Beta tester', '#2AA9A0', 'teal', (m) => m.developer || m.staff || m.betaTester]],
  gold: [['classic', 'Classic Gold', '#D1A74B', 'gold', 0], ['amber', 'Amber', '#D19532', 'amber', 31], ['ember', 'Ember', '#D16100', 'orange', 93], ['rose', 'Rose', '#E870E0', 'pink', 186], ['sky', 'Sky', '#68C8F8', 'blue', 279], ['violet', 'Violet', '#A769D1', 'purple', 365], ['platinum', 'Platinum', '#C0C0D1', 'white', 548], ['prismatic', 'Prismatic', '#C79BFF', 'prismatic', 730]] };
const markSpan = (d) => { if (d < 31) return `${d} ${d === 1 ? 'day' : 'days'}`; const m = Math.round(d / 30.44), y = Math.floor(m / 12), r = m % 12; return m < 12 ? `${m} ${m === 1 ? 'month' : 'months'}` : `${y} ${y === 1 ? 'year' : 'years'}${r ? ` ${r} ${r === 1 ? 'month' : 'months'}` : ''}`; };
function markWorn(m) {
  const roles = MARKS.roles.filter((r) => r[4](m)), own = roles[0], open = (id) => m.unlocked.includes(id) && (m.gold || m.staff);
  if (m.explicit) { const r = roles.find((x) => x[0] === m.equipped); if (r) return r; if (m.equipped === 'green') return ['green', 'Default', FREE_GREEN, 'green']; if (open(m.equipped)) return MARKS.gold.find((g) => g[0] === m.equipped); }
  return own || (m.gold ? MARKS.gold.find((g) => g[0] === (m.equipped || 'classic')) || MARKS.gold[0] : ['green', 'Default', FREE_GREEN, 'green']);
}
const markArt = (n) => `../next/media/marks/${n}.png`;
function Marks() {
  const m = D.marks;
  if (!m) return `<div class="mk9"><section class="clist"><div class="scroll"><div class="mkg">${'<div class="mkc skc" aria-hidden="true"><span class="m skel"></span><i class="skel b"></i></div>'.repeat(8)}</div></div></section></div>`;
  if (m.error) return `<div class="mk9 none"><div class="bempty"><b>Logo marks didn’t load</b><span>Check your connection and try again.</span><button class="btn sm" data-a="markretry">Try again</button></div></div>`;
  const worn = markWorn(m), n = window.sour ? ME().n : 'Player';
  const card = ([id, name, col, art], open, why) => { const on = worn[0] === id; return `<button class="mkc ${on ? 'on' : ''}" data-a="markpick" data-v="${id}" aria-pressed="${on}" ${open ? '' : 'disabled'}><span class="m"><img src="${markArt(art)}" alt=""></span><b style="color:${open ? col : ''}">${name}</b><small>${on ? 'Equipped' : open ? '' : why}</small></button>`; };
  const sec = (t, cards) => (cards.length ? `<h3>${t}</h3><div class="mkg">${cards.join('')}</div>` : '');
  return `<div class="mk9"><section class="clist"><div class="scroll" data-sk="marks"><p>The mark beside your name on nametags, the tab list and chat. Other Sour Client players see it too.</p>
      ${sec('Role marks', MARKS.roles.filter((r) => r[4](m)).map((r) => card(r, true)))}${sec('Everyone', [card(['green', 'Default', FREE_GREEN, 'green'], true)])}
      ${sec('Sour Gold', MARKS.gold.map((g) => { const has = m.unlocked.includes(g[0]), left = Math.max(1, g[4] - (m.goldDays || 0)); return card(g, has && (m.gold || m.staff), has || (!m.gold && !g[4]) ? 'Needs Sour Gold' : m.gold ? `Unlocks in ${markSpan(left)}` : `${markSpan(g[4])} of Gold`); }))}</div></section>
    <section class="editor ed9"><div class="mktag"><img src="${markArt(worn[3])}" alt=""><b style="color:${worn[2]}">${esc(n)}</b></div>${window.LIVE_3D && window.LIVE_3D() ? '<div class="stage8 stage3d" id="wstage3d"></div>' : ''}</section></div>`;
}
// The saved cloak picture that is on right now (-1: none), and whether the editor shows exactly that.
const ownCloak = () => (window.LIVE_CCWORN ? window.LIVE_CCWORN().i : S.ccOn && gold() ? S.ccSel : -1), ccAt = () => (window.LIVE_CCWORN ? window.LIVE_CCWORN().cc : S.cc);
/* Works like the Wardrobe: your cloaks on the left, you on the right. Adjust swaps the list for one large editor. */
const same16 = () => ownCloak() === S.ccSel && JSON.stringify(ccAt()) === JSON.stringify(S.cc);
function CustomCloak() {
  const img = ccImg(S.ccSel), nm = (i) => esc((D.cloakNames[i] || '').replace(/\.[a-z]+$/i, '')), worn = ownCloak(), none = !D.cloaks.length, same = same16(), busy = S.ccCheck === 'checking', adj = S.ccAdj;
  const say = busy ? 'Equipped' : same ? 'Equipped' : worn === S.ccSel ? 'Unsaved changes' : 'Not equipped';
  const rng = ([k, n, mn, mx, u]) => `<div class="slab"><label for="cc-${k}">${n}</label><output id="cco-${k}">${S.cc[k]}${u}</output><input type="range" class="range" id="cc-${k}" min="${mn}" max="${mx}" value="${S.cc[k]}" style="--p:${((S.cc[k] - mn) / (mx - mn)) * 100}%" data-in="cc" data-k="${k}" data-u="${u}"></div>`;
  const list = `<section class="clist cl17"><div class="hd17"><h2>Custom cloaks</h2><i class="sp"></i><button class="btn ghost" data-a="${window.sour ? 'ccfolder' : 'toast'}" data-v="Opens your cloak folder">Open folder</button><button class="btn" data-a="ccupload">${ic('plus', 15, 2.3)}Add cloak</button></div>
      <div class="ccgrid scroll" data-sk="ccgrid">${D.cloaks.map((c, i) => `<div class="cct ${S.ccSel === i ? 'on' : ''}" data-flip="cct-${esc(D.cloakNames[i])}" role="button" tabindex="0" data-a="ccpick" data-v="${i}" aria-pressed="${S.ccSel === i}"><span class="p">${im(ccImg(i))}<button class="del" data-a="dlg" data-v="deleteCloak" data-x="${i}" title="Delete" aria-label="Delete ${nm(i)}">${ic('trash', 14)}</button></span><b>${nm(i)}</b><small>${worn === i && !busy ? 'Equipped' : ''}</small></div>`).join('')}${none && D.ccWait ? '<div class="cct skc" aria-hidden="true"><span class="p skel"></span><i class="skel b"></i></div>'.repeat(6) : none ? '<p class="pnone">No cloaks yet. Add a PNG, JPG, WEBP or GIF image.</p>' : ''}</div></section>`;
  const edit = `<section class="clist ce17"><div class="hd17"><h2>Adjust cloak</h2><i class="sp"></i><button class="btn ghost" data-a="ccreset">Reset</button><button class="btn" data-a="ccadj">Done</button></div>
      <div class="cv17"><div class="crop-frame" id="crop" data-drag="crop"><img id="cropimg" src="${img}" alt="" draggable="false" style="${ccImgStyle(img)}"><div class="grid"></div></div></div>
      <div class="cr17">${[['zoom', 'Zoom', CC_ZMIN, CC_ZMAX, '%'], ['x', 'Horizontal', -100, 100, ''], ['y', 'Vertical', -100, 100, '']].map(rng).join('')}</div></section>`;
  return `<div class="cc17 ${once('tab-cc', 'ob-anim')}">${adj && !none ? edit : list}
    <section class="editor ed9"><div class="v17">${none ? '' : S.ccView === '2d' ? `<div class="flat2d"><figure><div class="tex" id="tex1" style="${ccTexStyle(0)}"></div><figcaption>Outside</figcaption></figure><figure><div class="tex" id="tex2" style="${ccTexStyle(1)}"></div><figcaption>Inside</figcaption></figure></div>` : window.LIVE_CC3D && window.LIVE_CC3D() ? '<div class="stage3d" id="ccstage3d"></div>' : P3D(img)}</div>
      <div class="seg v3views">${[['3d', 'On player'], ['2d', 'Flat']].map(([v, n]) => `<button class="${S.ccView === v ? 'on' : ''}" data-a="ccview" data-v="${v}">${n}</button>`).join('')}</div>
      ${none || !(busy || same) ? '' : Verdict()}${none ? '' : `<div class="fb9"><span class="t"><b>${nm(S.ccSel)}</b><small role="status">${esc(say)}</small></span><button class="btn ${adj ? 'on' : ''}" data-a="ccadj" aria-pressed="${!!adj}">Adjust</button>${same && !busy ? '<button class="btn eqb" data-a="ccoff">Unequip</button>' : `<button class="btn pri eqb" data-a="ccsave" ${busy ? 'disabled' : ''}>${busy ? 'Checking' : 'Save'}</button>`}</div>`}
    </section></div>`;
}

const usd16 = (c) => '$' + (c / 100).toFixed(2), st16 = (a) => `<div class="st16">${a.map(([l, v, s, to]) => `<${to ? `button data-a="${to[0]}" data-v="${to[1]}"` : 'div'}><span>${l}</span><b class="num">${v}</b>${s ? `<small>${s}</small>` : ''}</${to ? 'button' : 'div'}>`).join('')}</div>`, sec16 = (t, b, r = '', c = '') => `<section class="s16 ${c}"><div class="sh16"><h3>${t}</h3><i class="sp"></i>${r}</div>${b}</section>`;
const seg16 = (a, on, o) => `<div class="seg">${o.map(([v, n]) => `<button class="${on === v ? 'on' : ''}" data-a="${a}" data-v="${v}">${n}</button>`).join('')}</div>`, line16 = (a, b) => `<div class="ln16"><span>${a}</span><b class="num">${b}</b></div>`, stack16 = (p) => { const t = p.reduce((a, x) => a + x[1], 0); return `<div class="sb16">${p.map(([l, v, c]) => `<i style="flex:${v};background:${c}" ${tip(l, v + ' accounts, ' + Math.round(v / t * 100) + '%')}></i>`).join('')}</div>${p.map(([l, v, c]) => `<div class="ln16"><span><i class="k" style="background:${c}"></i>${l}</span><b class="num">${Number(v).toLocaleString('en-GB')}</b></div>`).join('')}`; };
const crBack = ACT.crtab;
Object.assign(ACT, {
  to16: (v) => { const m = S.menu, t = discTicked().slice(), i = t.indexOf(v); if (i >= 0) { if (t.length === 1) return false; t.splice(i, 1); } else t.push(v); S.menuHold = true; try { if (t.length === 1) ACT.discto(t[0]); else { S.sel = t[0]; S.discSel = t; discgo9(); } } finally { S.menuHold = false; } S.menu = m; },
  crtab: (v) => { S.crTab = v; }, crch: (v) => { S.crCh = v; },
  pmore: () => { if (S.menu) S.menu.more = !S.menu.more; },
  flt8: () => { S.flt8 = !S.flt8; },
  mbshow: () => { S.mb = Object.assign({}, S.mb, { hideBund: false, hideClash: false, hideNodl: false, hideSrv: false, hideInst: false }); },
  amrep: () => { if (S.menu) S.menu.rep = !S.menu.rep; },
  copy16: (v) => { try { navigator.clipboard.writeText(v).catch(() => {}); } catch (e) { /* no clipboard */ } toast('Copied'); },
});
Object.assign(IC, {
  'c-cloak': IC.cape,
  'c-wings': '<path d="M12 9C10 5.5 6 4.500 2.500 5c0 3 .8 5.300 2.300 6.800-.3 2.600 1 4.700 3.400 5.700 2 .8 3.800-.6 3.800-3"/><path d="M12 9c2-3.500 6-4.500 9.500-4 0 3-.8 5.300-2.300 6.800.3 2.600-1 4.700-3.400 5.700-2 .8-3.800-.6-3.800-3"/><path d="M12 9v10"/>',
  'c-hat': '<path d="M5 15v-2a7 7 0 0 1 14 0v2"/><rect x="3.500" y="15" width="17" height="4.500" rx="2"/><circle cx="12" cy="4.200" r="1.300"/>',
  'c-necklace': '<path d="M5 3.500c0 7 3 11 7 11s7-4 7-11"/><path d="m12 14.500 2.300 2.900L12 21l-2.300-3.600z"/>',
  'c-bandana': '<path d="M4 7.500h16L12 19.500z"/><path d="M4 7.500 2.300 4.500M20 7.500l1.700-3M9.500 11.500h5"/>',
  'c-glasses': '<circle cx="6.500" cy="14" r="3.700"/><circle cx="17.500" cy="14" r="3.700"/><path d="M10.200 13.400c1-.9 2.600-.9 3.600 0M2.800 13 5 6.500M21.200 13 19 6.500"/>',
  'c-watch': '<circle cx="12" cy="12" r="5.500"/><path d="M12 9.500V12l1.700 1.200M9 6.900l.6-4.400h4.800l.6 4.400M9 17.100l.6 4.400h4.800l.6-4.400"/>',
  'c-bracelet': '<rect x="2" y="8.500" width="9" height="7" rx="3.500"/><rect x="13" y="8.500" width="9" height="7" rx="3.500"/><path d="M8.500 12h7"/>',
});

/* Glide: one marker per chart. It runs along the line to the day under the pointer, and the card travels with it. */
let gl17 = null;
const curve17 = (p) => { const n = p.querySelector('path.l').getAttribute('d').match(/-?\d+(?:\.\d+)?(?:e-?\d+)?/g).map(Number);
  return (x) => { let x0 = n[0], y0 = n[1]; for (let i = 2; i < n.length; i += 6) { const x1 = n[i + 4], y1 = n[i + 5]; if (x <= x1 || i + 6 >= n.length) { const t = Math.max(0, Math.min(1, (x - x0) / (x1 - x0))), u = 1 - t; return u * u * u * y0 + 3 * u * u * t * n[i + 1] + 3 * u * t * t * n[i + 3] + t * t * t * y1; } x0 = x1; y0 = y1; } return y0; }; };   // the control points sit at thirds, so x is linear in t
const glideEnd = () => { if (!gl17) return; cancelAnimationFrame(gl17.raf); gl17.cur.remove(); gl17.card.remove(); gl17.p.classList.remove('gl17'); gl17 = null; };
function glideStep(now) {
  const g = gl17; if (!g) return; if (!g.p.isConnected || !g.cur.isConnected) return glideEnd();
  const d = g.to - g.x, k = matchMedia('(prefers-reduced-motion: reduce)').matches ? 1 : 1 - Math.exp(-Math.min(50, now - g.at) / 55); g.at = now; g.x = Math.abs(d) < .02 ? g.to : g.x + d * k;
  const y = curve17(g.p)(g.x), r = rel(g.p), w = g.card.offsetWidth, h = g.card.offsetHeight, py = r.y + r.h * y / 100;
  g.cur.style.left = g.x + '%'; g.cur.firstChild.style.top = y + '%';
  g.card.style.transform = `translate(${Math.max(8, Math.min(W - w - 8, r.x + r.w * g.x / 100 - w / 2))}px, ${Math.max(8, py - h - 14)}px)`;
  g.raf = g.x === g.to ? 0 : requestAnimationFrame(glideStep);
}
win.addEventListener('pointermove', (e) => {
  const v = e.target.closest('.ar9 .hv'); if (!v) return glideEnd();
  const p = v.parentElement, hs = [...p.querySelectorAll('.hv')], to = (hs.indexOf(v) + .5) / hs.length * 100;
  if (!gl17 || gl17.p !== p) { glideEnd();
    const cur = document.createElement('div'), card = document.createElement('div'); cur.className = 'cu17'; cur.setAttribute('data-inj', ''); cur.appendChild(document.createElement('i')); card.className = 'gc17'; card.setAttribute('data-inj', ''); card.append(document.createElement('b'), document.createElement('span'));
    p.appendChild(cur); win.appendChild(card); p.classList.add('gl17'); gl17 = { p, cur, card, x: to, raf: 0 }; }
  const [a, b] = v.dataset.h.split('|'); gl17.card.firstChild.textContent = a; gl17.card.lastChild.textContent = b || ''; gl17.to = to;
  if (!gl17.raf) { gl17.at = performance.now() - 16; gl17.raf = requestAnimationFrame(glideStep); }
});
win.addEventListener('pointerleave', glideEnd);

/* Widgets live on the Home screen only. Edit opens it straight away: press a name to add or remove, drag to move. */
S.widgets = S.widgets.filter((k) => k !== 'news');
win.addEventListener('keydown', (e) => { if (e.key === 'Escape' && S.editing && !S.dialog) { S.editing = false; render(); } });

const save17 = ACT.ccsave;
Object.assign(ACT, {
  wtog: (v) => { if (S.widgets.includes(v)) ACT.wremove(v); else { ACT.wadd(v); if (!wgLayout(wgGeo()).out[v]) { ACT.wremove(v); toast('No free space. Move or remove a widget first', true); } } },
  ccadj: () => { S.ccAdj = !S.ccAdj; },
  ccsave: () => { if (!gold()) { openDlg('goldUpsell', { why: 'cloak' }); return; } S.ccOn = true; return save17(); },
  ccoff: () => { S.ccOn = false; },
  eq9: (v) => { if (BY[v]) { S.cosQ = ''; catJump(BY[v].type); } S.focus = v; S.gear = false; },
});


// live.js fills D and S from the launcher, swaps the example actions for real ones, then starts it.
window.V2 = { artShare, mbF, ccTexStyle, warnAdd, modPicked, mbPack, mbKey, saveUIP, WDEF, area9, box16, st16, sec16, seg16, line16, stack16, railRow, discFits, discTicked, discMulti, discEach, isInst, isBund, UIP, rankOf, grpRenameErr, BUND, BUND_LIB, MOD_TOTAL, rel, STORIES, GOLD_AD, HOOK, ME, pic, statusHTML, morph, syncSpinners, S, D, ACT, IT, BY, render, toast, openDlg, closeDlg, closeDrawer, closeDetail, go, openMenu, startLaunch, stopRun, gold, prof, esc, ic, im, head, emoExpand, chatBottom, focusChat, grp, isMuted };
if (window.V2_READY) window.V2_READY.then(render); else render();
})();
