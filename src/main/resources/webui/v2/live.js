/* The launcher behind the v2 page.
 *
 * app.js is the prototype: it draws from D (data) and S (state) and handles every click through ACT.
 * This file is the only place that knows about the launcher: it fills D and S from the bridge
 * (window.sour.call / window.sour.on, bridge.js) and replaces the example actions with real ones.
 * Loaded BEFORE app.js: V2_READY exists when app.js asks for it, and start() runs on DOMContentLoaded, after app.js
 * has set window.V2. The first frame waits for the launcher's answers, so no example data ever shows.
 */
(function () {
  'use strict';
  let ready;
  window.V2_READY = new Promise((r) => { ready = r; });
  const call = (action, body) => (window.sour ? window.sour.call(action, body || {}) : Promise.reject(new Error('no bridge')));
  const on = (type, fn) => { if (window.sour) window.sour.on(type, fn); };
  const soft = (p) => p.catch((e) => { console.error(e); return null; });
  // Start-up milestones for the shell log's `[startup]` lines (timing.rs): each name once per page load.
  const marked = {};
  const mark = (name) => { if (marked[name] || !window.sour) return; marked[name] = 1; window.sour.call('page.mark', { name: name + ' (page ' + Math.round(performance.now()) + 'ms)' }).catch(() => {}); };

  // Script errors go to launcher-shell.log as "[page] ..." (the shell's page.error), at most 20 a session: a click
  // that dies in a script otherwise leaves no trace anywhere a player can send us.
  let pageErrors = 0;
  const reportError = (text) => {
    if (pageErrors++ >= 20 || !window.sour) return;
    window.sour.call('page.error', { text: String(text).slice(0, 600) }).catch(() => {});
  };
  window.addEventListener('error', (e) => reportError((e.message || 'error') + ' @ ' + (e.filename || '?').split('/').pop() + ':' + e.lineno + ':' + e.colno
    + (e.error && e.error.stack ? ' | ' + e.error.stack : '')));
  window.addEventListener('unhandledrejection', (e) => reportError('unhandled rejection: ' + (e.reason && (e.reason.stack || e.reason.message) || e.reason)));

  // A profile with no picture of its own shows one of the prototype's scenes, the same one every time.
  // The picture follows the profile's version. 1.12.2 keeps the old set until its own arrive.
  const SCENES = ['scene-player', 'scene-lake', 'scene-hill', 'scene-pond', 'showcase', 'hypixel'];
  const SCENES_BY_VER = { '1.21': ['modern-cherry', 'modern-castle'], '1.8': ['classic-islands', 'classic-tree'] };
  const sceneFor = (id, ver) => {
    let h = 0; for (const c of String(id)) h = (h * 31 + c.charCodeAt(0)) >>> 0;
    const key = Object.keys(SCENES_BY_VER).find((k) => String(ver || '').startsWith(k));
    const set = key ? SCENES_BY_VER[key] : SCENES;
    return set[h % set.length];
  };
  const loaderName = (loader, version) => String(loader || 'Forge').replace(String(version || ''), '').replace(/\s+/g, ' ').trim() || 'Forge';
  const isGold = (tier) => tier === 'gold' || tier === 'developer';
  const tierLine = (tier) => tier === 'developer' ? 'Sour Gold, lifetime' : isGold(tier) ? 'Sour Gold' : 'Microsoft account';
  const store = {
    get(k, d) { try { const v = localStorage.getItem('v2-' + k); return v == null ? d : JSON.parse(v); } catch (e) { return d; } },
    set(k, v) { try { localStorage.setItem('v2-' + k, JSON.stringify(v)); } catch (e) { /* no storage */ } },
  };

  function start() {
    mark('script start');
    const V = window.V2;
    if (!V) { console.error('v2: app.js didn’t start'); return; }
    const { S, D, ACT, HOOK, render, toast, openDlg } = V;
    let staff = false, staffFor = null, active = null, launcherVersion = '';

    /* ---------------- window chrome ---------------- */
    // macOS: the launcher draws a native frame there (main.rs) - rounded corners and the traffic lights over the
    // top bar's left end - so the Windows-style buttons go and the bar leaves the lights room (index.html).
    if (/Mac/i.test(navigator.platform || '') || /Macintosh/.test(navigator.userAgent || '')) {
      document.documentElement.classList.add('mac');
      // The buttons are a fixed 16 pt from the left and ~54 pt wide; the bar is scaled (fit() in app.js), so its left
      // padding is set in canvas px to clear them at any size, and the launcher centres them on the bar (maclights.rs).
      let macT = 0;
      const macLights = () => {
        const sc = Math.min(window.innerWidth / 1440, window.innerHeight / 880) * (window.UI_SCALE || 1);
        if (!(sc > 0)) return;
        document.documentElement.style.setProperty('--macpad', Math.ceil(86 / sc) + 'px');
        // Full screen puts the buttons in macOS's own bar, so the logo takes their place.
        soft(call('window.macLights', { scale: sc })).then((r) => document.documentElement.classList.toggle('macfull', !!(r && r.fullscreen)));
      };
      macLights();
      // The last resize of the full screen animation comes before macOS says it is over, so ask again after it.
      window.addEventListener('resize', () => { clearTimeout(macT); macT = setTimeout(() => { macLights(); let n = 0; const again = () => { macLights(); if (++n < 5) macT = setTimeout(again, 400); }; macT = setTimeout(again, 400); }, 60); });
    }
    ACT.wmin = () => { call('window.minimize'); return false; };
    // the maximise button shows Restore while the window is maximised (window.state at start)
    const winState = () => soft(call('window.state')).then((w) => { if (w && !!w.maximized !== !!S.winMax) { S.winMax = !!w.maximized; render(); } });
    window.V2_READY.then(winState);
    let winT = 0; window.addEventListener('resize', () => { clearTimeout(winT); winT = setTimeout(winState, 250); });
    ACT.wmax = () => { call('window.maximizeToggle'); return false; };
    ACT.wclose = () => { call('window.close'); return false; };
    const gesture = (e, edges) => {
      if (e.button !== 0) return;
      e.preventDefault();
      call('window.gestureStart', { edges });
      const end = () => { window.removeEventListener('mouseup', end, true); call('window.gestureEnd'); };
      window.addEventListener('mouseup', end, true);
    };
    // The top bar moves the window wherever nothing clickable is under the pointer.
    document.getElementById('win').addEventListener('mousedown', (e) => {
      const top = e.target.closest('.top9');
      if (!top || e.target.closest('button, a, input, [data-a], [role=button]')) return;
      gesture(e, 0);
    });
    document.getElementById('win').addEventListener('dblclick', (e) => {
      if (e.target.closest('.top9') && !e.target.closest('button, a, input, [data-a]')) call('window.maximizeToggle');
    });
    document.querySelectorAll('.grip').forEach((g) => g.addEventListener('mousedown', (e) => gesture(e, +g.dataset.edges)));

    /* ---------------- home layout ----------------
       Which widgets, their order and their sizes. Kept in this window's storage (it survives a close - EBWebView\Default\Local Storage);
       a 1 s check saves on any change, which catches every path (add, remove, resize, reset, drag and drop). */
    (() => {
      const saved = store.get('home', null);
      if (saved && Array.isArray(saved.widgets)) {
        const ok = saved.widgets.filter((k, i, a) => typeof k === 'string' && V.WDEF[k] && a.indexOf(k) === i);
        if (ok.length || saved.widgets.length === 0) S.widgets = ok;
        if (saved.wsize && typeof saved.wsize === 'object') Object.keys(saved.wsize).forEach((k) => { if (['s', 't', 'w'].includes(saved.wsize[k])) S.wsize[k] = saved.wsize[k]; });
        // the home grid: each moved widget's [col, row]; anything else is dropped
        if (saved.wcell && typeof saved.wcell === 'object') { const p = {}; Object.keys(saved.wcell).forEach((k) => { const v = saved.wcell[k]; if (V.WDEF[k] && Array.isArray(v) && v.length === 2 && v.every((n) => Number.isInteger(n) && n > -40 && n < 40)) p[k] = v; }); S.wcell = p; S.wcellOld = saved.wv < 2; }
        // the new Home has another grid: positions start over once, News has its own page, the week card is small
        if (saved.wv !== 3) { S.wcell = null; S.wcellOld = false; S.widgets = S.widgets.filter((k) => k !== 'news'); S.wsize.week = 's'; }
      }
      let last = JSON.stringify({ widgets: S.widgets, wsize: S.wsize, wcell: S.wcell, wv: 3 });
      setInterval(() => { const now = JSON.stringify({ widgets: S.widgets, wsize: S.wsize, wcell: S.wcell, wv: 3 }); if (now !== last) { last = now; store.set('home', JSON.parse(now)); } }, 1000);
    })();

    /* ---------------- account ---------------- */
    function applyAccount(acc) {
      if (!acc || !acc.signedIn) { D.me = { n: '', head: null, gold: false }; S.view = 'free'; return; }
      // An account push can come before the Gold check has answered ('free' + resolving, no head): the name keeps
      // the last tier this PC saw and the head it already had, until a real answer lands.
      const memo = store.get('tier', {});
      if (acc.tier && !acc.resolving) { memo[acc.name] = acc.tier; store.set('tier', memo); }
      const tier = (acc.tier && !acc.resolving) ? acc.tier : (memo[acc.name] || acc.tier || 'free');
      mark(acc.resolving ? 'account shown, plan from memory' : 'account plan answered: ' + (acc.tier || 'free'));
      const known = (D.accounts || []).find((a) => a.n === acc.name);
      const prev = D.me && D.me.n === acc.name ? D.me.head : null;
      D.me = { n: acc.name, head: acc.head || (known && known.head) || prev || null, gold: isGold(tier), tier };
      // Staff belongs to the ACCOUNT, so it is asked again whenever the account changes (asked only once at start,
      // switching to a staff account left Admin shut).
      if (staffFor !== acc.name) { staffFor = acc.name; staff = !!acc.developer; }
      else if (acc.developer) staff = true;
      S.view = staff ? 'staff' : D.me.gold ? 'gold' : 'free';
    }
    function applyRoster(r) {
      const memo = store.get('tier', {});
      D.accounts = ((r && r.accounts) || []).map((a) => { const t = a.tier || memo[a.name] || '';
        return { id: a.id, n: a.name, uuid: String(a.uuid || '').replace(/-/g, '').toLowerCase(), head: a.head || null, gold: isGold(t), tier: t, sub: tierLine(t), active: !!a.active }; });
      // name marks/colours for our own accounts (top bar + account menu) ride the friends.badges push
      const us = D.accounts.map((a) => a.uuid).filter(Boolean);
      if (us.length) soft(call('friends.badgesFor', { uuids: us }));
      if (D.me && D.me.n && !D.me.head) { const k = D.accounts.find((a) => a.n === D.me.n); if (k) D.me.head = k.head; }
    }
    ACT.switchacct = (v) => {
      const a = D.accounts.find((x) => x.n === v);
      S.menu = null;
      if (!a) return;
      call('account.switch', { id: a.id }).then((r) => { if (r && r.account) applyAccount(r.account); return refresh(); });
    };

    /* ---------------- profiles ---------------- */
    function applyProfiles(list, selected) {
      const old = Object.fromEntries((D.profiles || []).map((p) => [p.id, p]));
      D.profiles = (list || []).map((p) => {
        const prev = old[p.id] || {};
        // The detail page's fields (Run on Java 21, Start in fullscreen, Java arguments, GC cap) come from profiles.select
        // (adoptSelected), not from this list - so they are carried over. Dropping them made Save look like it switched
        // "Run on Java 21" straight back off: the list refresh after Save handed the page a fresh
        // object with no jnew, and the switch drew as off although the saved profile was on.
        return Object.assign({ mods: prev.mods || 0, packs: prev.packs || 0, last: prev.last || '', hours: prev.hours || '', mem: prev.mem || 4,
          full: prev.full, jnew: prev.jnew, args: prev.args, ownMods: prev.ownMods, gcCap: prev.gcCap, vers: prev.vers }, {
          id: p.id, name: p.name, ver: p.version || '1.8.9', loader: loaderName(p.loader, p.version),
          pic: sceneFor(p.id, p.version || '1.8.9'), icon: p.icon || prev.icon || null,
        });
      });
      if (selected && selected.ramMb) { const p = D.profiles.find((x) => x.id === selected.id); if (p) p.mem = Math.round(selected.ramMb / 1024); }
      const act = (list || []).find((p) => p.active);
      active = act ? act.id : (D.profiles[0] && D.profiles[0].id) || null;
      if (!D.profiles.some((p) => p.id === S.sel)) S.sel = active;
      V.artShare();
      const ids = D.profiles.map((p) => p.id);
      S.pins = (store.get('pins', null) || ids.slice(0, 2)).filter((id) => ids.includes(id));
    }
    // The last profile switch. ACT.pick marks the profile active before the launcher has switched, so anything that acts on
    // the active profile waits for it (Play right after a pick could start the old one).
    let picking = Promise.resolve();
    const makeActive = (id) => id === active ? picking : (picking = call('home.setProfile', { id })).then(() => { active = id; });
    const origPin = ACT.pin;
    ACT.pin = (v, el, e) => { const r = origPin(v, el, e); store.set('pins', S.pins); return r; };
    HOOK.pinsChanged = () => store.set('pins', S.pins);
    ACT.pick = (v) => {
      if (S.page === 'profiles' && S.dirty && v !== S.sel) { openDlg('unsaved', { then: 'pick:' + v }); return; }
      S.sel = v; S.menu = null; if (S.page === 'discover') ACT.discto(v);
      if (v === active) return;
      active = v;
      picking = call('home.setProfile', { id: v });
      picking.then(() => call('launch.state')).then(applyLaunchState).catch((e) => { if (active === v) active = null; toast(String(e.message || e), true); });
    };

    /* ---------------- Play ---------------- */
    let steps = ['Checking your session', 'Downloading assets', 'Starting Minecraft'], stageIds = ['session', 'assets', 'start'];
    let launching = null; // the profile id the current launch is for
    const running = () => Object.keys(S.runs);
    function applyLaunchState(st) {
      if (!st) return;
      S.prefs.multi = !!st.canLaunchAnother;
      if (st.gameAlive && applyGames(st.games)) { render(); return; }
      if (st.gameAlive) { const id = launching || active; if (id && S.runs[id] !== 'run') { S.runs[id] = 'run'; S.popHidden[id] = true; } }
      // This answer can be older than a Play pressed since (pick a profile, press Play): launch.start and launch.done settle that one.
      else if (!st.running) { for (const id of running()) if (id !== launching) delete S.runs[id]; }
      render();
    }
    // Rust names running games by profile NAME (launch.done games[]); the page keys them by id.
    const idOfName = (n) => { const p = D.profiles.find((x) => x.name === n); return p && p.id; };
    const applyGames = (names) => {
      if (!Array.isArray(names)) return false;
      const live = new Set(names.map(idOfName).filter(Boolean));
      for (const id of running()) if (S.runs[id] === 'run' && !live.has(id)) { delete S.runs[id]; delete S.popHidden[id]; }
      live.forEach((id) => { if (S.runs[id] !== 'run' && id !== launching) { S.runs[id] = 'run'; S.popHidden[id] = true; } });
      return true;
    };
    HOOK.startLaunch = (id, force, server) => {
      id = id || S.sel;
      // That profile's game is already open: hand it the server instead of a second launch (its SourJoinServer reads
      // the file the launcher drops and connects within a second).
      if (S.runs[id] === 'run' && server && !String(server).startsWith('world:')) {
        const p = D.profiles.find((x) => x.id === id);
        call('launch.joinRunning', { profile: p ? p.name : '', server }).then((r) => {
          if (!r || !r.joined) toast((r && r.error) || 'Couldn’t reach the open game.', true);
        }).catch((e) => toast('Couldn’t reach the open game. ' + (e.message || ''), true));
        return;
      }
      if (S.runs[id]) return;
      // No Gold: say so straight away (otherwise the "Run both" dialog opens for a free account, and its
      // Always allow toggle could not turn on, because Rust stores the setting as off without Gold).
      if (running().length && !force && !V.gold()) { openDlg('goldUpsell', { why: 'multi' }); render(); return; }
      if (running().length && !S.prefs.multi && !force) { openDlg('another', { x: id, others: running(), srv: server }); render(); return; }
      launching = id;
      S.runs[id] = { i: 0, p: 0, pct: 0, steps, label: 'Preparing…' }; S.popHidden[id] = false; render();
      const go = makeActive(id);
      go.then(() => call('launch.start', server ? { server } : {})).then((r) => {
        if (!r || !r.started) { delete S.runs[id]; launching = null; render(); toast((r && r.error) || 'The game couldn’t be launched.', true); }
      }).catch((e) => { delete S.runs[id]; launching = null; render(); toast('The game couldn’t be launched. ' + (e.message || ''), true); });
    };
    // A running game stops on its own (the other keeps going); a launch still starting is cancelled.
    HOOK.stopRun = (id) => {
      const was = S.runs[id]; if (!was) return;
      const p = D.profiles.find((x) => x.id === id);
      if (was === 'run' && p) { call('launch.cancel', { profile: p.name }).catch(() => {}); return; }
      S.runs[id] = Object.assign({}, was === 'run' ? {} : was, { stopping: true }); call('launch.cancel').catch(() => {});
    };
    on('launch.notice', (p) => { if (p && p.status) toast(p.status); refresh(); });
    on('launch.plan', (p) => {
      if (!p || !Array.isArray(p.steps) || !p.steps.length) return;
      steps = p.steps.map((s) => s.label); stageIds = p.steps.map((s) => s.id);
      const L = launching && S.runs[launching]; if (L && L !== 'run') L.steps = steps;
    });
    on('launch.progress', (p) => {
      const id = launching; const L = id && S.runs[id];
      if (!L || L === 'run') return;
      if (p.error) { delete S.runs[id]; launching = null; render(); toast(p.status || 'The launch failed.', true, { a: 'launchlog', v: '', sub: 'Click to open the log', ico: 'note' }); return; }
      if (p.busy === false) return; // "Launch cancelled": launch.done settles it
      if (p.stage) { const i = stageIds.indexOf(p.stage); if (i >= 0) L.i = i; }
      if (typeof p.progress === 'number') L.pct = Math.max(L.pct || 0, Math.min(100, p.progress * 100));
      if (p.status) L.label = p.status;
      if (typeof p.progress !== 'number') L.pct = Math.max(L.pct || 0, Math.round((L.i / steps.length) * 100));
      L.steps = steps;
      document.querySelectorAll(`[data-run="${id}"]`).forEach((e) => { V.morph(e, V.statusHTML(id)); V.syncSpinners(e); });
    });
    on('launch.done', (p) => {
      if (p.gameAlive) {
        const id = launching || active;
        S.prefs.multi = !!p.canLaunchAnother;
        if (id && S.runs[id] && S.runs[id] !== 'run') launching = null;
        if (applyGames(p.games)) {
          render();
          if (id && S.runs[id] === 'run') setTimeout(() => { if (S.runs[id] === 'run' && !S.popHidden[id]) { S.popHidden[id] = true; render(); } }, 1600);
          return;
        }
        if (id && S.runs[id] !== 'run') { S.runs[id] = 'run'; render(); setTimeout(() => { if (S.runs[id] === 'run' && !S.popHidden[id]) { S.popHidden[id] = true; render(); } }, 1600); }
        return;
      }
      const had = running();
      for (const id of had) delete S.runs[id];
      launching = null;
      render();
      if (had.length) refreshPlaytime();
    });

    /* ---------------- Home: playtime, friends, screenshots, news ---------------- */
    const DAY = 864e5, WD = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'], MO = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
    const hm = (x) => { const m = Math.round(Number(x) || 0); return m >= 60 ? `${Math.floor(m / 60)}h ${String(m % 60).padStart(2, '0')}m` : `${m}m`; }; // round first: 119.6 read '1h 60m'
    const dayStart = (t) => { const d = new Date(t); d.setHours(0, 0, 0, 0); return d.getTime(); };
    // midnight `back` calendar days before `t`'s day: a day is not always 24 h (summer time starts and ends)
    const dayAt = (back, t) => { const d = new Date(t == null ? Date.now() : t); d.setHours(0, 0, 0, 0); d.setDate(d.getDate() - back); return d.getTime(); };
    const clock = (d) => `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`;
    const when = (t) => { const d = new Date(t); return `${WD[d.getDay()]} ${d.getDate()} ${MO[d.getMonth()]}, ${clock(d)}`; };
    const ago = (t) => {
      const m = Math.max(1, Math.round((Date.now() - t) / 6e4)), h = Math.round(m / 60), d = Math.round(m / 1440);
      return m < 60 ? m + (m === 1 ? ' minute ago' : ' minutes ago') : m < 1440 ? h + (h === 1 ? ' hour ago' : ' hours ago') : d === 1 ? 'yesterday' : d + ' days ago';
    };
    const srvName = (list) => !list || !list.length ? 'No server' : list[0] + (list.length > 1 ? ` + ${list.length - 1} more` : '');
    const days = (n) => n === 1 ? '1 day' : n + ' days';
    /*
     * A session that runs past midnight counts toward EACH day it covers, by the minutes it spent in that day.
     * Filing the whole session under the day it STARTED put a game left open overnight all on the first day
     * (more than 24 h in one day). Each piece is { t: its start, m: minutes,
     * r: the session }. Session counts, the longest session and the session list still go by the start.
     */
    const splitDays = (rows) => {
      const out = [];
      rows.forEach((r) => {
        const end = r.t + r.m * 6e4;
        let a = r.t;
        do {
          const b = Math.min(end, dayAt(-1, a));   // the next local midnight, or the end
          out.push({ t: a, m: (b - a) / 6e4, r, srv: r.srv });
          a = b;
        } while (a < end);
      });
      return out;
    };
    const sessionsIn = (parts) => new Set(parts.map((p) => p.r)).size;
    function applyPlaytime(list) {
      const rows = (list || []).filter((r) => r.startMs).map((r) => ({ t: r.startMs, m: Number(r.minutes) || 0, prof: r.profile || '', srv: Array.isArray(r.serverList) ? r.serverList : [] })).sort((a, b) => b.t - a.t);
      ptRows = rows; if (D.wait) D.wait.pt = false;
      ptParts = splitDays(rows);
      const today = dayStart(Date.now());
      const sum = (a, b) => ptParts.filter((p) => p.t >= a && p.t < b).reduce((x, p) => x + p.m, 0);
      D.week = [];
      for (let i = 6; i >= 0; i--) { const d0 = dayAt(i); D.week.push([WD[new Date(d0).getDay()][0], sum(d0, dayAt(i - 1))]); }
      // minutes per day for the last 28, oldest first (the Streak widget's day grid)
      D.days = []; for (let i = 27; i >= 0; i--) D.days.push(sum(dayAt(i), dayAt(i - 1)));
      const now = sum(dayAt(6), dayAt(-1)), before = sum(dayAt(13), dayAt(6)), diff = now - before;
      const bySrv = {}, byProf = {};
      rows.forEach((r) => {
        (r.srv.length ? r.srv : ['No server']).forEach((n) => { bySrv[n] = (bySrv[n] || 0) + r.m / Math.max(1, r.srv.length); });
        byProf[r.prof] = (byProf[r.prof] || 0) + r.m;
      });
      // Quick join learns from this: minutes per server address, per game version of the profile it was played on.
      D.playedSrv = {};
      rows.forEach((r) => {
        const pv = (D.profiles.find((x) => x.name === r.prof) || {}).ver; if (!pv) return;
        const by = D.playedSrv[pv] = D.playedSrv[pv] || {};
        r.srv.forEach((n) => { const k = String(n).toLowerCase().trim(); if (k) by[k] = (by[k] || 0) + r.m / Math.max(1, r.srv.length); });
      });
      D.topServers = Object.entries(bySrv).sort((a, b) => b[1] - a[1]).slice(0, 5).map(([n, m]) => [n, Math.round(m)]);
      D.byProfile = Object.entries(byProf).sort((a, b) => b[1] - a[1]).slice(0, 5).map(([n, m]) => [n, Math.round(m)]);
      // streak: days in a row with play ending today, or yesterday (today's game has not happened yet)
      const played = new Set(ptParts.map((p) => dayStart(p.t)));
      let streak = 0;
      for (let b = played.has(today) ? 0 : 1; played.has(dayAt(b)); b++) streak++;
      let best = 0, run = 0, prev = null;
      [...played].sort((a, b) => a - b).forEach((d) => { run = prev != null && Math.round((d - prev) / DAY) === 1 ? run + 1 : 1; best = Math.max(best, run); prev = d; });
      const top = D.topServers.find(([n]) => n !== 'No server');
      D.wk = {
        total: hm(now),
        diff: now === 0 && before === 0 ? 'Nothing played this week' : diff === 0 ? 'The same as last week' : `${hm(Math.abs(diff))} ${diff < 0 ? 'less' : 'more'} than last week`,
        top: top ? top[0] : 'None yet', sessions: String(rows.length), streak: days(streak), best: days(best),
      };
      D.sessions = rows.slice(0, 12).map((r) => ({ srv: srvName(r.srv), when: when(r.t), prof: r.prof, len: hm(r.m) }));
      D.profiles.forEach((p) => {
        const m = byProf[p.name] || 0, last = rows.find((r) => r.prof === p.name);
        p.hours = Math.round(m / 60) + 'h';
        p.lastT = last ? last.t : 0; p.last = last ? when(last.t).replace(/, \d\d:\d\d$/, '') : 'Never';
        p.mins = m; p.lastT = last ? last.t : 0;   // the Profiles page sorts by these
      });
    }
    /* The Playtime page for one range ('7', '30', 'all'): every number on it comes from here. */
    let ptRows = [], ptParts = [];
    const FULLDAY = ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday'];
    const FULLMO = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];
    const dayLabel = (t) => { const d = new Date(t); return `${FULLDAY[d.getDay()]}, ${d.getDate()} ${MO[d.getMonth()]}`; };
    const topOf = (rows) => { const s = {}; rows.forEach((r) => r.srv.forEach((n) => { s[n] = (s[n] || 0) + r.m / r.srv.length; })); const e = Object.entries(s).sort((a, b) => b[1] - a[1])[0]; return e ? e[0] : null; };
    const sessTxt = (n) => n + (n === 1 ? ' session' : ' sessions');
    window.LIVE_PT = (range) => {
      const today = dayStart(Date.now()), n = range === '7' ? 7 : range === '30' ? 30 : null;
      const from = n ? dayAt(n - 1) : -Infinity;
      const rows = ptRows.filter((r) => r.t >= from);
      const prev = n ? ptRows.filter((r) => r.t >= dayAt(2 * n - 1) && r.t < from) : [];
      // Time PLAYED in the range (by day, see splitDays), so it equals the bars below it.
      const parts = ptParts.filter((p) => p.t >= from), pparts = n ? ptParts.filter((p) => p.t >= dayAt(2 * n - 1) && p.t < from) : [];
      const total = parts.reduce((a, p) => a + p.m, 0), ptotal = pparts.reduce((a, p) => a + p.m, 0);
      const span = n === 7 ? 'the week before' : 'the 30 days before';
      const longest = rows.reduce((a, r) => (!a || r.m > a.m ? r : a), null);
      // Average SESSION, so whole sessions (a session is not split for its own length).
      const avg = rows.length ? rows.reduce((a, r) => a + r.m, 0) / rows.length : 0, pavg = prev.length ? prev.reduce((a, r) => a + r.m, 0) / prev.length : 0;
      // streaks over everything, as the Home card
      const played = new Set(ptParts.map((p) => dayStart(p.t)));
      let streak = 0, sStart = null;
      for (let b = played.has(today) ? 0 : 1; played.has(dayAt(b)); b++) { streak++; sStart = dayAt(b); }
      let best = 0, run = 0, prevD = null;
      [...played].sort((a, b) => a - b).forEach((d) => { run = prevD != null && Math.round((d - prevD) / DAY) === 1 ? run + 1 : 1; best = Math.max(best, run); prevD = d; });
      const first = ptRows.length ? ptRows[ptRows.length - 1].t : null;
      const stats = [
        ['Played', hm(total), n ? (ptotal ? `Was ${hm(ptotal)} ${span}` : `Nothing played ${span}`) : first ? `Since ${dayLabel(first)} ${new Date(first).getFullYear()}` : 'Nothing played yet'],
        ['Sessions', String(rows.length), longest ? `Longest: ${hm(longest.m)} on ${dayLabel(longest.t)}` : 'No sessions yet'],
        ['Streak', days(streak), streak ? (played.has(today) ? `Since ${dayLabel(sStart)}. You played today.` : `Since ${dayLabel(sStart)}. Play today to keep it going.`) : 'Play today to start one'],
        ['Average session', hm(avg), n && rows.length && prev.length ? (Math.round(avg) === Math.round(pavg) ? `The same as ${span}` : `${Math.round(avg) > Math.round(pavg) ? 'Up' : 'Down'} ${hm(Math.abs(avg - pavg))} on ${span}`) : rows.length ? `Over ${sessTxt(rows.length)}` : 'No sessions yet'],
      ];
      // bars: days for 7 / 30, months for All time
      const bars = [];
      if (n) {
        for (let i = n - 1; i >= 0; i--) {
          const d0 = dayAt(i), inDay = parts.filter((p) => p.t >= d0 && p.t < dayAt(i - 1)), m = inDay.reduce((a, p) => a + p.m, 0), top = topOf(inDay);
          const d = new Date(d0);
          bars.push({ m, on: i === 0, t: i === 0 ? 'Today' : dayLabel(d0), h: m ? `${hm(m)} · ${sessTxt(sessionsIn(inDay))}${top ? ' · mostly ' + top : ''}` : 'Did not play',
            l: n === 7 ? WD[d.getDay()] : (i % 5 === 0 ? String(d.getDate()) : '') });
        }
      } else {
        const now = new Date(today);
        for (let i = 11; i >= 0; i--) {
          const a = new Date(now.getFullYear(), now.getMonth() - i, 1).getTime(), b = new Date(now.getFullYear(), now.getMonth() - i + 1, 1).getTime();
          const inM = ptParts.filter((p) => p.t >= a && p.t < b), m = inM.reduce((x, p) => x + p.m, 0), top = topOf(inM), d = new Date(a);
          bars.push({ m, on: i === 0, t: `${FULLMO[d.getMonth()]} ${d.getFullYear()}`, h: m ? `${hm(m)} · ${sessTxt(sessionsIn(inM))}${top ? ' · mostly ' + top : ''}` : 'Did not play', l: MO[d.getMonth()] });
        }
      }
      const diff = total - ptotal;
      const dayNote = n ? (!total && !ptotal ? 'Nothing played yet' : diff === 0 ? `The same as ${span}` : `${hm(Math.abs(diff))} ${diff < 0 ? 'less' : 'more'} than ${span}`) : `${hm(total)} in all`;
      // heat map: the last 182 days, whatever the range
      const byDay = new Map();
      ptParts.forEach((p) => { const k = dayStart(p.t), x = byDay.get(k) || { m: 0, n: 0, rows: [] }; x.m += p.m; x.rows.push(p); byDay.set(k, x); });
      byDay.forEach((x) => { x.n = sessionsIn(x.rows); });
      const half = [...byDay.entries()].filter(([k]) => k > dayAt(182));
      const heatMax = Math.max(1, ...half.map(([, x]) => x.m));
      const heat = (back) => { const x = byDay.get(dayAt(back)); if (!x) return { m: 0 }; const top = topOf(x.rows); return { m: x.m, tip: `${hm(x.m)} · ${sessTxt(x.n)}${top ? ' · mostly ' + top : ''}` }; };
      // Minutes played on the day `t` falls in, for the session list's day headers.
      const dayTotal = (t) => { const x = byDay.get(dayStart(t)); return x ? x.m : 0; };
      const bestDay = half.reduce((a, e) => (!a || e[1].m > a[1].m ? e : a), null);
      const hours = { Mornings: 0, Afternoons: 0, Evenings: 0, Nights: 0 };
      half.forEach(([, x]) => x.rows.forEach((r) => { const h = new Date(r.t).getHours(); hours[h >= 5 && h < 12 ? 'Mornings' : h >= 12 && h < 17 ? 'Afternoons' : h >= 17 && h < 22 ? 'Evenings' : 'Nights'] += r.m; }));
      const most = Object.entries(hours).sort((a, b) => b[1] - a[1])[0];
      const HOURS = { Mornings: '5 am to noon', Afternoons: 'noon to 5 pm', Evenings: '5 to 10 pm', Nights: '10 pm to 5 am' };
      const notes = [
        ['Best day', bestDay ? dayLabel(bestDay[0]) : 'None yet', bestDay ? `${hm(bestDay[1].m)}${topOf(bestDay[1].rows) ? ' on ' + topOf(bestDay[1].rows) : ''}` : 'Play a game to start'],
        ['Most active', most && most[1] ? most[0] : 'None yet', most && most[1] ? HOURS[most[0]] : ''],
        ['Days played', `${half.length} of 182`, `${Math.round((half.length / 182) * 100)}% of days`],
        ['Longest streak', days(best), best && streak === best ? 'Still going' : best ? 'Your best run' : ''],
      ];
      const bySrv = {}, byProf = {};
      rows.forEach((r) => {
        (r.srv.length ? r.srv : ['No server']).forEach((x) => { bySrv[x] = (bySrv[x] || 0) + r.m / Math.max(1, r.srv.length); });
        byProf[r.prof] = (byProf[r.prof] || 0) + r.m;
      });
      const modern = (name) => { const p = D.profiles.find((x) => x.name === name); return !!p && p.ver !== '1.8.9'; };
      return {
        stats, bars, barMax: Math.max(1, ...bars.map((b) => b.m)), dayTitle: n ? 'By day' : 'By month', dayNote, heat, heatMax, notes, dayTotal,
        top: Object.entries(bySrv).sort((a, b) => b[1] - a[1]).slice(0, 5).map(([x, m]) => [x, Math.round(m)]),
        prof: Object.entries(byProf).sort((a, b) => b[1] - a[1]).slice(0, 5).map(([x, m]) => [x, Math.round(m), modern(x)]),
        sessions: rows.slice(0, 12).map((r) => ({ srv: srvName(r.srv), when: when(r.t), prof: r.prof, len: hm(r.m) })),
        all: rows.map((r) => ({ srv: srvName(r.srv), when: when(r.t), prof: r.prof, len: hm(r.m), m: r.m, day: dayLabel(r.t), t: r.t })),
      };
    };
    // At start-up the account may not be settled yet, and the query can then go unanswered (playtime.rs): the Home
    // card and the Playtime page would stay on example numbers. Ask again a few times.
    function refreshPlaytime(n = 0) {
      return call('playtime.query', { range: 'All time', profile: 'All profiles', version: 'All versions', search: '', chart: 'day' })
        .catch((e) => { if (n < 8) setTimeout(() => refreshPlaytime(n + 1), 2000); else console.error(e); return null; });
    }
    on('playtime', (p) => { applyPlaytime(p.rows); render(); });
    on('stats', () => refreshPlaytime());

    D.heads = {};
    function applyFriends(snap) {
      const list = (snap && snap.friends) || []; if (D.wait) D.wait.fr = false;
      D.friends = list.map((f) => {
        const pr = f.presence || { state: 'offline' };
        const st = pr.state === 'in-game' ? 'Playing ' + (pr.version || 'Minecraft') + (pr.server ? ' on ' + pr.server : '')
          : pr.state === 'online' ? 'In the launcher' : pr.lastOnlineAt ? 'Last online ' + ago(pr.lastOnlineAt) : 'Offline';
        return { n: f.name, uuid: f.uuid, st, on: pr.state === 'offline' ? 0 : pr.state === 'away' ? 2 : 1, ver: pr.version || null,
          join: pr.state === 'in-game' && pr.server ? pr.server : null, head: D.heads[f.name] || null, unread: f.unread || 0 };
      }).sort((a, b) => (b.on === 1) - (a.on === 1) || a.n.localeCompare(b.n, undefined, { sensitivity: 'base' }));
      D.friendsTotal = list.length;
      D.friendsOnline = D.friends.filter((f) => f.on).length;
    }
    on('friends', (p) => { applyFriends(p.snapshot); render(); });
    on('friends.heads', (p) => { Object.assign(D.heads, p.heads || {}); D.friends.forEach((f) => { if (D.heads[f.n]) f.head = D.heads[f.n]; }); render(); });
    on('friends.presence', () => soft(call('friends.get')).then((r) => { if (r && r.snapshot) { applyFriends(r.snapshot); render(); } }));

    let lastShots = null, shotAdd = null;
    function applyShots(p) {
      lastShots = p; D.shotsLoading = false;
      const hidden = new Set(store.get('shotHidden', []));
      const srcs = (p.sources || []).filter((x) => !hidden.has(x.key));
      const src = Object.fromEntries(srcs.map((x) => [x.key, x.label || x.name || 'Folder']));
      D.shotSrc = Object.fromEntries(srcs.map((x) => [x.label || x.name || 'Folder', { key: x.key, custom: !!x.custom, path: x.customPath || x.path || '' }]));
      const items = (p.items || []).filter((it) => !hidden.has(it.src)).sort((a, b) => (b.t || 0) - (a.t || 0));
      D.shots = items.map((it) => { const d = new Date(it.t || 0); return [it.id, src[it.src] || 'Screenshots', `${d.getDate()} ${MO[d.getMonth()]}, ${clock(d)}`, it.thumb || it.url, it.url, it.t || 0]; });
      // A folder somebody added shows even while it is empty; a profile's own folder shows once it has something.
      D.shotFolders = ['All', ...new Set(D.shots.map((s) => s[1]).concat(srcs.filter((x) => x.custom || x.key === shotAdd).map((x) => src[x.key])))];
      if (shotAdd && src[shotAdd]) { S.shotF = src[shotAdd]; S.shotN = null; shotAdd = null; }
      if (!D.shotFolders.includes(S.shotF)) S.shotF = 'All';
    }
    // Taking a folder off the page: one the player added goes off the launcher's list; a profile's own folder is
    // hidden here (its files stay where they are, and "Add folder" on the same path brings it back).
    ACT.shotrmf = (v) => {
      if (!(D.shotSrc || {})[v] || !lastShots) return false;
      V.closeDlg(() => {
        // Folders with the same name share one tab, so all of them go with it.
        const gone = lastShots.sources.filter((x) => (x.label || x.name || 'Folder') === v), keys = gone.map((x) => x.key);
        gone.filter((x) => x.custom).reduce((p, x) => p.then(() => call('screenshots.removeFolder', { path: x.customPath || x.path })), Promise.resolve()).catch(shotFail);
        const own = gone.filter((x) => !x.custom).map((x) => x.key);
        if (own.length) store.set('shotHidden', [...new Set(store.get('shotHidden', []).concat(own))]);
        const added = keys.filter((k) => !own.includes(k));
        lastShots = Object.assign({}, lastShots, { sources: lastShots.sources.filter((x) => !added.includes(x.key)), items: lastShots.items.filter((x) => !added.includes(x.src)) }); applyShots(lastShots);
        if (S.shotF === v) S.shotF = 'All';
        render();
      });
    };
    on('screenshots', (p) => { applyShots(p); render(); });
    // The list was only read at start, so a shot taken while the launcher was open never showed up on Home. Read it
    // again when the window comes back to the front and whenever a game is running (every 20 s), at most every 5 s.
    let shotsAt = Date.now();
    const shotsAgain = () => { if (Date.now() - shotsAt < 5000) return; shotsAt = Date.now(); soft(call('screenshots.list')); };
    window.addEventListener('focus', shotsAgain);
    setInterval(() => { if (Object.keys(S.runs).length) shotsAgain(); }, 20000);
    on('launch.done', () => setTimeout(shotsAgain, 1500));
    /* ---------------- Report a cloak (report.rs: report.submit, category "cape") ----------------
       Chat reports are friends.report and come with the Friends and chat section. */
    let rpBusy = false;
    ACT.rpcapesend = () => {
      const box = document.getElementById('rpcape'), notes = document.getElementById('rpnotes');
      const name = ((box && box.value) || '').trim();
      if (!name) { toast('Type their Minecraft name'); return false; }
      if (rpBusy) return false;
      rpBusy = true;
      call('report.submit', { name, category: 'cape', notes: ((notes && notes.value) || '').trim() }).then((r) => {
        if (r && r.ok === false) { toast(r.error || 'The report couldn’t be sent.', true); return; } // dialog stays open to fix the name
        V.closeDlg(() => toast((r && r.message) || 'Report sent. Thank you.'));
      }, (e) => toast(String((e && e.message) || e).replace(/^\d{3}: /, ''), true)).finally(() => { rpBusy = false; });
      return false;
    };
    /* ---- Update pill (update.rs: shell.updateState answers by a shell.update push, shell.applyUpdate runs the
       downloaded installer through the updater window). The pill shows only once an installer is READY. */
    let updChecking = false, updTimer = 0, updDownloading = '';
    const say = (m) => { toast(m); render(); }; // toast() alone draws nothing from a callback
    window.LIVE_UPD = { ver: '', next: '', notes: [] };
    Object.defineProperty(window.LIVE_UPD, 'ver', { get: () => launcherVersion || '', enumerable: true });
    on('shell.update', (p) => {
      const was = updChecking;
      updChecking = false; clearTimeout(updTimer);
      // update.rs says so the moment the manifest names a newer version, before the download
      if (p && p.downloading) {
        updDownloading = p.version || 'A new version';
        if (was) say('Sour Client ' + updDownloading + ' found. Downloading it now…');
        return;
      }
      updDownloading = '';
      S.hasUpdate = !!(p && p.ready);
      if (S.hasUpdate) {
        window.LIVE_UPD.next = p.version || 'A new version';
        window.LIVE_UPD.notes = String(p.notes || '').split(/\r?\n/).map((l) => l.replace(/^\s*[-*•]\s*/, '').trim()).filter(Boolean).slice(0, 6);
      }
      if (was) say(S.hasUpdate ? 'Sour Client ' + window.LIVE_UPD.next + ' is ready to install' : 'Checked. Up to date');
      render();
    });
    ACT.updcheck = () => {
      if (updChecking) return false;
      if (updDownloading) { say('Downloading Sour Client ' + updDownloading + '…'); return false; }
      updChecking = true;
      say('Checking for updates…');
      call('shell.updateState').catch(() => { updChecking = false; say('Couldn’t check for updates'); });
      // a check that downloads a whole installer can take a while; stop saying "checking" after 60 s
      updTimer = setTimeout(() => { updChecking = false; }, 60000);
      return false;
    };
    const restart = (thenPlay) => {
      call('shell.applyUpdate', { thenPlay }).then((r) => {
        if (!r || r.ok === false) { say((r && r.error) || 'The update couldn’t be started.'); return; }
        // the updater takes over once this window is gone
        call('window.close');
      }, (e) => say(String((e && e.message) || e).replace(/^\d{3}: /, '')));
    };
    ACT.updrestart = () => { V.closeDlg(() => restart(false)); return false; };
    ACT.updrestartplay = () => { V.closeDlg(() => restart(true)); return false; };
    /* LIVE UPDATES: update as soon as a new version is noticed, not only at start. Look every 90 seconds and when the
       window comes back to the front; update.rs downloads a found update in the background and only answers ready while
       Auto-update is on, so ready already means the user wants it. With no game running or starting and no dialog
       or first-run open, a 10 s countdown says so, then the launcher closes, installs and reopens; "Not now" keeps it
       until the next start (the Update ready pill stays). A game holds it until launch.done. */
    let autoDeclined = false, autoTimer = 0, lastCheck = Date.now();
    // First-run holds it after the sign-in step, never ON it: someone who never finishes signing in
    // must still get updates - including a fix for sign-in itself. A sign-in under way holds it.
    const obBusy = () => S.ob != null && (S.ob !== 0 || ['code', 'working', 'done'].includes((window.LIVE_SI || {}).phase));
    const autoBlocked = () => !S.hasUpdate || autoDeclined || running().length || launching || obBusy() || (S.dialog && S.dialog.type !== 'autoupdate');
    const autoUpdate = () => {
      if (autoTimer || autoBlocked()) return;
      let left = 10;
      V.openDlg('autoupdate', { left, next: window.LIVE_UPD.next }); render();
      autoTimer = setInterval(() => {
        if (autoBlocked() || !S.dialog || S.dialog.type !== 'autoupdate') { clearInterval(autoTimer); autoTimer = 0; return; }
        left -= 1;
        if (left > 0) { S.dialog.left = left; render(); return; }
        clearInterval(autoTimer); autoTimer = 0;
        V.closeDlg(() => restart(false));
      }, 1000);
    };
    ACT.autoupdnot = () => { autoDeclined = true; clearInterval(autoTimer); autoTimer = 0; V.closeDlg(); return false; };
    ACT.autoupdnow = () => { clearInterval(autoTimer); autoTimer = 0; V.closeDlg(() => restart(false)); return false; };
    on('shell.update', () => setTimeout(autoUpdate, 300));
    on('launch.done', (p) => { if (!p || !p.gameAlive) setTimeout(autoUpdate, 1500); });
    const quietCheck = () => {
      if (S.hasUpdate || updChecking || updDownloading) return;
      lastCheck = Date.now();
      call('shell.updateState').catch(() => {});
    };
    // 90 s (was 5 min) and 15 s after a focus (was 60): the manifest is one small no-cache file, and players read
    // "nothing yet" minutes after an announcement as a broken updater.
    setInterval(quietCheck, 90 * 1000);
    window.addEventListener('focus', () => { if (Date.now() - lastCheck > 15 * 1000) quietCheck(); });
    soft(call('shell.updateState'));
    /* ---- Notifications (notifs.rs: notifs.get / notifs.act answer by a `notifs` push, the friends stream adds rows
       as `notifs.new`; notifs.badge draws the count on the taskbar icon). Every change is applied here first. */
    let ntItems = [], ntError = false, ntPrefs = {}, ntBadge = -1;
    const NT_ICON = { creator: 'star', friend_request: 'users', friend: 'users', announcement: 'bell', moderation: 'flag', discord: 'chat' };
    const ntAgo = (at) => {
      const sec = Math.max(0, (Date.now() - (at || 0)) / 1000);
      if (sec < 60) return 'Just now';
      if (sec < 3600) return Math.floor(sec / 60) + ' min ago';
      if (sec < 86400) return Math.floor(sec / 3600) + 'h ago';
      if (sec < 7 * 86400) return Math.floor(sec / 86400) + 'd ago';
      try { return new Date(at).toLocaleDateString('en-GB', { day: 'numeric', month: 'short' }); } catch (e) { return ''; }
    };
    const ntUnread = () => ntItems.filter((n) => !n.read).length;
    // An open menu has been seen, so nothing in it stays unread: on opening, and for rows that arrive while it is open.
    const ntSee = () => { if (!(S.menu && S.menu.type === 'notifs') || !ntUnread()) return; ntItems.forEach((n) => { n.read = true; }); ntAct('read', null); };
    const ntSync = () => { ntSee(); const n = ntUnread(); if (n !== ntBadge) { ntBadge = n; soft(call('notifs.badge', { n })); } render(); };
    window.LIVE_NT = () => ({
      unread: ntUnread(), error: ntError && !ntItems.length,
      items: ntItems.map((n) => ({ id: n.id, title: n.title || '', body: n.body || '', link: n.link || '', read: !!n.read, type: n.type, icon: NT_ICON[n.type] || 'bell', ago: ntAgo(n.at) })),
    });
    on('notifs', (p) => {
      ntItems = Array.isArray(p.items) ? p.items : []; ntPrefs = p.prefs || {}; ntError = false; ntRetries = 0;
      const fs = window.LIVE_FRSNAP && window.LIVE_FRSNAP(); if (fs && fs.snap && window.LIVE_NT_SYNC) window.LIVE_NT_SYNC(fs.snap, fs.at);
      // A link request that came while this launcher was closed or offline still waits: its card shows now.
      const w = ntItems.find((n) => n.type === 'discord' && !n.read && !dcCarded.has(n.id)); if (w) ntCard(w);
      // An open link popup whose row is gone may have been answered on another device while this one was offline.
      const d = dcDlg(); if (d && d.phase === 'ask' && !d.busy && !ntItems.some((n) => n.link === 'sour:link-' + d.id)) soft(call('discord.link.request', { id: d.id }));
      ntSync();
    });
    // Back on the live connection (sleep, a dropped network, a backend restart): whatever came meanwhile was not pushed.
    let ntUp = false;
    on('friends.status', (p) => { const up = !!(p && p.connected); if (up && !ntUp) soft(call('notifs.get')); ntUp = up; });
    // The first ask can beat the account's backend session at start ("offline"): ask again, 3 s apart, a few times.
    let ntRetries = 0;
    on('notifs.error', () => { ntError = true; render(); if (ntRetries < 5) { ntRetries++; setTimeout(() => soft(call('notifs.get')), 3000 * ntRetries); } });
    on('account', () => { ntItems = []; ntRetries = 0; ntSync(); soft(call('notifs.get')); });
    on('notifs.new', (p) => {
      const it = p && p.item; if (!it || !it.id) return;
      ntItems = [it].concat(ntItems.filter((n) => n.id !== it.id));
      // a card while the launcher is open, unless the player switched cards off (Settings > Notifications)
      ntCard(it);
      ntSync();
    });
    const dcCarded = new Set(); // link requests whose card has shown, so a reload of the list does not show it again
    const ntCard = (it) => {
      if (it.type === 'discord') dcCarded.add(it.id);
      if (ntPrefs.cards === false || (S.menu && S.menu.type === 'notifs')) return;
      // a Discord link request waits on an answer, so its card can be clicked, like its row in the bell
      toast(it.title || 'New notification', 0, it.type === 'discord' ? { a: 'ntread', v: it.id, sub: 'Click to enter your code', ico: 'chat' } : null);
    };
    // What it asked for is over, here or on another device: the row and its card go, and an open popup says so. A popup
    // that has just sent its own code waits for that answer instead.
    on('notifs.gone', (p) => {
      if (!p) return;
      ntItems = ntItems.filter((n) => n.id !== p.id);
      if (S.toast && S.toast.act && S.toast.act.v === p.id) S.toast = null;
      const d = p.request ? dcDlg(p.request) : null;
      if (d && !d.busy && d.phase !== 'gone') dcFail(d, { error: p.reason });
      if (p.reason === 'handled') soft(call('discord.link.status'));
      ntSync();
    });
    const ntAct = (op, ids) => soft(call('notifs.act', ids ? { op, ids } : { op }));
    // a notification's link: a web page opens in the browser, sour:<page> opens that part of the launcher
    const ntFollow = (link) => {
      if (/^https:\/\//.test(link)) { call('shell.open', { url: link }).catch(() => {}); return; }
      const page = String(link).replace(/^sour:/, '');
      if (/^link-[0-9a-f]{12}$/.test(page)) { dcOpen(page.slice(5)); return; }
      if (page === 'friends') { S.drawer = 'friends'; S.chatWith = null; return; }
      if (page === 'notifications') { V.go('settings:notifications'); return; }
      if (['home', 'profiles', 'cosmetics', 'playtime', 'screenshots', 'settings'].includes(page)) V.go(page);
    };
    ACT.ntread = (id) => {
      const n = ntItems.find((x) => x.id === id); if (!n) return false;
      if (!n.read) { n.read = true; ntAct('read', [id]); }
      if (n.link) { S.menu = null; if (S.toast && S.toast.act) S.toast = null; ntFollow(n.link); }
      ntSync(); return false;
    };
    /* One thing, one place to answer it: a friend request accepted or declined in Friends - or
       in game, or on another PC - left its notification unread in the bell and on the taskbar. Every friends
       snapshot settles them: a friend_request whose sender is no longer waiting on you is read. Rows from a
       backend that sends `about` (the sender's uuid) match by uuid; older rows by the name in their title.
       A row newer than the snapshot is left alone - the snapshot may be from before it.
       An answered request is CLEARED, not just read. Read rows count too, so a request read earlier and answered now still goes. */
    const REQ_T = / sent you a friend request$/;
    window.LIVE_NT_SYNC = (snap, at) => {
      if (!snap || !ntItems.length) return;
      const byU = new Set((snap.incoming || []).map((x) => String(x.uuid || '').replace(/-/g, '').toLowerCase()));
      const byN = new Set((snap.incoming || []).map((x) => String(x.name || '').toLowerCase()));
      const ids = [];
      ntItems.forEach((n) => {
        if (n.type !== 'friend_request' || (n.at || 0) > (at || Date.now()) - 5000) return;
        const who = n.about ? null : String(n.title || '').replace(REQ_T, '');
        if (!n.about && (!who || who === n.title)) return;
        const waiting = n.about ? byU.has(String(n.about).replace(/-/g, '').toLowerCase()) : byN.has(who.toLowerCase());
        if (!waiting) ids.push(n.id);
      });
      if (ids.length) { ntItems = ntItems.filter((n) => !ids.includes(n.id)); ntAct('delete', ids); ntSync(); }
    };
    // Opening Friends shows who accepted you, so "X accepted your friend request" has been seen there.
    window.LIVE_NT_SEEN = (type) => {
      const ids = ntItems.filter((n) => !n.read && n.type === type).map((n) => n.id);
      if (!ids.length) return;
      ntItems.forEach((n) => { if (ids.includes(n.id)) n.read = true; });
      ntAct('read', ids); ntSync();
    };
    /* ---- Link Discord. /link in the Discord puts a `sour:link-<id>` notification here; it
       opens the dclink popup (app.js), and the code the bot gave that person is typed there. Nothing about linking
       shows before that, apart from Settings > Account once an account is linked (LIVE_DC). */
    const DC = { linked: false, name: null, user: null };
    window.LIVE_DC = DC;
    const dcDlg = (id) => (S.dialog && S.dialog.type === 'dclink' && !S.closing && (!id || S.dialog.id === id) ? S.dialog : null);
    // The request is over: its row goes too, so it cannot be clicked again.
    const dcDone = (id) => { const ids = ntItems.filter((n) => n.link === 'sour:link-' + id).map((n) => n.id); if (ids.length) { ntItems = ntItems.filter((n) => !ids.includes(n.id)); ntAct('delete', ids); ntSync(); } };
    const DC_GONE = {
      expired: ['Link request expired', 'Use /link in Discord to get a new code.'],
      handled: ['Link request closed', 'This request was answered on another device.'],
      replaced: ['Link request replaced', 'Use the code from your latest request.'],
      too_many_tries: ['Too many attempts', 'Use /link in Discord to get a new code.'],
      banned: ['Account can’t be linked', 'This account is banned from Sour Client.'],
    };
    const DC_ERR = { offline: 'Couldn’t connect to Sour Client. Check your connection and try again.' };
    const dcFail = (d, p) => {
      const g = DC_GONE[p.error];
      d.busy = false;
      if (g) { d.phase = 'gone'; d.title = g[0]; d.msg = g[1]; dcDone(d.id); return; }
      if (p.error === 'wrong_code') { d.err = `Incorrect code. ${p.left} ${p.left === 1 ? 'attempt' : 'attempts'} left.`; return; }
      const msg = DC_ERR[p.error] || 'Something went wrong. Try again.';
      if (d.phase === 'ask') d.err = msg; else { d.phase = 'gone'; d.title = 'Couldn’t load request'; d.msg = msg; }
    };
    const dcOpen = (id) => { V.openDlg('dclink', { id, phase: 'load' }); call('discord.link.request', { id }).catch(() => { const d = dcDlg(id); if (d) { dcFail(d, { error: 'offline' }); render(); } }); };
    on('discord.link.request', (p) => { const d = dcDlg(p && p.id); if (!d || d.phase === 'gone' || d.busy) return; if (d.phase === 'ask') { if (!p.ok && DC_GONE[p.error]) { dcFail(d, p); render(); } return; } if (p.ok) { d.phase = 'ask'; d.name = p.discordName; d.user = p.discordUser; } else dcFail(d, p); render(); });
    on('discord.link.confirm', (p) => {
      if (!p) return;
      if (p.ok) { DC.linked = true; DC.name = p.discordName; DC.user = p.discordUser; dcDone(p.id); const done = () => say('Discord account linked'); if (dcDlg(p.id)) V.closeDlg(done); else done(); return; }
      const d = dcDlg(p.id); if (d) { dcFail(d, p); render(); }
    });
    on('discord.link', (p) => { if (!p) return; if (!p.ok) { if (DC.busy) { DC.busy = false; say('Couldn’t unlink Discord. Try again.'); } return; }
      const was = DC.busy; DC.busy = false; DC.linked = !!p.linked; DC.name = p.discordName; DC.user = p.discordUser; if (was && !DC.linked) say('Discord account unlinked'); else render(); });
    ACT.dcconfirm = () => {
      const d = dcDlg(); if (!d || d.busy || d.phase !== 'ask') return;
      const el = document.getElementById('dccode'), code = el ? el.value.trim() : '';
      if (code.replace(/[^a-z0-9]/gi, '').length !== 8) { d.err = 'Enter the full 8-character code.'; return; }
      d.err = null; d.busy = true;
      call('discord.link.confirm', { id: d.id, code }).catch(() => { dcFail(d, { error: 'offline' }); render(); });
    };
    ACT.dcnotme = () => { const d = dcDlg(); if (!d) return false; soft(call('discord.link.dismiss', { id: d.id })); dcDone(d.id); V.closeDlg(() => toast('Link request declined')); return false; };
    ACT.dcunlinkok = () => { DC.busy = true; V.closeDlg(() => call('discord.link.remove').catch(() => { DC.busy = false; say('Couldn’t unlink Discord. Try again.'); })); return false; };
    // A link and a request belong to one Minecraft account: switching drops both before the new status loads.
    on('account', () => { DC.linked = false; DC.name = DC.user = null; if (dcDlg()) V.closeDlg(); soft(call('discord.link.status')); });
    soft(call('discord.link.status'));
    // One row cleared on its own. The click stops here, so it never also follows the row's link.
    ACT.ntdel = (id, el, e) => { if (e) e.stopPropagation(); ntItems = ntItems.filter((n) => n.id !== id); ntAct('delete', [id]); ntSync(); return false; };
    const ntMenu0 = ACT.menu;
    ACT.menu = (v, el) => { const r = ntMenu0(v, el); if (v === 'notifs') ntSync(); return r; };
    // Clear all clears at once. The menu stays open, showing it empty.
    ACT.ntclearnow = () => { ntItems = []; ntAct('clear', null); ntSync(); };
    ACT.ntclearok = () => { V.closeDlg(() => { ntItems = []; ntAct('clear', null); ntSync(); }); return false; };
    soft(call('notifs.get'));
    /* ---- Account menu: sign-in (signflow.rs: account.add starts it, `signIn` pushes drive the dialog, account.cancelSignIn
       backs out), sign out (account.remove), Quit (window.quit = the tray's Exit). */
    window.LIVE_SI = { phase: 'opening' };
    const siStart = (browser) => {
      window.LIVE_SI = { phase: 'opening' }; S.siCopied = false;
      if (S.dialog && S.dialog.type === 'signin') S.dialog.step = 'wait';
      call('account.add', browser ? { browser: true } : {}).then((r) => {
        if (r && r.ok === false) { window.LIVE_SI = { phase: 'failed', detail: r.error }; render(); }
      }, (e) => { window.LIVE_SI = { phase: 'failed', detail: String((e && e.message) || e).replace(/^\d{3}: /, '') }; render(); });
    };
    on('signIn', (p) => {
      if (!p || !p.phase) return;
      if (S.ob != null && window.LIVE_OB_SIGNIN) { window.LIVE_OB_SIGNIN(p); return; }
      if (p.phase === 'cancelled') {
        window.LIVE_SI = { phase: 'opening' };
        if (S.dialog && S.dialog.type === 'signin') V.closeDlg(() => { toast('Sign-in cancelled.'); render(); });
        return;
      }
      window.LIVE_SI = { phase: p.phase, code: p.code || window.LIVE_SI.code, url: p.url || window.LIVE_SI.url, name: p.name || '', head: p.head || '', already: !!p.alreadyAdded, detail: p.detail || '' };
      // A sign-in the launcher started by itself (a stale account at Play) still gets its dialog.
      if (!S.dialog || S.dialog.type !== 'signin') openDlg('signin', { x: 'add', step: 'wait' });
      else S.dialog.step = 'wait';
      if (p.phase === 'done') refresh();
      render();
    });
    ACT.signstep = (v) => { siStart(v === 'browser'); };
    ACT.sipaste = () => {
      if (!S.dialog || S.dialog.type !== 'signin') return false;
      S.dialog.step = 'paste'; S.dialog.pasteErr = '';
      call('account.pasteBegin').then((r) => { if (r && r.ok === false && S.dialog && S.dialog.step === 'paste') { S.dialog.pasteErr = r.error; render(); } }, () => {});
    };
    ACT.sipastego = () => {
      const el = document.getElementById('sipastein'), url = el ? el.value.trim() : '';
      if (!url) { S.dialog.pasteErr = 'Paste the address first.'; return; }
      call('account.pasteUrl', { url }).then((r) => {
        if (!S.dialog || S.dialog.type !== 'signin') return;
        if (r && r.ok === false) { S.dialog.pasteErr = r.error; render(); return; }
        window.LIVE_SI = { phase: 'working' }; S.dialog.step = 'wait'; render();
      }, (e) => { if (S.dialog) { S.dialog.pasteErr = String((e && e.message) || e).replace(/^\d{3}: /, ''); render(); } });
      return false;
    };
    ACT.sicancel = () => { soft(call('account.cancelSignIn')); V.closeDlg(() => {}); window.LIVE_SI = { phase: 'opening' }; return false; };
    ACT.sicopy = () => {
      const code = window.LIVE_SI.code || '';
      try { navigator.clipboard.writeText(code).catch(() => {}); } catch (e) { /* the code is on screen anyway */ }
      S.siCopied = true;
    };
    ACT.signoutok = (name) => {
      const a = D.accounts.find((x) => x.n === name);
      V.closeDlg(() => {
        if (!a) { toast('That account has been removed from this ' + window.PCW + '.'); render(); return; }
        call('account.remove', { id: a.id }).then(() => { toast('Signed out of ' + name); refresh(); soft(call('shell.boot')).then((b) => { if (b) applyAccount(b.account); render(); }); },
          (e) => { toast(String((e && e.message) || e).replace(/^\d{3}: /, ''), true); render(); });
      });
      return false;
    };
    ACT.quit = () => { S.menu = null; call('window.quit').catch(() => {}); };
    /* ---- First run (actions.rs terms.status / firstRun.step / terms.accept / privacy.answered / shell.guideSeen,
       privacy.rs privacy.status / privacy.save). Opens when the Terms are unanswered (or changed) or a signed-in
       player was never asked about the public profile. A re-ask shows only the unanswered panel(s). */
    window.LIVE_OB = true;
    const signedIn = () => !!(D.me && D.me.n && D.accounts && D.accounts.length);
    const obWho = () => (D.me && D.me.n ? { n: D.me.n, head: D.me.head || '' } : null);
    const obEnter = (step) => {
      soft(call('firstRun.step', { step }));
      if (step === 1) { S.obs.upd = false; soft(call('shell.updateState')); setTimeout(() => { if (S.ob === 1 && !S.obs.upd) { S.obs.upd = true; render(); } }, 20000); }
      if (step === 3) soft(call('privacy.get'));
      if (step === 5) { V.UIP.hsAsked = 1; V.saveUIP(); }
      if (step === 6) soft(call('profiles.importSources'));
    };
    const obOpen = (step, last) => {
      S.ob = step; S.page = 'home'; S.menu = null; S.drawer = null; S.tour = null;
      S.obs = { si: signedIn() ? 'done' : 'idle', who: obWho(), first: last != null ? step : 0, last: last != null ? last : null, games: { '1.8.9': true } };
      obEnter(step); render();
    };
    on('shell.update', () => { if (S.ob === 1) { S.obs.upd = true; render(); } });
    on('privacy', (p) => {
      if (!p || p.call !== 'privacy.get' || !p.ok || S.ob !== 3) return;
      S.pub = { on: !p.hidden, playtime: p.showPlaytime !== false, plan: p.showPlan !== false, cosmetics: p.showCosmetics !== false, joined: p.showJoined !== false };
      render();
    });
    // The sign-in step listens to the same pushes as the account menu (that block hands them here while setup is open).
    window.LIVE_OB_SIGNIN = (p) => {
      const o = S.obs || {};
      if (p.phase === 'code') { o.si = 'wait'; o.code = p.code; }
      else if (p.phase === 'opening' || p.phase === 'working') o.si = 'wait';
      else if (p.phase === 'done') { o.si = 'done'; o.code = null; o.who = { n: p.name, head: p.head || '' }; refresh(); }
      else if (p.phase === 'failed') { o.si = 'failed'; o.code = null; o.err = p.detail || ''; }
      else if (p.phase === 'cancelled') { o.si = 'idle'; o.code = null; }
      render();
    };
    ACT.obsign = (v) => {
      S.obs.si = 'wait'; S.obs.code = null;
      call('account.add', v === 'browser' ? { browser: true } : {}).then((r) => { if (r && r.ok === false) { S.obs.si = 'failed'; S.obs.err = r.error; render(); } },
        (e) => { S.obs.si = 'failed'; S.obs.err = String((e && e.message) || e).replace(/^\d{3}: /, ''); render(); });
    };
    ACT.oblink = (u) => { call('shell.open', { url: u }).catch(() => {}); return false; };
    // Leaving a panel saves what it asked: the Terms, then the public profile.
    const obLeave = (step) => {
      if (step === 2) return call('terms.accept').catch(() => {});
      if (step === 3) {
        const pub = S.pub || {};
        soft(call('privacy.save', { hidden: !pub.on, showPlaytime: !!pub.playtime, showPlan: !!pub.plan, showCosmetics: !!pub.cosmetics, showJoined: !!pub.joined }));
        return call('privacy.answered').catch(() => {});
      }
      return Promise.resolve();
    };
    ACT.obnext = () => {
      const from = S.ob;
      obLeave(from).then(() => { S.ob = from + 1; obEnter(S.ob); render(); });
      return false;
    };
    ACT.obback = () => { if (S.ob > (S.obs.first || 0)) { S.ob--; obEnter(S.ob); } };
    const obFinish = (tour) => {
      soft(call('firstRun.step', { step: 0 }));
      // the tour counts as seen once it is up (closing on it must not bring it back next start)
      if (tour) soft(call('shell.guideSeen'));
      S.ob = null; S.obs = {}; S.page = 'home'; S.tour = tour ? 0 : null;
      render();
    };
    ACT.obdone = (v) => {
      const from = S.ob, reask = S.obs.last != null;
      if (reask) { obLeave(from).then(() => obFinish(false)); return false; }
      // a profile for each version picked that has none yet
      const want = Object.keys(S.obs.games || {}).filter((ver) => S.obs.games[ver] && !D.profiles.some((p) => p.ver === ver));
      const make = want.reduce((chain, ver) => chain.then(() => call('profiles.create', { name: 'Sour ' + ver }).then((r) => {
        const s = r && r.selected; if (!s) return;
        return call('profiles.save', { name: s.name, loader: ver === '1.21.11' ? 'Fabric' : 'Forge', version: ver, ramMb: s.ramMb || 4096, fullscreen: !!s.fullscreen, jvmArgs: s.jvmArgs || '' });
      })), Promise.resolve()).catch((e) => toast(String((e && e.message) || e), true));
      make.then(() => { if (v === 'import' && window.LIVE_IMPORT_RUN) window.LIVE_IMPORT_RUN(); return refresh(); });
      obFinish(true);
      return false;
    };
    ACT.ob = () => obOpen(0, null); // Settings > About: Open setup guide
    window.V2_READY.then(() => Promise.all([soft(call('terms.status')), soft(call('privacy.status'))])).then(([t, p]) => {
      t = t || {}; p = p || {};
      const pending = !!t.ask || (signedIn() && !!p.ask);
      if (!pending) return;
      if (!signedIn()) { obOpen(0, null); return; }
      // Signed in already: only what is unanswered (Terms first), then done.
      obOpen(t.ask ? 2 : 3, p.ask ? 3 : 2);
    });
    { // Creator codes and the last loose buttons: its own block
    /* ---- Creator codes (creators.rs: creators.data / creators.redeem answer ok at once and push `creators` /
       `creators.redeem` = {name, hidden, me: /creators/me, mine: /creators/mine codes} + the redeem outcome).
       Settings > Sour Gold draws window.LIVE_CC() in place of the prototype's sample cards. `hidden` (the
       backend could not be asked) draws no card. */
    const { esc, ic } = V;
    let CC = null, ccAsked = 0, ccBusy = false;
    const day = (t) => (t ? new Date(t).toLocaleDateString('en-GB', { day: 'numeric', month: 'short', year: 'numeric' }) : '');
    const CC_ERR = {
      no_such_code: (c) => 'There is no creator code called ' + c + '. Check the spelling with the creator.',
      already_redeemed: () => 'This account has already used a creator code.',
      had_gold: () => 'Creator codes are for new Sour Gold accounts only.',
      own_code: () => 'You can’t redeem your own code.',
      code_full: () => 'This code has reached its limit.',
      rate_limited: () => 'Too many attempts. Try again later.',
      signed_out: () => 'Sign in first.',
      unreachable: () => 'Couldn’t reach Sour Client. Try again.',
    };
    const ccLoad = () => { ccAsked = Date.now(); soft(call('creators.data')); };
    on('creators', (p) => { CC = p; render(); trialNudge(); });
    /* ---- "Keep Sour Gold". /creators/me carries trial ('active' |
       'ended' | null) and trialEndsAt; 'ended' is only sent while the account is NOT Gold, so a buyer is never nudged.
       Two popups, each once per account per trial: trial over, and under 24 hours left. creators.rs keeps `seen`
       (settings.creatorTrialNudgesSeen) and creators.nudged records one AS IT IS SHOWN, so quitting on the popup does
       not bring it back. Never on top of another dialog or the tour, never while a game is launching or running. */
    const DAY = 864e5, KEEP_GOLD_URL = 'https://sourclient.com/pricing?from=trial';
    const trialEnd = (me) => {
      if (!me) return 0;
      if (me.trialEndsAt) return me.trialEndsAt;
      const r = me.redeemed;
      return r && r.startedAt && !r.skipped ? r.startedAt + (me.days || 3) * DAY : 0;
    };
    const part = (n, w) => n + ' ' + w + (n === 1 ? '' : 's');
    const spanWords = (ms) => {
      const m = Math.max(1, Math.round(ms / 6e4)), d = Math.floor(m / 1440), h = Math.floor((m % 1440) / 60), mi = m % 60;
      return d ? part(d, 'day') + (h ? ' and ' + part(h, 'hour') : '') : h ? part(h, 'hour') + (mi ? ' and ' + part(mi, 'minute') : '') : part(mi, 'minute');
    };
    const atWords = (t) => {
      const d = new Date(t), today = new Date(), tmr = new Date(Date.now() + DAY);
      const day = d.toDateString() === today.toDateString() ? 'today' : d.toDateString() === tmr.toDateString() ? 'tomorrow' : 'on ' + goldDayCC(t);
      return day + ' at ' + d.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' }).toLowerCase();
    };
    const goldDayCC = (t) => { try { return new Date(t).toLocaleDateString([], { weekday: 'long', day: 'numeric', month: 'long' }); } catch (e) { return ''; } };
    function trialNudge() {
      const me = CC && !CC.hidden && CC.me, seen = CC && CC.seen;
      const ends = me && me.trial ? trialEnd(me) : 0;
      if (!me || !seen || !ends || !D.me || !D.me.n || (CC.name && CC.name !== D.me.n)) return;
      if (S.dialog || S.tour != null || Object.keys(S.runs || {}).length) return;
      const now = Date.now();
      if (me.trial === 'ended' && !seen.ended) {
        CC.seen = Object.assign({}, seen, { ended: true });
        soft(call('creators.nudged', { kind: 'ended', endsAt: ends }));
        const left = me.offer && me.offer.until ? me.offer.until - now : 0;
        V.openDlg('trialEnded', { trial: 1, v: left > 0 ? 'trial' : 'trialNo', g: left > 0 ? { o: 'Ends in ' + spanWords(left) } : {} });
        render();
      } else if (me.trial === 'active' && ends - now < DAY && ends > now && !seen.ending) {
        CC.seen = Object.assign({}, seen, { ending: true });
        soft(call('creators.nudged', { kind: 'ending', endsAt: ends }));
        V.openDlg('trialEnding', { trial: 1, v: 'ending', g: { f: [['Ends', atWords(ends).replace(/^./, (x) => x.toUpperCase()).replace(/^On /, '')], ['Time left', spanWords(ends - now)]] } });
        render();
      }
    }
    ACT.trialgo = () => { V.closeDlg(() => ACT.openurl(KEEP_GOLD_URL)); return false; };
    // Ask once the account is known, then every minute: show a popup that had to wait (a dialog was up, a game ran),
    // and re-ask the backend once the trial has run out so 'ended' arrives while the launcher just sits open.
    setTimeout(() => { if (!ccAsked) ccLoad(); }, 4000);
    setInterval(() => {
      if (CC && D.me && D.me.n && CC.name !== D.me.n && Date.now() - ccAsked > 55000) { ccLoad(); return; } // another account is playing now
      const me = CC && CC.me, ends = me && me.trial === 'active' ? trialEnd(me) : 0;
      if (ends && Date.now() > ends + 60000 && ccAsked < ends + 60000) { ccLoad(); return; }
      trialNudge();
    }, 60000);
    on('creators.redeem', (p) => {
      CC = p; ccBusy = false;
      if (p.ok) { S.ccode = { st: 'done', code: p.code, by: p.creator || p.code, err: '' }; S.ccIn = ''; codeDlg(p); }
      else { const c = String(p.error || 'unreachable'); S.ccode.err = (CC_ERR[c] || (() => 'Something went wrong (' + c.replace(/_/g, ' ') + ').'))(p.code || S.ccIn.trim().toUpperCase()); codeDlg(); }
      render();
    });
    ACT.ccredeem = () => {
      const c = S.ccIn.trim().toUpperCase();
      if (!c) { S.ccode.err = 'Type the code the creator gave you.'; return; }
      if (!/^[A-Z0-9_]{2,20}$/.test(c)) { S.ccode.err = 'Creator codes are 2 to 20 letters, numbers or underscores.'; return; }
      if (ccBusy) return false;
      ccBusy = true; S.ccode.err = '';
      call('creators.redeem', { code: c }).then((r) => { if (r && r.ok === false) { ccBusy = false; S.ccode.err = r.error || 'Something went wrong.'; codeDlg(); render(); } }, () => { ccBusy = false; S.ccode.err = CC_ERR.unreachable(); codeDlg(); render(); });
    };
    // the same code box as a pop-up (from the Sour Gold offer): it asks the server too and shows the server's answer
    const codeDlg = (done) => { const d = S.dialog; if (d && d.type === 'redeem' && d.step === 'check') Object.assign(d, done ? { step: 'done', by: done.creator || done.code, code: done.code || d.code, days: (CC && CC.me && CC.me.days) || 3 } : { step: 'enter', err: S.ccode.err }); };
    ACT.doredeem = () => {
      const f = document.getElementById('codein'), d = S.dialog; if (!f || !d || ccBusy) return false;
      S.ccode.err = ''; S.ccIn = f.value; d.code = f.value.trim().toUpperCase(); ACT.ccredeem();
      d.err = S.ccode.err; d.step = d.err ? 'enter' : 'check';
    };
    window.LIVE_CCOK = () => !(CC && !CC.hidden && CC.me && !CC.me.eligible);
    ACT.cccopy = (v) => { try { navigator.clipboard.writeText(v).then(() => say('Copied ' + v), () => say('Couldn’t copy')); } catch (e) { say('Couldn’t copy'); } return false; };
    window.LIVE_CC = () => {
      if (!ccAsked || Date.now() - ccAsked > 60000) ccLoad();
      if (!CC || CC.hidden || !CC.me) return '';
      const me = CC.me, red = me.redeemed, mine = CC.mine || [];
      const chip = (c) => `<span class="ccchip">${esc(c)}</span>`;
      let b;
      if (S.ccode.st === 'done') b = `<div class="ccok">${ic('gift', 18)}<span><b>${esc(S.ccode.by)}</b> gave you ${me.days || 3} days of Sour Gold. They start the next time you launch the game.</span></div>
        <div class="ccrow2">${chip(S.ccode.code)}<span class="ccst"><i class="wait"></i>Waiting for your first launch</span></div><span class="ccfoot">Redeemed today · one creator code per account.</span>`;
      else if (red) b = `<div class="ccrow2">${chip(red.code)}<span class="ccst">${red.startedAt ? '<i></i>Gold started ' + day(red.startedAt) : '<i class="wait"></i>Waiting for your first launch'}</span></div><span class="ccfoot">Redeemed ${day(red.redeemedAt)} · one creator code per account.</span>`;
      else if (me.eligible) b = `<p class="ccp">Enter a creator’s code to get ${me.days || 3} days of Sour Gold. They start the next time you launch the game.</p>
        <div class="ccrow"><input class="field ccin" data-in="ccIn" maxlength="20" placeholder="CODE" value="${esc(S.ccIn)}" autocomplete="off"><button class="btn gold" data-a="ccredeem" ${ccBusy ? 'disabled' : ''}>${ccBusy ? 'Redeeming…' : 'Redeem'}</button></div>${S.ccode.err ? `<span class="ccerr">${ic('alert', 14, 2.2)}${esc(S.ccode.err)}</span>` : ''}`;
      else b = `<p class="ccp">This account has already had Sour Gold. Creator codes are for new Sour Gold accounts only.</p>`;
      const own = mine.map((c) => { const cap = c.cap || 0, pct = cap ? Math.min(100, (c.redeemed / cap) * 100) : 0;
        return `<div class="sbox frost"><div class="sbox-h"><h3>Your creator code</h3></div><div class="ccbox">
          <div class="ccrow2">${chip(c.code)}<span class="pill ${c.active ? 'z' : ''}" style="height:20px">${c.active ? 'Live' : 'Paused'}</span><span style="font-size:12.5px;color:var(--faint);margin-left:auto">${c.days || 3} days of Gold per player</span><button class="ibtn" data-a="cccopy" data-v="${esc(c.code)}" title="Copy code">${ic('copy', 16)}</button></div>
          <div class="ycs">${[[c.redeemed || 0, 'Redeemed'], [c.started || 0, 'Gold started'], [cap || '∞', 'Cap']].map(([n, l]) => `<div><b class="num">${n}</b><span>${l}</span></div>`).join('')}</div>
          ${cap ? `<div class="track"><i style="width:${pct.toFixed(1)}%;background:#6C63FF"></i></div>` : ''}
          <span class="ccfoot">Redeemed = players who entered your code. Gold started = those who then launched the game.</span></div></div>`; }).join('');
      return `<div class="${own ? 'cc2' : ''}"><div class="sbox frost"><div class="sbox-h"><h3>Creator code</h3></div><div class="ccbox">${b}</div></div>${own}</div>`;
    };

    /* ---- The Creator page. Only people in the Creator Program get the tab; `program` is
       what the backend shows a member of themselves (/creators/program/me, memberView): the month, the code, Gold,
       and for a Sour Creator every sale with its share, the payouts and whether payouts are set up. */
    const pmReal = () => (CC && !CC.hidden && D.me && CC.name === D.me.n && CC.program && CC.program.status === 'active' ? CC.program : null);
    /* This account's own page, then the partner pages shared with it. */
    const crPages = () => { const own = pmReal(), l = CC && !CC.hidden && D.me && CC.name === D.me.n ? CC.shared || [] : []; return own ? [own, ...l] : l; };
    const pm = () => { const l = crPages(); return l.find((x) => x.code === S.crPage) || l[0] || null; };
    ACT.crpage = (v) => { S.crPage = v; S.crTab = 'overview'; };
    /* Time periods, shared by this page and Admin. `days` are UTC days with something on them (creatorprogram.js daily). */
    const SPANS = [['7', '7 days'], ['30', '30 days'], ['90', '90 days'], ['365', '12 months']], DAYMS = 864e5;
    const spanOf = (n) => { const now = new Date(), t0 = Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), now.getUTCDate()), out = [];
      if (+n > 90) for (let i = Math.ceil(n / 31) - 1; i >= 0; i--) { const a = Date.UTC(now.getUTCFullYear(), now.getUTCMonth() - i, 1); out.push([a, new Date(a).toLocaleDateString('en-GB', { month: 'short', timeZone: 'UTC' }), new Date(a).toLocaleDateString('en-GB', { month: 'long', year: 'numeric', timeZone: 'UTC' })]); }
      else { const step = +n > 30 ? 7 : 1, c = Math.ceil(n / step); for (let i = c - 1; i >= 0; i--) { const a = t0 - (i * step + step - 1) * DAYMS, d = new Date(a).toLocaleDateString('en-GB', { day: 'numeric', month: 'short', timeZone: 'UTC' }); out.push([a, d, step > 1 ? 'Week from ' + d : i ? d : 'Today']); } }
      return out; };
    const spanSum = (days, n, k) => { const from = new Date(spanOf(n)[0][0]).toISOString().slice(0, 10); return (days || []).reduce((t, d) => t + (d.day >= from ? d[k] || 0 : 0), 0); };
    V.span20 = { SPANS, spanSum };
    ACT.crspan = (v) => { S.crSpan = v; };
    const monthOf = (k) => { const p = String(k || '').split('-'); return p.length < 2 ? '' : new Date(+p[0], +p[1] - 1, 1).toLocaleDateString('en-GB', { month: 'long' }); };
    const monthYr = (k) => { const p = String(k || '').split('-'); return p.length < 2 ? esc(String(k || '')) : new Date(+p[0], +p[1] - 1, 1).toLocaleDateString('en-GB', { month: 'long', year: 'numeric' }); };
    const cash = (c, cur) => (String(cur).toUpperCase() === 'NZD' ? 'NZ$' : String(cur).toUpperCase() === 'EUR' ? '€' : String(cur).toUpperCase() === 'GBP' ? '£' : '$') + ((c || 0) / 100).toFixed(2);
    const site = (t, url, cls) => `<button class="btn sm ${cls || ''}" data-a="openurl" data-v="${url}">${t}${ic('ext', 13)}</button>`;
    const SALE_ST = { held: ['On hold', 'var(--faint)'], payable: ['In next payout', 'var(--zest-hi)'], paid: ['Paid', 'var(--zest)'], refunded: ['Refunded', 'var(--danger)'],
      pending_amounts: ['Processing', 'var(--faint)'], disputed: ['Disputed', 'var(--danger)'] };
    const itemName = (id) => { const it = V.BY && V.BY[id]; return esc((it && (it.n || it.name)) || String(id || 'Item').replace(/_/g, ' ')); };
    S.crTab = S.crTab || 'overview';
    ACT.crtab = (v) => { S.crTab = v; };
    /* The page of the 29-12 look: a row of numbers, one chart, the steps from code to player, and the code itself. */
    const crPage = (once) => {
      if (!ccAsked || Date.now() - ccAsked > 60000) ccLoad();
      const { st16, sec16, seg16, line16, area9 } = V, m = pm();
      if (!m) return `<div data-key="pg-creator" class="page cr16"><div class="phead you9"><h1>Creator</h1></div><div class="scroll bd16"><p class="pnone">This account isn’t in the Creator Program.</p></div></div>`;
      const isC = m.tier === 'creator', tm = m.thisMonth || {}, cs = m.code_stats || {}, need = tm.need || 10, n = tm.qualifying || 0, left = Math.max(0, need - n), guide = m.creatorGuide || 25, l90 = m.last90 || 0;
      const link = 'sourclient.com/c/' + encodeURIComponent(m.code), tot = m.totals || {}, curs = Object.keys(tot), sales = m.sales || [], pays = (m.payouts || []).slice().reverse(), cn = m.connect, H = (m.history || []).slice(-6), F = m.funnel;
      const tab = m.shared ? 'overview' : isC || S.crTab !== 'money' ? S.crTab || 'overview' : 'overview', mShort = (k) => monthOf(k).slice(0, 3), p = (t) => `<p>${t}</p>`;
      const cp = (t, v, full) => `<div class="cd16"><span><small>${t}</small><b>${esc(v)}</b></span><button class="btn sm" data-a="cccopy" data-v="${esc(full || v)}">${ic('copy', 14)}Copy</button></div>`;
      const ag = m.agreement || {}, notice = (ag.needsAccept ? sec16('Creator agreement updated', p('Accept the new version to keep Sour Gold and your place in the program.') + site('Read and accept', 'https://sourclient.com/creators', 'pri')) : '')
        + (isC && cn && !cn.ready ? sec16('Payout setup', p(cn.onboarded ? 'Stripe needs more details before it can send payouts.' + (cn.due ? ' Due ' + day(cn.due) + '.' : '') : 'Set up payouts to receive your share of cloak sales.') + site(cn.onboarded ? 'Finish payout setup' : 'Set up payouts', 'https://sourclient.com/creators', 'pri')) : '');
      let b;
      if (tab === 'money') b = `<div class="g16"><div>${sec16('Sales', sales.length ? `<table class="atbl"><thead><tr><th>Date</th><th>Item</th><th>Status</th><th class="r">Your share</th></tr></thead><tbody>${sales.map((x) => `<tr><td>${day(x.at)}</td><td>${itemName(x.itemId)}</td><td>${(SALE_ST[x.status] || [esc(x.status || '')])[0]}${x.status === 'held' && x.payableAt ? `<small>Until ${day(x.payableAt)}</small>` : ''}</td><td class="r num">${x.status === 'refunded' ? '–' : cash(x.shareCents, x.currency)}</td></tr>`).join('')}</tbody></table>` : p('No sales yet.'), sales.length >= 100 ? '<small>Newest 100</small>' : '')}</div>
        <div>${sec16('Payouts', pays.length ? pays.map((x) => line16(monthYr(x.month), cash(x.cents, x.currency))).join('') : p('No payouts yet. A sale is paid out on the 5th after its hold period ends.'))}${cn && cn.ready ? sec16('Payout account', line16('Status', 'Ready') + (cn.country ? line16('Country', esc(cn.country)) : '') + p('Payouts are sent around the 5th of each month.')) : ''}</div></div>`;
      else if (tab === 'account') b = `<div class="g16 even"><div>${sec16('Membership', line16('Level', isC ? 'Sour Creator' : 'Sour Partner') + line16('Joined', day(m.joinedAt)) + (isC && m.creatorSince ? line16('Sour Creator since', day(m.creatorSince)) : '') + (isC && m.sharePct ? line16('Share of sales', m.sharePct + '%') : ''))}${sec16('Creator agreement', (ag.accepted ? line16('Accepted version', esc(ag.accepted)) : '') + site('Read agreement', 'https://sourclient.com/creator-agreement'))}</div>
        <div>${sec16('Sour Gold', (m.gold || []).slice().reverse().map((g) => line16(g.label === 'join' ? 'Joined' : monthYr(g.label), g.skipped ? 'Skipped' : 'Until ' + day(g.until))).join('') || p('Your first month is added when you accept the agreement.'))}${sec16('Support', p('Open a ticket for questions about your code, sales or payouts.') + site('Open a ticket', 'https://sourclient.com/support'))}</div></div>`;
      else {
        const usd = (c) => cash(c, curs[0] || 'usd'), pay = curs.map((c) => cash(tot[c].payable, c)).join(' + ') || '$0.00';
        // An older server only knows whole months: six of them, without a choice of period.
        const days = m.days || H.map((h) => Object.assign({ day: h.month + '-01' }, h)), span = m.days ? S.crSpan || '30' : '180', sum = (k) => spanSum(days, span, k), buckets = spanOf(span);
        const sold = sum('sales') > 0 || (m.days || []).some((d) => d.sales), figs = [['redeemed', 'Code uses', 'code use', 'code uses'], ['started', 'Trials started', 'trial', 'trials'], ['qualifying', 'New players', 'new player', 'new players'],
          ...(m.days && (sold || isC) ? [['sales', 'Cloaks sold', 'cloak sold', 'cloaks sold']] : []), ...(isC && !m.shared ? [['cents', 'Earnings']] : [])];
        const on = figs.find((f) => f[0] === S.crCh) || figs[2], money = on[0] === 'cents', keys = buckets.map((x) => new Date(x[0]).toISOString().slice(0, 10));
        const vals = keys.map((k, i) => days.reduce((t, d) => t + (d.day >= k && (!keys[i + 1] || d.day < keys[i + 1]) ? d[on[0]] || 0 : 0), 0)), gap = Math.ceil(vals.length / 7), last = vals.length - 1;
        const top = Math.max(1, sum('redeemed'), sum('started'), sum('qualifying'));
        b = `${m.shared ? '' : st16([['New players in ' + monthOf(tm.month), n + '<em> of ' + need + '</em>', tm.goodStanding === false ? 'This month is skipped. Contact support for details' : left ? left + ' more to reach your goal' : 'Goal reached'],
          isC ? ['Next payout', pay, 'Around the 5th'] : ['Sour Creator', l90 + '<em> of ' + guide + '</em>', 'New players in the last 90 days'],
          ['Sour Gold', m.goldOn === false ? 'Paused' : m.goldUntil === 'lifetime' ? 'Lifetime' : m.goldUntil ? 'Active' : 'Inactive', m.goldOn === false ? 'Contact support for details' : m.goldUntil && m.goldUntil !== 'lifetime' ? 'Until ' + day(m.goldUntil) : '']])}
        <div class="g16"><div>${sec16('Stats', `<div class="fg20">${figs.map(([k, l]) => `<button class="${k === on[0] ? 'on' : ''}" data-a="crch" data-v="${k}" aria-pressed="${k === on[0]}"><span>${l}</span><b class="num">${k === 'cents' ? usd(sum(k)) : sum(k).toLocaleString('en-GB')}</b></button>`).join('')}</div>${area9(vals, buckets.map((x, i) => ((last - i) % gap ? '' : x[1])), buckets.map((x, i) => [x[2], money ? usd(vals[i]) : vals[i] + ' ' + (vals[i] === 1 ? on[2] : on[3])]), last, { card: 1, fmt: money ? usd : String })}`, m.days ? seg16('crspan', span, SPANS) : '<small>Last 6 months</small>')}
          ${sec16('From code to player', `<div class="fn16">${[['Entered your code', 'redeemed'], ['Started the trial', 'started'], ['Launched Sour Client', 'qualifying']].map(([l, k]) => [l, sum(k)]).map(([l, v]) => `<div><span>${m.shared ? l.replace('your', 'the') : l}</span><i><em style="width:${Math.min(100, v / top * 100)}%"></em></i><b class="num">${v}</b></div>`).join('')}</div>`, `<small>${m.days ? (SPANS.find((x) => x[0] === span) || SPANS[1])[1] : 'Last 6 months'}</small>`)}</div>
          <div>${notice}${sec16(m.shared ? 'Code' : 'Your code', cp('Code', m.code) + cp('Link', link, 'https://' + link) + line16('Used in total', (cs.redeemed || 0).toLocaleString('en-GB')) + p('New players who use it get 3 days of Sour Gold.'))}${(m.team || []).length ? sec16('Who can see this', m.team.map((x) => `<div class="tm20">${V.head(x)}<b>${esc(x)}</b></div>`).join('')) : ''}${isC && !m.shared ? sec16('Balance', curs.map((c) => line16('On hold', cash(tot[c].held, c)) + line16('Next payout', cash(tot[c].payable, c)) + line16('Paid out', cash(tot[c].paid, c))).join('') || p('No sales yet.')) : ''}</div></div>`;
      }
      return `<div data-key="pg-creator" class="page cr16 ${once('pg-creator', 'enter')}"><div class="phead you9"><h1>${esc(m.page || (m.shared ? m.name : '') || 'Creator')}</h1><div class="tabs">${m.shared ? '' : [['overview', 'Overview'], ...(isC ? [['money', 'Sales and payouts']] : []), ['account', 'Program']].map(([k, l]) => `<button class="${tab === k ? 'on' : ''}" data-a="crtab" data-v="${k}">${l}</button>`).join('')}</div><i class="sp"></i>${m.demo ? '<small>Sample data</small>' + seg16('crdemotier', S.crDemo, [['p', 'Partner'], ['c', 'Creator'], ['s', 'Shared page']]) : ''}${crPages().length > 1 ? seg16('crpage', m.code, crPages().map((x) => [x.code, esc(x.page || x.code)])) : ''}${m.shared ? '' : site('Open website', 'https://sourclient.com/creators')}</div><div class="scroll bd16" data-sk="cr-${tab}">${b}</div></div>`;
    };
    window.LIVE_CREATOR = { on: () => !!pm(), label: () => (pm().shared && !pm().demo ? 'Partner stats' : 'Creator'), page: crPage };


    /* ---- Game log page. Every game the
       launcher starts is announced by gamelog.rs (`gamelog.started {pid, profile, log}`) and this page follows its log
       the same way the separate window (gamelog.js) does: `gamelog.read {pid, from}` returns what was written since
       `from`. Each log lives in its own element (data-inj, so morph() never touches it) and is moved into the page
       after a render.
       The newest log is the one large view and a sidebar lists the earlier ones (games this launcher
       ran, and every `launcher-*.log` still in a profile's logs folder: `gamelog.history`, read with `gamelog.file`);
       level filters All / Info / Warnings / Errors beside Search; starting a game no longer opens this page, and when
       a game closes while it is open the launcher goes back to Home. The Log button beside Play reaches it. */
    const GL = { games: [], hist: [], files: {}, asked: false, histAt: 0 };
    const GL_MAX = 20000;
    // A line's level: log4j's "[time] [thread/LEVEL]" first, then the words; a line with neither (a stack frame, a
    // wrapped message) keeps the level of the line before it.
    const GL_LV = { INFO: 'i', DEBUG: 'i', TRACE: 'i', WARN: 'w', WARNING: 'w', ERROR: 'e', FATAL: 'e', SEVERE: 'e' };
    function glLevel(l, prev) {
      const m = /^\[[^\]]*\] \[[^\]]*\/([A-Z]+)\]/.exec(l);
      if (m && GL_LV[m[1]]) return GL_LV[m[1]];
      if (/^\s+at |^\s*\.\.\. \d+ more|^Caused by:/.test(l)) return prev === 'w' ? 'w' : 'e';
      if (/\b(ERROR|FATAL|SEVERE)\b|Exception\b/.test(l)) return 'e';
      if (/\bWARN(ING)?\b/.test(l)) return 'w';
      if (/^\s/.test(l) && prev) return prev;
      return 'i';
    }
    const glQuery = () => String(S.glQ || '').trim().toLowerCase();
    const glMatch = (l) => { const q = glQuery(); return !q || l.toLowerCase().indexOf(q) >= 0; };
    // The search highlights what it found: every case-insensitive hit of the query in a shown line is
    // wrapped in <mark>. Text nodes only - a log line is never HTML. d.sourLine keeps the plain line to repaint from.
    const glPaint = (d, l) => {
      const q = glQuery(), low = l.toLowerCase();
      d.textContent = '';
      if (!q || low.length !== l.length || low.indexOf(q) < 0) { d.textContent = l; return; }
      let at = 0, i;
      while ((i = low.indexOf(q, at)) >= 0) {
        if (i > at) d.appendChild(document.createTextNode(l.slice(at, i)));
        const m = document.createElement('mark'); m.className = 'glm'; m.textContent = l.slice(i, i + q.length); d.appendChild(m);
        at = i + q.length;
      }
      if (at < l.length) d.appendChild(document.createTextNode(l.slice(at)));
    };
    const glBottom = (g) => { g.box.scrollTop = g.box.scrollHeight; };
    const glLvClass = () => (S.glLv && S.glLv !== 'all' ? ' f-' + S.glLv : '');
    // "launcher-20261218-143205.log" -> its start time; the file's own time otherwise.
    const glWhen = (path, at) => {
      const m = /launcher-(\d{4})(\d\d)(\d\d)-(\d\d)(\d\d)(\d\d)/.exec(String(path || ''));
      return m ? new Date(+m[1], m[2] - 1, +m[3], +m[4], +m[5], +m[6]).getTime() : (at || 0);
    };
    const glWhenText = (t) => {
      if (!t) return '';
      const d = new Date(t), now = new Date(), day = 86400000;
      const hm = d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
      const d0 = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
      if (t >= d0) return 'Today, ' + hm;
      if (t >= d0 - day) return 'Yesterday, ' + hm;
      return d.toLocaleDateString([], { day: 'numeric', month: 'short', year: d.getFullYear() === now.getFullYear() ? undefined : 'numeric' }) + ', ' + hm;
    };
    function glNew(o) {
      const el = document.createElement('div'); el.className = 'glbox'; el.setAttribute('data-inj', '');
      const box = document.createElement('div'); box.className = 'gllines' + glLvClass(); el.appendChild(box);
      const g = Object.assign({ from: 0, tail: '', el, box, got: false, stopped: false, gone: false, err: '', follow: true, lv: '', n: { i: 0, w: 0, e: 0 } }, o);
      // Scrolled to the bottom (within a line) = following; scrolled up = holding still.
      box.addEventListener('scroll', () => { g.follow = box.scrollTop + box.clientHeight >= box.scrollHeight - 18; });
      return g;
    }
    function glCounts(g) {
      if (glSel() !== g || S.page !== 'gamelog') return;
      ['i', 'w', 'e'].forEach((k) => { const c = document.getElementById('glc-' + k); if (c) c.textContent = g.n[k] ? g.n[k].toLocaleString() : ''; });
    }
    function glAdd(g, lines) {
      if (!lines.length) return;
      const frag = document.createDocumentFragment();
      lines.forEach((l) => {
        const lv = glLevel(l, g.lv); g.lv = lv; g.n[lv]++;
        const d = document.createElement('div'), hit = glMatch(l); d.sourLine = l; d.className = 'lv-' + lv + (hit ? '' : ' glh');
        if (hit && glQuery()) glPaint(d, l); else d.textContent = l;
        frag.appendChild(d);
      });
      g.box.appendChild(frag);
      while (g.box.childNodes.length > GL_MAX) { const f = g.box.firstChild; const k = f.className.charAt(3); if (g.n[k]) g.n[k]--; g.box.removeChild(f); }
      if (!g.got) { g.got = true; if (S.page === 'gamelog') render(); }
      glCounts(g);
      if (g.follow && g.el.isConnected) glBottom(g);
    }
    function glTick(g) {
      if (g.stopped || g.gone) return;
      call('gamelog.read', { pid: g.pid, from: g.from }).then((r) => {
        if (g.gone) return;
        if (!r || r.ok === false) { if (r && r.error) g.err = r.error; setTimeout(() => glTick(g), 2000); return; }
        const more = r.next > g.from && r.text.length > 0;
        g.from = r.next;
        const parts = (g.tail + r.text).split(/\r?\n/);
        g.tail = parts.pop();
        glAdd(g, parts);
        if (!r.alive && !more) {
          if (g.tail) { glAdd(g, [g.tail]); g.tail = ''; }
          g.alive = false; g.stopped = true;
          // When the game closes, go to Home rather than staying on the log. The log stays first in
          // the list for anyone who opens it again.
          if (S.page === 'gamelog' && !S.dialog) ACT.go('home');
          glHist(true);
          render(); return;
        }
        // Fast while the page is open, slow behind it: the log still fills in, so opening the page shows it all.
        setTimeout(() => glTick(g), more ? 50 : S.page === 'gamelog' ? 400 : 2000);
      }, () => setTimeout(() => glTick(g), 2000));
    }
    function glTrack(pid, profile, alive, log) {
      let g = GL.games.find((x) => x.pid === pid);
      if (g) return g;
      g = glNew({ key: 'p' + pid, pid, profile: profile || 'Minecraft', alive: alive !== false, path: log || '', at: glWhen(log, Date.now()) });
      GL.games.push(g);
      glTick(g);
      return g;
    }
    // An earlier log from disk: read once (a big one from its last 2 MB, gamelog.rs TAIL), then it stays as it is.
    function glFileTick(g) {
      if (g.gone) return;
      call('gamelog.file', g.started ? { path: g.path, from: g.from } : { path: g.path }).then((r) => {
        if (!r || r.ok === false) { g.err = (r && r.error) || 'That log couldn’t be read.'; g.stopped = true; if (S.page === 'gamelog') render(); return; }
        if (!g.started) { g.started = true; g.cut = r.start > 0; }
        const more = r.next > g.from && r.text.length > 0;
        g.from = r.next;
        const parts = (g.tail + r.text).split(/\r?\n/);
        g.tail = parts.pop();
        glAdd(g, parts);
        if (more) { setTimeout(() => glFileTick(g), 20); return; }
        if (g.tail) { glAdd(g, [g.tail]); g.tail = ''; }
        g.stopped = true;
        if (!g.got) { g.got = true; g.err = 'This log is empty.'; }
        if (S.page === 'gamelog') render();
      }, (e) => { g.err = String((e && e.message) || e); g.stopped = true; if (S.page === 'gamelog') render(); });
    }
    function glFile(h) {
      let g = GL.files[h.path];
      if (g) return g;
      g = GL.files[h.path] = glNew({ key: 'f:' + h.path, path: h.path, profile: h.profile || 'Minecraft', alive: false, file: true, at: glWhen(h.path, h.at), started: false, cut: false });
      glFileTick(g);
      return g;
    }
    function glHist(force) {
      if (!force && Date.now() - GL.histAt < 30000) return;
      GL.histAt = Date.now();
      call('gamelog.history').then((r) => {
        GL.hist = ((r && r.logs) || []).map((h) => ({ path: h.path, profile: h.profile, at: glWhen(h.path, h.at), size: h.size || 0 }));
        render();
      }, () => {});
    }
    // The sidebar's rows: running games first, then every other log newest first (a game this launcher ran and its
    // file on disk are one row).
    function glRows() {
      const seen = new Set(GL.games.map((g) => g.path).filter(Boolean));
      const rows = GL.games.map((g) => ({ key: g.key, profile: g.profile, at: g.at, alive: g.alive, g }))
        .concat(GL.hist.filter((h) => !seen.has(h.path)).map((h) => ({ key: 'f:' + h.path, profile: h.profile, at: h.at, alive: false, h })));
      return rows.sort((a, b) => (b.alive - a.alive) || (b.at - a.at));
    }
    function glSel() {
      const rows = glRows();
      const row = rows.find((r) => r.key === S.glSel) || rows[0];
      if (!row) return null;
      return row.g || glFile(row.h);
    }
    on('gamelog.started', (p) => {
      if (!p || !p.pid) return;
      const g = glTrack(p.pid, p.profile, true, p.log); g.follow = true;
      S.glSel = null; // the newest running game is the one shown
      // Starting a game opens its log. Not over a dialog or unsaved settings.
      if (!S.dialog && !S.dirty && S.ob == null && !S.editing) ACT.go('gamelog');
      render();
    });
    setTimeout(() => {
      if (GL.asked) return; GL.asked = true;
      call('gamelog.list').then((r) => { ((r && r.games) || []).forEach((x) => glTrack(x.pid, x.profile, x.alive, x.log)); if (GL.games.length) render(); }, () => {});
      glHist(true);
    }, 1500);
    const glOf = (v) => GL.games.find((x) => x.key === v) || Object.values(GL.files).find((x) => x.key === v);
    const glWho = (g) => (g.pid != null && !g.file ? { pid: g.pid } : { path: g.path });
    ACT.glpick = (v) => { S.glSel = v; const g = glSel(); if (g) g.follow = true; };
    ACT.gllv = (v) => {
      S.glLv = v;
      const all = GL.games.concat(Object.values(GL.files));
      all.forEach((g) => { g.box.className = 'gllines' + glLvClass(); if (g.follow) glBottom(g); });
    };
    ACT.glclear = (v) => { const g = glOf(v); if (g) { g.box.textContent = ''; g.n = { i: 0, w: 0, e: 0 }; g.follow = true; } };
    ACT.glsave = (v) => {
      const g = glOf(v); if (!g) return false;
      call('gamelog.save', glWho(g)).then((r) => { if (r && r.ok === false) V.toast(r.error || 'Couldn’t save the log', true); else if (r && r.path) V.toast('Log saved'); }, (e) => V.toast(String(e.message || e), true));
      return false;
    };
    ACT.glfolder = (v) => {
      const g = glOf(v); if (!g) return false;
      call('gamelog.folder', glWho(g)).then((r) => { if (r && r.ok === false) V.toast(r.error || 'Couldn’t open the folder', true); }, (e) => V.toast(String(e.message || e), true));
      return false;
    };
    const prevAfterGl = V.HOOK.afterRender;
    V.HOOK.afterRender = () => {
      if (prevAfterGl) prevAfterGl();
      const host = S.page === 'gamelog' ? document.getElementById('glhost') : null;
      const sel = host ? glSel() : null;
      GL.games.concat(Object.values(GL.files)).forEach((g) => {
        if (g === sel) { if (g.el.parentNode !== host) { host.appendChild(g.el); if (g.follow) glBottom(g); } }
        else if (g.el.isConnected) g.el.remove();
      });
    };
    window.__gl = { GL, glTrack, glAdd, glFile, glHist }; // test hook (cdp): shots of the page without starting a game
    window.LIVE_GLOG = {
      on: () => GL.games.length > 0 || GL.hist.length > 0,
      running: () => GL.games.some((g) => g.alive),
      filter: () => GL.games.concat(Object.values(GL.files)).forEach((g) => { const kids = g.box.childNodes, q = glQuery(); for (let i = 0; i < kids.length; i++) { const d = kids[i], l = d.sourLine != null ? d.sourLine : d.textContent, hit = glMatch(l); d.classList.toggle('glh', !hit); if ((hit && q) || d.firstElementChild) glPaint(d, l); } if (g.follow) glBottom(g); }),
      page: (once) => {
        glHist(false);
        const back = `<button class="back" data-a="go" data-v="home">${ic('left', 16, 2.2)}Home</button>`;
        const rows = glRows();
        if (!rows.length) return `<div data-key="pg-gamelog" class="page glpage"><div class="phead">${back}<h1>Game logs</h1></div><p class="anote" style="padding:0 28px">No game logs yet. A log appears here once you start a game.</p></div>`;
        const g = glSel();
        const lv = S.glLv || 'all';
        const chip = (k, label) => `<button class="${lv === k ? 'on' : ''}" data-a="gllv" data-v="${k}">${label}${k === 'all' ? '' : `<span class="glcount" id="glc-${k}">${g && g.n[k] ? g.n[k].toLocaleString() : ''}</span>`}</button>`;
        const anyAlive = rows.some((r) => r.alive);
        let prevHead = false;
        const side = rows.map((r) => {
          const head = !r.alive && !prevHead && anyAlive ? '<div class="glside-h">Previous logs</div>' : '';
          if (!r.alive) prevHead = true;
          return `${head}<button class="glrow ${g && g.key === r.key ? 'on' : ''}" data-a="glpick" data-v="${esc(r.key)}"><i class="glst-dot ${r.alive ? '' : 'off'}"></i><span class="t"><b>${esc(r.profile)}</b><span>${r.alive ? 'Running' : esc(glWhenText(r.at))}</span></span></button>`;
        }).join('');
        const sub = !g ? '' : g.alive ? 'Running' : g.file ? glWhenText(g.at) : 'Closed · ' + glWhenText(g.at);
        const empty = g && !g.got ? `<div class="glempty">${esc(g.err || (g.file ? 'Loading the log.' : 'Waiting for game output.'))}</div>` : '';
        return `<div data-key="pg-gamelog" class="page glpage ${once('pg-gamelog', 'enter')}">
          <div class="phead">${back}<h1>Game logs</h1><div class="sp"></div>
            <div class="seg gllv" role="group" aria-label="Show">${chip('all', 'All')}${chip('i', 'Info')}${chip('w', 'Warnings')}${chip('e', 'Errors')}</div>
            <input class="field glfind" data-in="glQ" type="search" placeholder="Search this log" spellcheck="false" autocomplete="off" value="${esc(S.glQ || '')}"></div>
          <div class="glbody">
            <div class="glside"><div class="glside-list">${side}</div></div>
            ${g ? `<div class="glpane">
              <div class="glph"><i class="glst-dot ${g.alive ? '' : 'off'}"></i><b>${esc(g.profile)}</b><span>${esc(sub)}${g.cut ? ' · showing the last 2 MB' : ''}</span><div style="flex:1"></div>
                ${g.alive ? `<button class="btn sm ghost" data-a="glclear" data-v="${esc(g.key)}" title="Clears the lines shown. New lines still appear.">${ic('x', 13, 2.2)}Clear</button>` : ''}
                <button class="btn sm ghost" data-a="glsave" data-v="${esc(g.key)}" title="Save the whole log as a text file">${ic('download', 14)}Download</button>
                <button class="btn sm ghost" data-a="glfolder" data-v="${esc(g.key)}" title="Open the folder with this profile's logs">${ic('folder', 14)}Open folder</button></div>
              <div class="glwrap">${empty}<div id="glhost" class="glhost"></div></div></div>` : ''}
          </div>
        </div>`;
      },
    };

    /* ---- Changelog page and What's new. Every `release-notes/<version>.json` is built into the
       launcher as v2/release-notes.js (launcher-rs/build.rs), newest first, so both work offline and always match the
       build. The Changelog page lists every version on the left and shows one on the right; What's new shows the
       running version's notes once, the first time the launcher opens after an update. */
    const CL_ALL = (window.SOUR_RELEASE_NOTES || []).filter((r) => r && r.version && r.notes && Array.isArray(r.notes.items));
    // Kinds in the order a reader wants them. Old notes say feat/perf, newer ones feature/improvement/change.
    const CL_KIND = [['new', 'New', ['feat', 'feature']], ['perf', 'Faster', ['perf']], ['imp', 'Improved', ['improvement']], ['chg', 'Changed', ['change']], ['fix', 'Fixed', ['fix']]];
    const clKindOf = (t) => (CL_KIND.find((k) => k[2].includes(t)) || CL_KIND[4])[0];
    // Notes write a lead in **bold**; everything else is plain text.
    const clText = (t) => esc(String(t || '')).replace(/\*\*(.+?)\*\*/g, '<b>$1</b>');
    const clMonth = (d) => { const m = /^(\d{4})-(\d{2})/.exec(String(d || '')); return m ? new Date(+m[1], m[2] - 1, 1).toLocaleDateString([], { month: 'long', year: 'numeric' }) : esc(d || ''); };
    const clFind = (v) => CL_ALL.find((r) => r.version === v);
    // With a search (q, lower case), only the matching lines are shown, the match marked; the summary is kept.
    const clMark = (h, q) => (q ? h.replace(/(<[^>]*>)|([^<]+)/g, (m, tag, txt) => tag || txt.replace(new RegExp(q.replace(/[.*+?^${}()|[\]\\]/g, '\\$&').replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;'), 'gi'), (x) => `<mark>${x}</mark>`)) : h);
    function clBody(r, q) {
      const items = (r.notes.items || []).filter((i) => !q || String(i.text || '').toLowerCase().indexOf(q) >= 0);
      const secs = CL_KIND.map(([k, label]) => {
        const its = items.filter((i) => clKindOf(i.type) === k);
        if (!its.length) return '';
        return `<section class="clsec"><h3>${label}<span>${its.length}</span></h3><ul>${its.map((i) => `<li>${clMark(clText(i.text), q)}</li>`).join('')}</ul></section>`;
      }).join('');
      return `${r.notes.summary ? `<p class="clsum">${clMark(clText(r.notes.summary), q)}</p>` : ''}${secs || (q ? '' : '<p class="anote">No notes for this version.</p>')}`;
    }
    const clHay = (r) => r._hay || (r._hay = (r.version + ' ' + (r.notes.summary || '') + ' ' + (r.notes.items || []).map((i) => i.text).join(' ')).toLowerCase());
    ACT.clpick = (v) => { S.clSel = v; const b = document.querySelector('.clmain'); if (b) b.scrollTop = 0; };
    ACT.changelog = (v) => { if (S.dialog) { V.closeDlg(() => { S.clSel = v || null; V.go('changelog'); }); return false; } S.clSel = v || null; V.go('changelog'); return false; };
    window.LIVE_CL = {
      has: () => CL_ALL.length > 0,
      page: (once) => {
        const back = `<button class="back" data-a="go" data-v="home">${ic('left', 16, 2.2)}Home</button>`;
        if (!CL_ALL.length) return `<div data-key="pg-changelog" class="page clpage"><div class="phead">${back}<h1>Changelog</h1></div><p class="anote" style="padding:0 28px">The notes couldn’t be loaded.</p></div>`;
        const q = String(S.clQ || '').trim().toLowerCase();
        const rows = q ? CL_ALL.filter((r) => clHay(r).indexOf(q) >= 0) : CL_ALL;
        const cur = window.LIVE_UPD && window.LIVE_UPD.ver;
        const r = rows.find((x) => x.version === S.clSel) || rows[0];
        const side = rows.map((x) => `<button class="glrow ${r && r.version === x.version ? 'on' : ''}" data-a="clpick" data-v="${esc(x.version)}"><span class="t"><b>${esc(x.version)}${x.version === cur ? '<span class="clyours">Installed</span>' : ''}</b><span>${clMonth(x.notes.date)}</span></span></button>`).join('');
        return `<div data-key="pg-changelog" class="page clpage ${once('pg-changelog', 'enter')}">
          <div class="phead">${back}<h1>Changelog</h1><div class="sp"></div>
            <input class="field glfind" data-in="clQ" type="search" placeholder="Search all versions" spellcheck="false" autocomplete="off" value="${esc(S.clQ || '')}"></div>
          <div class="glbody">
            <div class="glside"><div class="glside-list">${side || '<p class="anote" style="padding:10px">Nothing matches.</p>'}</div></div>
            <div class="glpane">${r ? `<div class="clmain"><div class="clhead"><h2>Sour Client ${esc(r.version)}</h2><span>${clMonth(r.notes.date)}</span></div>${clBody(r, q)}</div>` : ''}</div>
          </div>
        </div>`;
      },
      dlg: (d, dlgFrame, B) => {
        if (d.type !== 'whatsnew') return null;
        const r = clFind(d.version);
        if (!r) return null;
        return dlgFrame(`<h2>What’s new in ${esc(r.version)}</h2><div class="clpop scroll">${clBody(r)}</div>`,
          B('ghost', 'All versions', 'changelog', esc(r.version)) + B('pri', 'Done', 'dlgclose'), 600);
      },
    };
    // What's new: once per version. A new install (first-run showing) only records the version; someone who used
    // the launcher before this existed has no record yet and sees it once.
    (() => {
      let tries = 0;
      const t = setInterval(() => {
        tries += 1;
        const ver = window.LIVE_UPD && window.LIVE_UPD.ver;
        if (tries > 200) { clearInterval(t); return; }
        if (!ver || tries < 3 || !window.sour) return;
        const seen = store.get('notesSeen', null);
        if (seen === ver || !clFind(ver)) { clearInterval(t); return; }
        if (S.ob != null) { store.set('notesSeen', ver); clearInterval(t); return; }
        if (S.dialog || S.page === 'changelog') return; // wait for a free moment
        clearInterval(t);
        store.set('notesSeen', ver);
        V.openDlg('whatsnew', { version: ver }); render();
      }, 1500);
    })();
    window.__cl = { CL_ALL, show: (v) => { V.openDlg('whatsnew', { version: v || CL_ALL[0].version }); render(); } }; // test hook (cdp)

    /* the mods folder, from the mod menu (profiles.openModsFolder acts on the active profile) */
    ACT.modsfolder = () => { S.menu = null; const id = S.detail; const go = id ? call('home.setProfile', { id }) : Promise.resolve(); go.then(() => call('profiles.openModsFolder')).catch((e) => toast(String(e.message || e), true)); };

    // The prototype's demo shortcuts: nothing in the page reaches them, and they start fake runs.
    ['modfixdemo', 'modfixdemo2', 'launchdemo', 'launchtwo', 'crashdemo'].forEach((k) => { delete ACT[k]; });
    }
    { // Friends and chat: its own block
    /* ---- Friends and chat (friends.rs). friends.get answers with the snapshot; the stream pushes `friends` (a new
       snapshot), friends.message / read / seen / gseen / group / groupGone; the page actions answer at once and
       push friends.result {op}, friends.history, friends.sent. Chats are keyed by the other player's uuid, or
       'g:<id>' for a group. app.js draws the drawer; this fills S.grps, S.frReqs, S.blocked, S.frSet
       and S.chats[name] from real data and turns the drawer's buttons into calls. */
    const { esc } = V;
    const FR = { snap: null, meU: null, byUuid: {}, hist: {}, theirRead: {}, reads: {}, asked: {}, badges: {}, up: true };
    const myName = () => (D.me && D.me.n) || '';
    const nameOf = (u) => (u === FR.meU ? myName() : (FR.byUuid[u] && FR.byUuid[u].name) || 'Someone');
    const uuidOf = (n) => { const k = String(n || '').toLowerCase(); const hit = Object.values(FR.byUuid).find((x) => x.name && x.name.toLowerCase() === k); return hit ? hit.uuid : null; };
    const groupOf = (id) => (S.grps || []).find((g) => g.id === id);
    const FR_ERR = {
      not_a_sour_player: (n) => (n || 'They') + ' doesn’t use Sour Client yet',
      requests_closed: (n) => (n || 'They') + ' isn’t accepting friend requests',
      you_blocked_them: (n) => 'You blocked ' + (n || 'them') + '. Unblock them in Friends settings first',
      friends_full: () => 'Your friends list is full',
      too_many_pending: () => 'Too many pending requests. Cancel some and try again',
      rate_limited: () => 'Too many attempts. Try again in a moment',
      cannot_friend_self: () => 'That is you',
      cannot_block_self: () => 'That is you',
      bad_name: () => 'That isn’t a valid Minecraft name',
      social_muted: () => 'Your account can’t send friend requests or messages right now',
      not_friends: () => 'You can only message friends',
      bad_message: () => 'Messages are 1 to ' + ((FR.snap && FR.snap.limits && FR.snap.limits.maxMessage) || 256) + ' characters',
      no_conversation: () => 'This chat has no messages to report',
      no_request: () => 'This request no longer exists',
      not_blocked: () => 'This player isn’t blocked',
      offline: () => 'Couldn’t reach Sour Client. Check your connection',
      group_full: () => 'Groups can have up to 10 people',
      groups_full: () => 'You’re in too many groups. Leave one and try again',
      their_groups_full: () => 'They’re in too many groups',
      no_group: () => 'You’re no longer in that group',
      not_owner: () => 'Only the group owner can do that',
      no_members: () => 'Pick at least one friend',
    };
    const frErr = (code, n) => { const c = String(code || 'offline'); return FR_ERR[c] ? FR_ERR[c](n) : 'Something went wrong (' + c.replace(/_/g, ' ') + ')'; };
    const DAYF = new Intl.DateTimeFormat('en-GB', { weekday: 'long', day: 'numeric', month: 'long' });
    const dayLabel = (t) => { const d = new Date(t), n = new Date(); const k = (x) => x.getFullYear() + '-' + x.getMonth() + '-' + x.getDate(); if (k(d) === k(n)) return 'Today'; n.setDate(n.getDate() - 1); if (k(d) === k(n)) return 'Yesterday'; return DAYF.format(d); };
    const hhmm = (t) => { const d = new Date(t); return d.getHours() + ':' + String(d.getMinutes()).padStart(2, '0'); };

    /* the snapshot */
    function applySnap(snap) {
      if (!snap) return;
      FR.snap = snap; FR.meU = snap.uuid || FR.meU;
      FR.byUuid = {};
      const put = (u, n, extra) => { if (u && n) FR.byUuid[u] = Object.assign(FR.byUuid[u] || {}, { uuid: u, name: n }, extra || {}); };
      ['friends', 'incoming', 'outgoing', 'blocked', 'chats'].forEach((k) => (snap[k] || []).forEach((x) => put(x.uuid, x.name)));
      (snap.groups || []).forEach((g) => (g.members || []).forEach((m) => put(m.uuid, m.name)));
      S.frReqs = (snap.incoming || []).map((x) => x.name);
      // a request answered anywhere settles its notification
      FR.snapAt = Date.now(); if (window.LIVE_NT_SYNC) window.LIVE_NT_SYNC(snap, FR.snapAt);
      S.blocked = (snap.blocked || []).map((x) => x.name);
      S.frSet = Object.assign({}, S.frSet, snap.settings || {});
      const old = {}; (S.grps || []).forEach((g) => { old[g.id] = g; });
      S.grps = (snap.groups || []).map((g) => {
        const key = 'g:' + g.id;
        return { id: g.id, key, icon: g.icon || null, n: g.name || (g.members || []).map((m) => m.name).join(', '), owner: nameOf(g.owner), ownerU: g.owner,
          m: (g.members || []).map((m) => m.name), mu: g.members || [], unread: g.unread || 0, at: g.lastMessageAt || g.createdAt || 0,
          log: FR.hist[key] ? toLog(key, true) : (old[g.id] && old[g.id].log) || [], seen: FR.hist[key] ? groupSeen(key, g.members || []) : null };
      }).sort((a, b) => b.at - a.at);
      if (S.chatGroup && !groupOf(S.chatGroup)) S.chatGroup = null;
      // the open chat's unread is ours to clear
      if (S.drawer && S.chatWith) { const f = D.friends.find((x) => x.n === S.chatWith); if (f) f.unread = 0; }
      if (S.drawer && S.chatGroup) { const g = groupOf(S.chatGroup); if (g) g.unread = 0; }
    }
    const refreshSnap = () => soft(call('friends.get')).then((r) => { if (r && r.snapshot) { applySnap(r.snapshot); render(); } });
    on('friends', (p) => { applySnap(p.snapshot); render(); });
    on('friends.group', () => refreshSnap());
    on('friends.groupGone', (p) => { if (p && S.chatGroup === p.id) { S.chatGroup = null; toast('This group no longer exists'); } refreshSnap(); });

    /* chats */
    function toLog(key, isGroup) {
      const out = []; let day = '';
      (FR.hist[key] || []).forEach((m) => {
        const lbl = dayLabel(m.at); if (lbl !== day) { day = lbl; out.push(['day', lbl]); }
        if (m.from === 'system') { const mine = (V.ME().n || '') + ' renamed the group to '; out.push(['sys', mine.length > 22 && m.text.startsWith(mine) ? 'You renamed the group to ' + m.text.slice(mine.length) : m.text]); }
        else { const r = m.replyTo; out.push([m.from === FR.meU ? 'me' : isGroup ? nameOf(m.from) : 'them', m.text, hhmm(m.at), m.st || null, m.st ? null : m.id,
          r ? { n: r.n || (r.from === FR.meU ? 'You' : nameOf(r.from)), t: r.text || '' } : null]); }
      });
      return out;
    }
    const lastMineAt = (key) => { const l = (FR.hist[key] || []).filter((m) => m.from === FR.meU && !m.st); return l.length ? l[l.length - 1].at : 0; };
    function groupSeen(key, members) {
      const at = lastMineAt(key), reads = FR.reads[key] || {};
      if (!at) return '';
      const who = members.filter((m) => m.uuid !== FR.meU && (reads[m.uuid] || 0) >= at).map((m) => m.name);
      return who.length ? 'Seen by ' + who.slice(0, 3).join(', ') + (who.length > 3 ? ' +' + (who.length - 3) : '') : 'Sent ' + hhmm(at);
    }
    function redraw(key) {
      if (key.startsWith('g:')) { const g = groupOf(key.slice(2)); if (g) { g.log = toLog(key, true); g.seen = groupSeen(key, g.mu); } }
      else S.chats[nameOf(key)] = toLog(key, false);
    }
    const openKey = () => (S.chatGroup ? 'g:' + S.chatGroup : S.chatWith ? uuidOf(S.chatWith) : null);
    const loadChat = (key) => {
      if (!key) return;
      redraw(key);
      if (!FR.asked[key]) { FR.asked[key] = true; soft(call('friends.history', { uuid: key })); }
      soft(call('friends.read', { uuid: key }));
      // the page's copy of the snapshot too: a chat with someone not on the list counts from it (strangerUnread)
      const s = FR.snap;
      if (s && !key.startsWith('g:')) ['friends', 'chats'].forEach((k) => (s[k] || []).forEach((r) => { if (r.uuid === key) r.unread = 0; }));
      if (s && key.startsWith('g:')) (s.groups || []).forEach((g) => { if (g.id === key.slice(2)) g.unread = 0; });
    };
    on('friends.history', (p) => {
      if (!p || !p.uuid) return;
      if (!p.ok) { FR.asked[p.uuid] = false; if (openKey() === p.uuid) say('Couldn’t load this chat'); return; }
      const pend = (FR.hist[p.uuid] || []).filter((m) => m.st);
      FR.hist[p.uuid] = (p.older ? (p.messages || []).concat(FR.hist[p.uuid] || []) : (p.messages || []).concat(pend));
      if (p.theirReadAt != null) FR.theirRead[p.uuid] = p.theirReadAt;
      if (p.reads) FR.reads[p.uuid] = p.reads;
      redraw(p.uuid); render();
      if (openKey() === p.uuid && !p.older) setTimeout(V.chatBottom, 0);
    });
    on('friends.message', (p) => {
      const key = p && p.with, m = p && p.message; if (!key || !m) return;
      const list = FR.hist[key] = FR.hist[key] || [];
      if (list.some((x) => x.id === m.id)) return;
      // our own message comes back on the stream too, sometimes before friends.sent: it replaces the pending copy
      const pi = m.from === FR.meU ? list.findIndex((x) => x.st === 'pending' && x.text === m.text) : -1;
      if (pi >= 0) list[pi] = m; else list.push(m);
      redraw(key);
      const open = S.drawer && openKey() === key;
      if (open) { soft(call('friends.read', { uuid: key })); setTimeout(V.chatBottom, 0); }
      else if (m.from !== FR.meU && m.from !== 'system' && !V.isMuted(key.startsWith('g:') ? key : 'n:' + nameOf(key))) {
        if (key.startsWith('g:')) { const g = groupOf(key.slice(2)); if (g) { g.unread = (g.unread || 0) + 1; toast(nameOf(m.from) + ' in ' + g.n + ': ' + m.text.slice(0, 80)); } }
        else { const f = D.friends.find((x) => x.uuid === key); if (f) f.unread = (f.unread || 0) + 1; toast(nameOf(key) + ': ' + m.text.slice(0, 80)); }
      }
      render();
    });
    on('friends.read', (p) => { if (p && p.with) { FR.theirRead[p.with] = p.at; redraw(p.with); render(); } });
    // a DM's read receipt arrives as friends.seen (a group's as friends.read): both are shown
    on('friends.seen', (p) => { if (p && p.with && p.at && (FR.theirRead[p.with] || 0) < p.at) { FR.theirRead[p.with] = p.at; redraw(p.with); render(); } });
    // each friend's logo mark and name colour, uuid -> {mark, color}
    on('friends.badges', (p) => { if (p && p.badges) { Object.assign(FR.badges, p.badges); render(); } });
    window.LIVE_FRSNAP = () => ({ snap: FR.snap, at: FR.snapAt || 0 });
    // Opening Friends: "X accepted your friend request" is read - they are right there in the list
    const drawer0 = ACT.drawer;
    ACT.drawer = (v, el, e) => { const r = drawer0(v, el, e); if (S.drawer === 'friends' && window.LIVE_NT_SEEN) window.LIVE_NT_SEEN('friend'); return r; };
    window.LIVE_FRBADGE = (n) => {
      const acct = (D.accounts || []).find((a) => a.n === n && a.uuid);
      const u = uuidOf(n) || (acct && acct.uuid);
      return (u && (FR.badges[u] || FR.badges[String(u).replace(/-/g, '').toLowerCase()])) || null;
    };
    // the friends socket dropped and came back: what changed meanwhile is read again
    on('friends.status', (p) => { const up = !!(p && p.connected); if (up && !FR.up) refreshSnap(); FR.up = up; });
    on('friends.gseen', (p) => { if (p && p.with && p.uuid) { (FR.reads[p.with] = FR.reads[p.with] || {})[p.uuid] = p.at; redraw(p.with); render(); } });
    const sentResult = (p) => {
      const list = FR.hist[p && p.uuid] || [], i = list.findIndex((x) => x.nonce === p.nonce);
      if (p.ok && p.message) { if (list.some((x) => x.id === p.message.id)) { if (i >= 0) list.splice(i, 1); } else if (i >= 0) list[i] = p.message; else list.push(p.message); }
      else if (!p.ok) { if (i >= 0) list[i].st = 'failed'; say(frErr(p.error, nameOf(p.uuid))); }
      redraw(p.uuid); render();
    };
    on('friends.sent', sentResult);
    const chat0 = ACT.chat, grpopen0 = ACT.grpopen;
    ACT.chat = (v, el, e) => { const r = chat0(v, el, e); const f = D.friends.find((x) => x.n === v); if (f) f.unread = 0; loadChat(uuidOf(v)); return r; };
    ACT.grpopen = (v, el, e) => { const r = grpopen0(v, el, e); loadChat('g:' + v); return r; };
    ACT.chatsend = () => {
      const t = V.emoExpand(S.chatDraft.trim()); if (!t) return false;
      const key = openKey(); if (!key) { say('This chat no longer exists'); return false; }
      const max = (FR.snap && FR.snap.limits && FR.snap.limits.maxMessage) || 256;
      if (t.length > max) { say('Messages are 1 to ' + max + ' characters'); return false; }
      const nonce = 'n' + Date.now().toString(36) + Math.random().toString(36).slice(2, 6);
      const rq = S.replyTo; S.replyTo = null;
      (FR.hist[key] = FR.hist[key] || []).push({ id: nonce, nonce, from: FR.meU, text: t, at: Date.now(), st: 'pending', replyTo: rq ? { n: rq.n, text: rq.t } : null });
      redraw(key); S.chatDraft = ''; S.emojiOpen = false;
      setTimeout(() => { V.chatBottom(); V.focusChat(); }, 0);
      call('friends.send', rq ? { uuid: key, text: t, nonce, replyTo: rq.id } : { uuid: key, text: t, nonce }).then((r) => { if (r && r.ok === false) sentResult({ uuid: key, nonce, ok: false, error: r.error }); },
        () => sentResult({ uuid: key, nonce, ok: false, error: 'offline' }));
    };

    /* requests, remove, block */
    const results = {};
    on('friends.result', (p) => { const f = p && results[p.op]; if (f) f(p); else if (p && !p.ok) say(frErr(p.error)); });
    results.request = (p) => { if (!p.ok) say(frErr(p.error, p.name)); else say(p.friends || p.already === 'friends' ? 'You and ' + p.name + ' are friends' : p.already === 'pending' ? 'You already asked ' + p.name : 'Friend request sent to ' + p.name); refreshSnap(); };
    results.accept = (p) => { say(p.ok ? 'You and ' + nameOf(p.uuid) + ' are friends' : frErr(p.error)); refreshSnap(); };
    results.decline = (p) => { if (!p.ok) say(frErr(p.error)); refreshSnap(); };
    results.cancel = (p) => { say(p.ok ? 'Request to ' + nameOf(p.uuid) + ' cancelled' : frErr(p.error)); refreshSnap(); };
    results.remove = (p) => { say(p.ok ? nameOf(p.uuid) + ' is no longer your friend' : frErr(p.error)); refreshSnap(); };
    results.block = (p) => { say(p.ok ? nameOf(p.uuid) + ' is blocked' : frErr(p.error)); refreshSnap(); };
    results.unblock = (p) => { say(p.ok ? 'Unblocked ' + nameOf(p.uuid) : frErr(p.error)); refreshSnap(); };
    const act = (op, uuid) => call('friends.act', { op, uuid }).then((r) => { if (r && r.ok === false) say(frErr(r.error)); }, () => say(frErr('offline')));
    ACT.fradd = () => {
      const box = document.getElementById('fradd'), n = ((box && box.value) || '').trim();
      if (!n) { if (box) box.focus(); return false; }
      if (!/^[A-Za-z0-9_]{3,16}$/.test(n)) { say(frErr('bad_name')); return false; }
      if (box) box.value = '';
      call('friends.request', { name: n }).then((r) => { if (r && r.ok === false) say(frErr(r.error, n)); }, () => say(frErr('offline')));
      return false;
    };
    document.addEventListener('keydown', (e) => { if (e.key === 'Enter' && e.target && e.target.id === 'fradd') { e.preventDefault(); ACT.fradd(); } });
    /* A developer opens a chat with anyone on Sour Client by name (the Message button,
       shown only when the snapshot says canMessageAnyone). friends.rs friends.chat -> POST /friends/chats, answered as
       friends.result {op: 'chat', ok, name, uuid}; the chat then opens like any other. */
    ACT.frmsg = () => {
      const box = document.getElementById('fradd'), n = ((box && box.value) || '').trim();
      if (!n) { if (box) box.focus(); return false; }
      if (!/^[A-Za-z0-9_]{3,16}$/.test(n)) { say(frErr('bad_name')); return false; }
      call('friends.chat', { name: n }).then((r) => { if (r && r.ok === false) say(frErr(r.error, n)); }, () => say(frErr('offline')));
      return false;
    };
    results.chat = (p) => {
      if (!p.ok || !p.uuid) { say(frErr(p.error || 'offline', p.name)); return; }
      const box = document.getElementById('fradd'); if (box) box.value = '';
      FR.byUuid[p.uuid] = Object.assign(FR.byUuid[p.uuid] || {}, { uuid: p.uuid, name: p.name });
      ACT.chat(p.name); render();
      refreshSnap().then(() => { if (!uuidOf(p.name)) FR.byUuid[p.uuid] = { uuid: p.uuid, name: p.name }; });
    };
    ACT.frreq = (v, el) => { const u = (FR.snap.incoming || []).find((x) => x.name === v); if (!u) return; S.frReqs = S.frReqs.filter((n) => n !== v); act(el.dataset.x ? 'accept' : 'decline', u.uuid); };
    ACT.frcancel = (v) => { const u = (FR.snap.outgoing || []).find((x) => x.name === v); if (u) act('cancel', u.uuid); return false; };
    ACT.dofr = () => { const { k, x } = S.dialog, u = uuidOf(x); V.closeDlg(() => { S.chatWith = null; render(); }); if (u) act(k === 'block' ? 'block' : k === 'close' ? 'close' : 'remove', u); return false; };
    results.close = (p) => { say(p.ok ? 'Chat deleted' : frErr(p.error)); refreshSnap(); };
    ACT.frreqto = (v) => { S.menu = null; S.chatMenu = false; call('friends.request', { name: v }).then((r) => { if (r && r.ok === false) say(frErr(r.error, v)); }, () => say(frErr('offline'))); };
    ACT.unblock = (v) => { const u = (FR.snap.blocked || []).find((x) => x.name === v); if (u) act('unblock', u.uuid); return false; };

    /* friends settings */
    ACT.frset = (k) => {
      if (!['allowRequests', 'showServer', 'appearOffline'].includes(k)) return false;
      S.frSet[k] = !S.frSet[k];
      call('friends.settings', { settings: { [k]: S.frSet[k] } }).then((r) => { if (r && r.ok === false) { S.frSet[k] = !S.frSet[k]; say(frErr(r.error)); } }, () => { S.frSet[k] = !S.frSet[k]; say(frErr('offline')); });
    };
    results.settings = (p) => { if (p.ok && p.settings) S.frSet = Object.assign({}, S.frSet, p.settings); else if (!p.ok) { say(frErr(p.error)); refreshSnap(); } render(); };

    /* groups */
    const group = (body) => call('friends.group', body).then((r) => { if (r && r.ok === false) say(frErr(r.error)); }, () => say(frErr('offline')));
    let wantOpen = false;
    ACT.grpmake = () => {
      const pick = S.grpPick.slice(), uuids = pick.map(uuidOf).filter(Boolean);
      if (!uuids.length) return false;
      if (S.grpAdd) { const g = groupOf(S.grpAdd); uuids.forEach((u) => group({ op: 'add', group: 'g:' + g.id, uuid: u })); S.frView = null; S.grpPick = []; say('Adding ' + pick.join(', ')); return; }
      wantOpen = true; group({ op: 'create', members: uuids, name: S.grpName.trim() }); S.frView = null; S.grpPick = []; say('Making the group…');
    };
    results.group = (p) => {
      if (!p.ok) { wantOpen = false; say(frErr(p.error)); refreshSnap(); return; }
      if (p.groupOp === 'create' && p.group && wantOpen) { wantOpen = false; refreshSnap().then(() => { if (groupOf(p.group.id)) { ACT.grpopen(p.group.id); render(); } }); return; }
      if (p.groupOp === 'leave') say('You left the group');
      else if (p.groupOp === 'delete') say('Group deleted');
      else if (p.groupOp === 'rename') render();
      else if (p.groupOp === 'icon') render();
      refreshSnap();
    };
    ACT.dogrprename = () => { const g = groupOf(S.dialog.x), n = ((document.getElementById('grpren') || {}).value || '').trim(); if (V.grpRenameErr(g, n) !== null) return false; V.closeDlg(); group({ op: 'rename', group: 'g:' + g.id, name: n }); return false; };
    V.HOOK.grpIcon = (g, icon) => group({ op: 'icon', group: 'g:' + g.id, icon });
    ACT.dogrpdel = () => { const g = groupOf(S.dialog.x); V.closeDlg(() => { S.chatGroup = null; render(); }); if (g) group({ op: 'delete', group: 'g:' + g.id }); return false; };
    ACT.dogrpleave = () => { const g = groupOf(S.dialog.x); V.closeDlg(() => { S.chatGroup = null; render(); }); if (g) group({ op: 'leave', group: 'g:' + g.id }); return false; };

    /* reporting a chat (the drawer's Report chat… and the top bar's Report a chat) */
    ACT.rpsend = () => {
      const d = S.dialog, g = d.grp && groupOf(d.grp), also = d.also == null ? !g : d.also;
      const reasons = (FR.snap && FR.snap.reportReasons) || [];
      const key = g ? 'g:' + g.id : uuidOf(d.dm), member = g ? ((g.mu || []).find((m) => m.name === d.who) || {}).uuid : null;
      if (!key || d.r == null || (g && !member)) return false;
      const notes = ((document.getElementById('frrpnotes') || {}).value || '').trim();
      const body = { uuid: key, reason: reasons[d.r] || 'other', notes, block: also };
      if (g) body.member = member;
      V.closeDlg(() => { if (also && !g && S.chatWith === d.dm) S.chatWith = null; if (also && g && S.chatGroup === g.id) S.chatGroup = null; render(); });
      call('friends.report', body).then((r) => { if (r && r.ok === false) say(frErr(r.error)); }, () => say(frErr('offline')));
      return false;
    };
    results.report = (p) => {
      if (!p.ok) { say(frErr(p.error)); return; }
      say(p.duplicate ? 'You’ve already reported this chat' : p.blocked ? 'Report sent · ' + nameOf(p.uuid) + ' is blocked' : 'Report sent. Staff will reply in your ticket centre.');
      refreshSnap();
    };

    /* what app.js asks for */
    window.LIVE_FR = {
      dev: () => !!(FR.snap && FR.snap.canMessageAnyone),
      pending: (n) => (FR.snap && FR.snap.outgoing || []).some((x) => x.name === n),
      peer: (n) => { const u = uuidOf(n); return u ? { n, uuid: u, st: (FR.snap.blocked || []).some((x) => x.uuid === u) ? 'Blocked' : 'Not on your friends list', on: 0 } : null; },
      dmSeen: (n) => { const u = uuidOf(n), at = u ? lastMineAt(u) : 0; if (!at) return 'Sending…'; return (FR.theirRead[u] || 0) >= at ? 'Seen' : 'Sent ' + hhmm(at); },
      blockedLine: (n) => { const u = (FR.snap && FR.snap.blocked || []).find((x) => x.name === n); return u && (u.at || u.since) ? 'Blocked ' + ago(u.at || u.since).toLowerCase() : 'Blocked'; },
      days: () => (FR.snap && FR.snap.limits && FR.snap.limits.retentionDays) || 30,
      // unread DMs from people who are not friends (friends' unread rides D.friends, groups ride S.grps)
      strangerUnread: () => {
        const s = FR.snap; if (!s) return 0;
        const friendU = new Set((s.friends || []).map((f) => f.uuid));
        return (s.chats || []).filter((c) => !friendU.has(c.uuid)).reduce((t, c) => t + (c.unread || 0), 0);
      },
      extra: (sec) => {
        const s = FR.snap; if (!s) return '';
        const friendU = new Set((s.friends || []).map((f) => f.uuid));
        const chats = (s.chats || []).filter((c) => !friendU.has(c.uuid));
        const out = s.outgoing || [];
        return (chats.length ? sec('Chats', chats.length) + chats.map((c) => `<button class="fr" data-a="chat" data-v="${esc(c.name)}" data-ctx="frrow" data-id="n:${esc(c.name)}">${V.head(c.name)}<span class="t"><b>${esc(c.name)}</b><span>${c.lastMessageAt ? 'Last message ' + esc(ago(c.lastMessageAt).toLowerCase()) : 'Direct messages'}</span></span>${c.unread ? `<span class="ubadge">${c.unread}</span>` : V.ic('chat', 16)}</button>`).join('') : '')
          + (out.length ? sec('Sent requests', out.length) + out.map((x) => `<div class="fr" style="cursor:default">${V.head(x.name)}<span class="t"><b>${esc(x.name)}</b><span>Waiting for them to accept</span></span><button class="btn sm ghost" data-a="frcancel" data-v="${esc(x.name)}">Cancel</button></div>`).join('') : '');
      },
    };
    // the prototype's sample groups, requests and blocked list go before the first snapshot lands
    S.grps = []; S.frReqs = []; S.blocked = []; S.chats = {};
    window.V2_READY.then(() => refreshSnap());
    }
    { // Settings: its own block
    /* ---- Settings (settings.rs settings.data/set, modlocal.rs mods.policy.get/set on the global policy, privacy.rs
       privacy.get/save, notifs.rs notifs.prefs, appearance.rs browse). app.js hands each section's
       HTML to LIVE_SET[sec] and draws what comes back. Every row has a Rust reader; a row with no function is
       hidden, never inert. The look (background, glass sliders, accent) is this UI's own and is kept in storage. */
    const { esc, ic } = V;
    const SD = { data: null, pol: null, priv: null, nt: null, look: null, perf: null };
    let setAsked = 0;
    const SITE = 'https://sourclient.com/';
    const fail = (e) => String((e && e.message) || e || 'Something went wrong').replace(/^\d{3}: /, '');
    const togOf = (key) => (SD.data && Array.isArray(SD.data.toggles) ? SD.data.toggles.find((t) => t.key === key) : null);
    const syncPrefs = () => { const m = togOf('multiInstance'); if (m) S.prefs.multi = !!m.on; };
    const loadSet = () => {
      setAsked = Date.now();
      call('settings.data').then((r) => { SD.data = r || {}; syncPrefs(); render(); }, (e) => { SD.data = { error: fail(e) }; render(); });
      call('mods.policy.get').then((r) => { SD.pol = r || {}; render(); }, () => { SD.pol = { error: 1 }; render(); });
      soft(call('privacy.get'));
      perfLoad();
      soft(call('notifs.get'));
      soft(call('discord.link.status'));
      call('appearance.data').then((r) => { SD.look = r || {}; render(); }, () => {});
    };
    on('privacy', (p) => {
      if (!p || (p.call && p.call !== 'privacy.get' && p.call !== 'privacy.save')) return;
      if (p.ok === false || p.error) { if (p.call === 'privacy.save') say(p.error || 'Couldn’t save your profile settings'); SD.priv = SD.priv || { error: p.error || 'Couldn’t read your profile settings' }; render(); return; }
      if (p.hidden === undefined) return;
      SD.priv = { on: !p.hidden, playtime: p.showPlaytime !== false, plan: p.showPlan !== false, cosmetics: p.showCosmetics !== false, joined: p.showJoined !== false };
      if (S.ob == null) S.pub = Object.assign({}, SD.priv);
      render();
    });
    /* Performance data (perfshare.rs perf.get / perf.set). The popup saves "no" as it OPENS, so closing it any way but
       Share leaves sharing off and it is not asked again. It waits for an existing player's Home with nothing else up:
       never during setup or the tour, over another dialog, or while a game starts or runs. */
    const perfLoad = () => call('perf.get').then((r) => { SD.perf = r || {}; render(); return r; }, (e) => { SD.perf = { error: fail(e) }; render(); });
    const perfSet = (want) => call('perf.set', { on: want }).then(() => { SD.perf = Object.assign({}, SD.perf, { ask: false, on: want }); });
    ACT.perfshare = () => {
      perfSet(true).then(() => V.closeDlg(() => toast('Performance data enabled')), (e) => say('Couldn’t save: ' + fail(e)));
      return false;
    };
    ACT.perftog = () => {
      if (!SD.perf || SD.perf.error) return false;
      const want = !SD.perf.on; SD.perf.on = want;
      perfSet(want).then(render, (e) => { SD.perf.on = !want; say('Couldn’t save: ' + fail(e)); });
    };
    const perfWhen = (t) => { const d = new Date(t), at = d.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' }).toLowerCase(); return (d.toDateString() === new Date().toDateString() ? 'today' : 'on ' + d.toLocaleDateString([], { day: 'numeric', month: 'long' })) + ' at ' + at; };
    ACT.perflast = () => { const l = SD.perf && SD.perf.last; if (!l) return false; openDlg('perfRep', { last: l.reports, sent: perfWhen(l.at) }); };
    let perfNew = false, perfT = null;
    const perfAsk = () => {
      if (S.ob != null || S.tour != null) { perfNew = true; return; }
      if (perfNew || S.page !== 'home' || S.dialog || Object.keys(S.runs || {}).length) return;
      clearInterval(perfT);
      perfSet(false).then(() => { openDlg('perfAsk'); render(); }, () => {});
    };
    window.V2_READY.then(perfLoad).then((r) => { if (r && r.ask) perfT = setInterval(perfAsk, 5000); });
    /* Large or small profile cards: asked once after the update. Setup asks new players, and someone already on small cards has chosen. */
    const cardsT = setInterval(() => {
      if (V.UIP.hsAsked || V.UIP.hsize === 'small') { clearInterval(cardsT); return; }
      if (S.ob != null || S.tour != null || S.page !== 'home' || S.dialog || S.editing || !(D.me && D.me.n) || Object.keys(S.runs || {}).length) return;
      clearInterval(cardsT);
      V.UIP.hsAsked = 1; V.saveUIP();
      openDlg('homeCards'); render();
    }, 4000);
    on('notifs', (p) => { if (p && p.prefs) { SD.nt = Object.assign({}, p.prefs); render(); } });
    // settings.selectJava answers by push once the picker closes
    on('settings', (p) => { if (p && Array.isArray(p.toggles)) { const b = Object.assign({}, p); delete b.type; SD.data = b; render(); } });
    /* Launcher size (appearance.rs uiScale). Kept by Rust, applied here at start. */
    const applyScale = (v) => {
      const pct = parseInt(String(v || '100'), 10) || 100;
      if (Math.round((window.UI_SCALE || 1) * 100) === pct) return;
      window.UI_SCALE = pct / 100; window.dispatchEvent(new Event('resize'));
    };
    window.V2_READY.then(() => soft(call('appearance.data'))).then((r) => { if (r) { SD.look = Object.assign({}, SD.look, r); applyScale(r.uiScale); } });
    document.addEventListener('change', (e) => {
      const t = e.target; if (!t || !t.dataset || t.dataset.set !== 'uiScale') return;
      const v = t.value; applyScale(v);
      call('appearance.set', { key: 'uiScale', value: v }).then((r) => { if (r && r.uiScale) { SD.look = Object.assign({}, SD.look, r); applyScale(r.uiScale); } render(); }, (er) => say('Couldn’t save: ' + fail(er)));
    });
    ACT.dorestoreall = () => {
      V.closeDlg(() => Promise.all([call('settings.reset'), call('appearance.reset')]).then(() => {
        applyScale(100); loadSet(); ACT.dorestore(); toast('Settings restored to default');
      }, (e) => say('Couldn’t restore: ' + fail(e))));
      return false;
    };
    ACT.setjava = () => { soft(call('settings.selectJava')); return false; };
    ACT.setjavaauto = () => { if (SD.data) SD.data.javaPath = 'java'; setData('javaPath', 'java').then(render); return false; };
    on('appearance', (p) => {
      const b = Object.assign({}, p); delete b.type; SD.look = b;
      if (b.added) { ACT.setart(b.profile, { dataset: { x: 'up:' + b.added } }); render(); return; }
      if (b.backgroundPath) { S.bg = 'custom'; S.bgUrl = assetUrl(b.backgroundPath); saveLook(); render(); }
      render();
    });

    /* the look */
    const LOOK = ['bg', 'frost', 'fblur', 'tint', 'vig', 'dim', 'bgblur', 'accent', 'bgUrl'];
    const assetUrl = (path) => window.__TAURI__.core.convertFileSrc(path).replace(/[()']/g, (c) => '%' + c.charCodeAt(0).toString(16));   // these three would end a CSS url(). The address differs between Windows and Mac/Linux
    window.LIVE_UPURL = assetUrl;
    window.LIVE_BGS = () => ((SD.look && SD.look.gallery) || []).map((g) => ({ k: g.path, n: g.name.replace(/\.[a-z]+$/i, ''), url: assetUrl(g.path) }));
    // The file is the launcher's own copy, so the picture the person picked stays where it is.
    ACT.updel = (path) => {
      call('appearance.deleteBackground', { path }).then((r) => {
        if (r && r.error) { toast(r.error, true); return; }
        SD.look = Object.assign({}, SD.look, r);
        if (S.bg === 'custom' && S.bgUrl === assetUrl(path)) { S.bg = 'profile'; S.bgUrl = null; saveLook(); }
        const art = V.UIP.art || {}; Object.keys(art).forEach((id) => { if (art[id] === 'up:' + path) delete art[id]; }); V.saveUIP();
        render();
      }, (e) => say('Couldn’t remove: ' + fail(e)));
      return false;
    };
    const saveLook = () => { const o = { v16: 1 }; LOOK.forEach((k) => { o[k] = S[k]; }); if (wantCustomBg) { o.bg = 'custom'; o.bgUrl = null; } store.set('look', o); };
    (() => { const o = store.get('look', null); if (o) LOOK.forEach((k) => { if (o[k] !== undefined) S[k] = o[k]; }); if (o && !o.v16 && S.bg === 'autumn') S.bg = 'profile'; if (!['profile', 'autumn', 'custom'].includes(S.bg)) S.bg = 'profile'; if (S.bg !== 'custom') S.bgUrl = null; if (String(S.accent).toUpperCase() === '#2FC24A') S.accent = '#087815'; })();
    // appearance.data is what lets the page read the picture's folder (asset scope), so ask it at start too
    // A saved custom background is only shown once the launcher knows the player is Gold - and at start it does NOT know yet
    // (the Gold check lands a moment after the page). This used to fall back to Autumn AND SAVE it on that first
    // "not Gold" answer, so a Gold player's background was wiped on every restart. Now the
    // fallback is shown but never saved, and it asks again once the account has loaded and on every account change.
    let wantCustomBg = S.bg === 'custom';
    if (wantCustomBg) { S.bg = 'profile'; S.bgUrl = null; }
    const tryCustomBg = () => {
      if (!wantCustomBg) return;
      soft(call('appearance.data')).then((r) => {
        if (!r || !wantCustomBg) return;
        SD.look = r;
        if (r.backgroundPath && r.gold !== false) { wantCustomBg = false; S.bg = 'custom'; S.bgUrl = assetUrl(r.backgroundPath); render(); }
      });
    };
    window.V2_READY.then(tryCustomBg);
    window.__sourBgRecheck = tryCustomBg; // the account code lives in another scope
    document.addEventListener('change', (e) => { const t = e.target; if (t && t.dataset && (t.dataset.in === 'ap' || t.dataset.in === 'accentc')) { saveLook(); if (t.dataset.in === 'accentc') render(); } });
    const origBg = ACT.bg, origAccent = ACT.accent, origRestore = ACT.dorestore;
    ACT.bg = (v, el, e) => { wantCustomBg = false; if (v === 'custom') {
        const p = el.dataset.x;
        call('appearance.selectBackground', { path: p }).then((r) => { if (r && r.error) { toast(r.error, true); return; } SD.look = Object.assign({}, SD.look, r); S.bg = 'custom'; S.bgUrl = assetUrl(p); saveLook(); render(); }, (er) => say('Couldn’t save: ' + fail(er)));
        return false;
      } const r = origBg(v, el, e); S.bgUrl = null; saveLook(); return r; };
    ACT.accent = (v, el, e) => { const r = origAccent(v, el, e); saveLook(); return r; };
    ACT.dorestore = (v, el, e) => { wantCustomBg = false; const r = origRestore(v, el, e); S.bgUrl = null; saveLook(); return r; };
    ACT.setbgpick = () => { if (!V.gold()) { openDlg('goldUpsell', { why: 'background' }); return; } soft(call('appearance.browse')); return false; };

    /* writes */
    ACT.setopen = (url) => { soft(call('shell.open', { url })); return false; };
    // The launch dialog's "Run both" / "Always allow this": the real setting, so Rust lets the second game start.
    V.HOOK.setMulti = (want) => call('settings.set', { key: 'multiInstance', value: !!want }).then((r) => {
      if (r && Array.isArray(r.toggles)) { SD.data = r; syncPrefs(); } else S.prefs.multi = !!want;
      if (want && !S.prefs.multi) throw 'Playing several games at once needs Sour Gold';
    }, (e) => { throw 'Couldn’t save: ' + fail(e); });
    ACT.settog = (key) => {
      const t = togOf(key); if (!t) return false;
      if (t.locked) { openDlg('goldUpsell', { why: 'multi' }); return; }
      const want = !t.on; t.on = want;
      call('settings.set', { key, value: want }).then((r) => {
        if (r && Array.isArray(r.toggles)) { SD.data = r; syncPrefs(); }
        const now = togOf(key);
        if (key === 'startOnBoot' && now && now.on !== want) say('Windows couldn’t apply that setting. Try again.');
        render();
      }, (e) => { t.on = !want; say('Couldn’t save: ' + fail(e)); });
    };
    const tell = (m) => { toast(m); render(); };
    const setData = (key, value) => call('settings.set', { key, value }).then((r) => { if (r && Array.isArray(r.toggles)) SD.data = r; render(); }, (e) => { tell('Couldn’t save: ' + fail(e)); render(); });
    ACT.setlog = () => { if (!SD.data || SD.data.error) return false; SD.data.showGameLog = !SD.data.showGameLog; setData('showGameLogConsole', SD.data.showGameLog); };
    ACT.setrepair = (v) => {
      if (!SD.data || SD.data.error) return false;
      const on = v === '1'; SD.data.repairNext = on;
      setData('repairNext', on);
    };
    document.addEventListener('change', (e) => {
      if (e.target && e.target.id === 'dmem') { const gb = Number(e.target.value) || 4; if (SD.data) SD.data.defaultRamMb = gb * 1024; setData('defaultRamMb', gb * 1024); return; }
    });
    document.addEventListener('change', (e) => {
      const t = e.target; if (!t || !t.dataset || t.dataset.set !== 'launchAction') return;
      const v = t.value; if (SD.data) SD.data.launchAction = v;
      call('settings.set', { key: 'launchAction', value: v }).then((r) => { if (r && r.toggles) SD.data = r; render(); }, (er) => say('Couldn’t save: ' + fail(er)));
    });
    const setPolicy = (body) => call('mods.policy.set', body).then((r) => { if (r) SD.pol = r; render(); }, (e) => { say('Couldn’t save: ' + fail(e)); call('mods.policy.get').then((r) => { SD.pol = r; render(); }, () => {}); });
    ACT.modupd = (v) => { if (!SD.pol || SD.pol.error) return false; SD.pol.updates = v; S.prefs.modUpd = v; setPolicy({ updates: v }); };
    ACT.setpol = (k) => { if (!SD.pol || SD.pol.error) return false; SD.pol[k] = !SD.pol[k]; setPolicy({ [k]: SD.pol[k] }); };
    ACT.setpub = (k) => {
      if (!SD.priv || SD.priv.error) return false;
      SD.priv[k] = !SD.priv[k]; S.pub = Object.assign({}, SD.priv);
      const p = SD.priv;
      soft(call('privacy.save', { hidden: !p.on, showPlaytime: !!p.playtime, showPlan: !!p.plan, showCosmetics: !!p.cosmetics, showJoined: !!p.joined }));
    };
    ACT.setnt = (k) => {
      if (!SD.nt) return false;
      SD.nt[k] = SD.nt[k] === false;
      call('notifs.prefs', { prefs: { [k]: SD.nt[k] } }).catch((e) => { SD.nt[k] = !SD.nt[k]; say('Couldn’t save: ' + fail(e)); });
    };

    /* drawing */
    const tog = (on, a, v, label, extra) => `<button class="tog ${on ? 'on' : ''}" data-a="${a}" data-v="${v}" aria-label="${esc(label)}"${extra || ''}></button>`;
    const row = (label, hint, ctl) => `<div class="kv"><span class="t"><b>${label}</b><span>${hint}</span></span>${ctl}</div>`;
    const box = (title, sub, body) => `<div class="sbox frost"><div class="sbox-h"><h3>${title}</h3>${sub ? `<p>${sub}</p>` : ''}</div>${body}</div>`;
    const loading = (x) => `<div class="kv"><span class="t"><span>${x && x.error ? esc(typeof x.error === 'string' ? x.error : 'Couldn’t read these settings.') : 'Loading…'}</span></span></div>`;
    const stog = (key, label, hint) => { const t = togOf(key); if (!t) return ''; return row(label || esc(t.label), hint || esc(t.hint), `<span style="display:flex;align-items:center;gap:8px">${t.locked ? '<span class="pill g">Sour Gold</span>' : ''}${tog(t.on && !t.locked, 'settog', key, label || t.label)}</span>`); };
    const ver = () => (SD.data && SD.data.version) || (window.LIVE_UPD && window.LIVE_UPD.ver) || '';
    const isLifetime = () => !!(D.me && D.me.tier === 'developer');

    const SECTIONS = {
      account: () => {
        const me = D.me && D.me.n, acc = D.accounts || [];
        return box('Accounts on this ' + window.PCW, 'Switch from the account menu at the top right.', `${acc.map((a) => `<div class="kv"><span style="display:flex;align-items:center;gap:12px">${V.head(a.n, 'acc-h')}<span class="t"><b>${esc(a.n)}${a.n === me ? ' <span class="pill z" style="height:18px">Playing as</span>' : ''}</b><span style="${a.gold ? 'color:var(--gold)' : ''}">${esc(a.sub)}</span></span></span><button class="btn sm ghost" data-a="dlg" data-v="signout" data-x="${esc(a.n)}">Sign out</button></div>`).join('') || '<div class="kv"><span class="t"><span>No Microsoft account on this PC yet.</span></span></div>'}
          <div style="padding:12px 18px 16px"><button class="btn" data-a="dlg" data-v="signin" data-x="add">${ic('plus', 15, 2.3)}Add account</button></div>`)
          + (me ? box('Your sourclient.com account', `Linked to ${esc(me)}. Cosmetics, friends and playtime are saved to this account.`, `<div style="padding:8px 18px 16px;display:flex;gap:8px"><button class="btn" data-a="setopen" data-v="${SITE}account.html">Account page ${ic('ext', 14)}</button></div>`) : '')
          + (me && window.LIVE_DC && window.LIVE_DC.linked ? box('Discord', 'Syncs your roles to Discord.', row(esc(window.LIVE_DC.name || window.LIVE_DC.user || 'Linked'), window.LIVE_DC.user ? '@' + esc(window.LIVE_DC.user) : '', '<button class="btn sm ghost" data-a="dlg" data-v="dcunlink">Unlink</button>')) : '');
      },
      gold: (main) => {
        let h = main.replace(/data-a="toast" data-v="Opens your plan on sourclient\.com"/, `data-a="setopen" data-v="${SITE}account.html"`);
        return h;
      },
      launcher: (main) => {
        const d = SD.data;
        if (!d || d.error) return box('Launcher', '', loading(d));
        const verRow = (main.match(/<div class="kv"><span class="t"><b>Version[\s\S]*?<\/button><\/div>/) || [''])[0];
        return box('Launcher', '', `${stog('startOnBoot', 'Start with Windows', 'Open Sour Client when you sign in to Windows')}
          ${row('While you play', 'What the launcher does when the game starts', `<select class="sel-in" data-set="launchAction">${(d.launchActions || []).map((o) => `<option ${d.launchAction === o ? 'selected' : ''}>${esc(o)}</option>`).join('')}</select>`)}
          ${stog('autoUpdateLauncher', 'Update automatically', 'Install new launcher builds when Sour Client starts')}${stog('discordRpc', 'Discord status', 'Show your server and profile on Discord')}
          ${V.railRow()}
          ${row('Launcher size', 'Makes everything in the launcher bigger or smaller', `<select class="sel-in" data-set="uiScale">${((SD.look && SD.look.uiScales) || ['90%', '100%', '110%', '125%', '140%']).map((o) => `<option ${((SD.look && SD.look.uiScale) || '100%') === o ? 'selected' : ''}>${esc(o)}</option>`).join('')}</select>`)}${verRow}${window.LIVE_CL && window.LIVE_CL.has() ? row('Changelog', 'What changed in every version', `<button class="btn sm" data-a="changelog">${ic('list', 14)}Open</button>`) : ''}
          ${row('Restore every setting', 'Resets launcher, game and appearance settings to default', `<button class="btn sm ghost" data-a="dlg" data-v="restoreAll">${ic('reset', 14)}Restore</button>`)}`);
      },
      game: () => {
        const d = SD.data, pol = SD.pol;
        const gb = d && d.defaultRamMb ? d.defaultRamMb / 1024 : 4, gbPct = ((gb - 2) / 10) * 100;
        const games = !d || d.error ? loading(d) : `<div class="kv" style="grid-template-columns:1fr"><div class="slab"><label for="dmem">Default memory for new profiles</label><output id="dmemo">${gb} GB</output><input id="dmem" type="range" class="range" min="2" max="12" step="0.5" value="${gb}" style="--p:${gbPct}%" data-in="dmem"></div></div>
          ${stog('multiInstance', 'Run more than one game', 'Lets you open two profiles at once')}${stog('verifyOnLaunch', 'Check every file before launch', 'Checks every game file before launch. When off, only new or changed files are checked')}
          ${row('Repair game files', d.repairNext ? 'Every Minecraft file will be checked on your next launch and damaged ones downloaded again' : 'Checks every Minecraft file on your next launch and re-downloads damaged ones', d.repairNext ? '<span class="pill" style="margin-right:4px">Next launch</span><button class="btn sm" data-a="setrepair" data-v="0">Cancel</button>' : '<button class="btn sm" data-a="setrepair" data-v="1">Repair on next launch</button>')}
          ${row('Show the game log', 'Opens a live log window beside the game', tog(!!d.showGameLog, 'setlog', '', 'Show the game log'))}
          ${(() => { const own = d.javaPath && String(d.javaPath).trim().toLowerCase() !== 'java';
            return row('Java', (own ? esc(d.javaPath) : 'Automatic') + (d.javaNotice ? ` · ${esc(d.javaNotice)}` : ''),
              `<span style="display:flex;gap:6px">${own ? `<button class="btn sm ghost" data-a="setjavaauto">Automatic</button>` : ''}<button class="btn sm" data-a="setjava">${ic('folder', 14)}${own ? 'Change' : 'Choose a Java'}</button></span>`); })()}`;
        const up = pol && !pol.error ? pol.updates || 'auto' : null;
        const mods = !pol || pol.error ? loading(pol && { error: 'Couldn’t read the mod settings.' }) : `${row('Mod updates', up === 'auto' ? 'Installs updates before the game starts' : up === 'ask' ? 'Shows available updates before the game starts' : 'Updates are installed from the Mods tab', `<div class="seg" style="padding:2px">${[['auto', 'Automatic'], ['ask', 'Ask first'], ['off', 'Manual']].map(([k, n]) => `<button class="${up === k ? 'on' : ''}" style="padding:4px 10px" data-a="modupd" data-v="${k}">${n}</button>`).join('')}</div>`)}
          ${row('Fix broken mods', 'Repairs damaged files, adds missing dependencies and disables mods that crash the game', tog(pol.fix !== false, 'setpol', 'fix', 'Fix broken mods'))}
          ${row('Back up before changing a mod', 'Old files are kept in the profile’s Backups folder for 30 days', tog(pol.backup !== false, 'setpol', 'backup', 'Back up before changing a mod'))}`;
        return box('Every profile', 'Each profile can change memory and window size on its Settings tab.', games)
          + box('Mods', 'Updates mods from Modrinth and CurseForge, including ones you added yourself. Each profile can change this on its Mods tab.', mods);
      },
      privacy: () => {
        const p = SD.priv, q = SD.perf;
        const perf = box('Performance data', 'Helps us improve performance in future updates. Your name, chat and servers aren’t included.', !q || q.error ? loading(q)
          : row('Share performance data', 'Sends your performance, PC specs and game settings once a week', tog(q.on, 'perftog', '', 'Share performance data'))
            + row('Last report', q.last ? 'Sent ' + perfWhen(q.last.at) : 'Nothing has been sent', `<button class="btn sm ghost" ${q.last ? '' : 'disabled'} data-a="perflast">View</button>`));
        if (!(D.me && D.me.n)) return box('Your public profile', 'Sign in to set up your public profile.', '') + perf;
        return box('Your public profile', 'Choose what the players page on sourclient.com shows about you.', !p || p.error ? loading(p)
          : [['on', 'Appear on the players page', 'Players can find you by name'], ['playtime', 'Playtime', 'Hours you have played'], ['plan', 'Plan', 'Free or Sour Gold'], ['cosmetics', 'Cosmetics', 'What you own and wear'], ['joined', 'Join date', 'When you first played']]
            .map(([k, n, h]) => row(n, h, tog(p[k], 'setpub', k, n, k !== 'on' && !p.on ? ' disabled style="opacity:.45"' : ''))).join('')) + perf;
      },
      notifications: () => {
        const n = SD.nt;
        if (!(D.me && D.me.n)) return box('Notifications', 'Sign in to manage notifications.', '');
        return box('Notifications', 'What shows in notifications.', !n ? loading(null)
          : [['friend_request', 'Friend requests', 'Someone asks to be your friend'], ['friend', 'Friends', 'Someone accepts your friend request'], ['creator', 'Creator Program', 'Application results and anything about your creator code'], ['announcement', 'Announcements', 'News and updates from Sour Client'], ['cards', 'Pop-ups', 'Shows new notifications while the launcher is open']]
            .map(([k, l, h]) => row(l, h, tog(n[k] !== false, 'setnt', k, l))).join(''));
      },
      about: (main) => main.replace(/Sour Client 1\.1\.13<\/h3>/, `Sour Client ${esc(ver())}</h3>`)
        .replace('data-a="toast" data-v="Opens Terms of Use"', `data-a="setopen" data-v="${SITE}terms.html"`)
        .replace('data-a="toast" data-v="Opens Privacy Policy"', `data-a="setopen" data-v="${SITE}privacy.html"`)
        .replace('data-a="toast" data-v="Opens third party notices"', `data-a="setopen" data-v="${SITE}third-party.html"`),
    };
    window.LIVE_SET = {};
    Object.keys(SECTIONS).forEach((k) => { window.LIVE_SET[k] = (main) => { if (!setAsked || Date.now() - setAsked > 30000) loadSet(); return SECTIONS[k](main); }; });
    window.LIVE_SET.goldPill = () => (isLifetime() || (window.LIVE_PLAN || {}).lifetime ? 'Lifetime' : 'Active');
    }
    // Thumbnails are made after the list (a few thousand files): they arrive in batches, so draw at most ~3x a second.
    let thumbTimer = 0;
    on('screenshots.thumbs', (p) => {
      const t = (p && p.thumbs) || {};
      D.shots.forEach((s) => { if (t[s[0]]) s[3] = t[s[0]]; });
      if (!thumbTimer) thumbTimer = setTimeout(() => { thumbTimer = 0; render(); }, 300);
    });
    on('screenshots.adding', (p) => { shotAdd = (p && p.key) || null; store.set('shotHidden', store.get('shotHidden', []).filter((k) => k !== shotAdd)); toast('Adding ' + ((p && p.name) || 'the folder')); render(); });
    const shotSays = (r) => { if (r && (r.error || r.message)) toast(r.error || r.message, true); };
    const shotFail = (e) => toast(String((e && e.message) || e).replace(/^\d{3}: /, ''), true);
    ACT.shotcopy = (v) => { S.menu = null; call('screenshots.copy', { id: v }).then(shotSays, shotFail); };
    ACT.shotreveal = (v) => { S.menu = null; call('screenshots.reveal', { id: v }).then(shotSays, shotFail); };
    ACT.shotopen = (v) => { S.menu = null; call('screenshots.open', { id: v }).then(shotSays, shotFail); };
    // Copy & delete: copies the image, then the file goes to the Recycle Bin
    ACT.shotcopytrash = (v) => {
      S.menu = null;
      const s = D.shots.find((x) => x[0] === v);
      call('screenshots.copyTrash', { id: v }).then((r) => {
        if (r && r.error) { toast(r.error, true); return; }
        D.shots = D.shots.filter((x) => x[0] !== v);
        if (S.dialog && S.dialog.type === 'shot') S.dialog = null;
        toast('Copied ' + (s ? s[1] : 'the screenshot') + ' and moved it to the ' + window.BINW); render();
      }, shotFail);
    };
    // Select mode, Copy and Save to folder: shots.rs puts the files on the clipboard / copies them out.
    ACT.shotcopymany = () => { const ids = S.shotSel || []; if (ids.length) call('screenshots.copyMany', { ids }).then(shotSays, shotFail); return false; };
    ACT.shotexport = () => { const ids = S.shotSel || []; if (ids.length) call('screenshots.export', { ids }).then(shotSays, shotFail); return false; };
    ACT.shotaddfolder = () => { call('screenshots.addFolder').catch(shotFail); return false; };
    ACT.shotdel = (v) => {
      V.closeDlg(() => call('screenshots.trash', { id: v }).then((r) => {
        shotSays(r);
        if (!(r && r.error)) { D.shots = D.shots.filter((s) => s[0] !== v); render(); } // the rescan follows by push
      }, shotFail));
      return false;
    };

    // Select mode: everything picked goes in one call (shots.rs screenshots.trashMany, one rescan after).
    ACT.shotdelmany = () => {
      const ids = S.shotSel || [];
      V.closeDlg(() => call('screenshots.trashMany', { ids }).then((r) => {
        const gone = (r && r.gone) || [];
        D.shots = D.shots.filter((s) => !gone.includes(s[0]));
        S.shotSel = null; shotSays(r); render();
      }, shotFail));
      return false;
    };

    // News: staff Branding stories when set (every launcher), else the launcher's own slides.
    function applyStories(h) {
      const b = h && h.branding;
      const list = b && b.set && Array.isArray(b.stories) && b.stories.length
        ? b.stories.map((x) => ({ tab: x.tab, title: x.title, line: x.line, btn: x.button || 'Open', link: x.link || '' }))
        : ((h && h.promo) || []).map((x) => ({ tab: x.title, title: x.title, line: x.subtitle || '', btn: x.cta || 'Open', link: x.url || '' }));
      if (list.length) { V.STORIES.length = 0; list.forEach((x) => V.STORIES.push(x)); S.story = 0; }
      const ad = b && b.set && Array.isArray(b.ads) && b.ads[0];
      if (ad) Object.assign(V.GOLD_AD, { title: ad.title || V.GOLD_AD.title, line: ad.line || V.GOLD_AD.line, btn: ad.button || V.GOLD_AD.btn });
    }
    on('branding', (p) => { applyStories({ branding: p.branding }); render(); });
    ACT.openurl = (v) => {
      if (!v) return false;
      const url = /^https?:/.test(v) ? v : 'https://' + v;
      call('shell.open', { url }).catch(() => {});
      toast('Opening ' + url.replace(/^https?:\/\//, '').replace(/\/$/, '') + ' in your browser');
      return false;
    };
    // Quick join: app.js quickServers() picks from your own played servers first (D.playedSrv), then common ones.
    // Each row wears the picture the server sent, as the game's Multiplayer list shows it (servers.dat).
    D.srvIcons = {};
    call('home.serverIcons').then((r) => { if (r && r.icons) { D.srvIcons = r.icons; render(); } }, () => {});
    // Quick join's player count, ping and the server's own icon. The rows ask through HOOK.srvWant as they draw; one
    // call a moment later covers every address asked for that has no answer from the last minute.
    D.srvStatus = {};
    const srvAt = {}, srvQ = new Set();
    let srvT = 0;
    HOOK.srvWant = (addr) => {
      const a = String(addr).toLowerCase();
      if (srvAt[a] && Date.now() - srvAt[a] < 60000) return;
      srvAt[a] = Date.now(); srvQ.add(a);
      clearTimeout(srvT);
      srvT = setTimeout(() => {
        const addrs = [...srvQ]; srvQ.clear();
        soft(call('home.serverStatus', { addrs })).then((r) => { if (r && r.servers) { Object.assign(D.srvStatus, r.servers); if (S.page === 'home') render(); } });
      }, 60);
    };
    setInterval(() => { if (S.page === 'home' && document.hasFocus()) render(); }, 61000);
    // ...and your newest singleplayer worlds per profile, re-read when a game closes
    D.worlds = {};
    const loadWorlds = () => call('home.worlds').then((r) => { if (r && r.worlds) { D.worlds = r.worlds; render(); } }, () => {});
    loadWorlds();
    window.__sourWorldsRefresh = loadWorlds;
    on('launch.done', () => setTimeout(loadWorlds, 1000));
    D.news = [];

    /* ---------------- Mods: the installed list (modlocal.rs) and Get mods (modrinth.rs) ---------------- */
    const CAT_NAME = { optimization: 'Performance', utility: 'Utility', decoration: 'Visual', social: 'Social', management: 'Management', library: 'Library',
      adventure: 'Adventure', minigame: 'Minigame', equipment: 'Equipment', storage: 'Storage', 'game-mechanics': 'Game mechanics', transportation: 'Transport',
      worldgen: 'World generation', mobs: 'Mobs', technology: 'Technology', food: 'Food', magic: 'Magic', cursed: 'Cursed', economy: 'Economy' };
    const catName = (c) => CAT_NAME[c] || (c.charAt(0).toUpperCase() + c.slice(1).replace(/-/g, ' '));
    const catId = (n) => Object.keys(CAT_NAME).find((k) => CAT_NAME[k] === n) || n.toLowerCase().replace(/ /g, '-');
    const big = (n) => n >= 1e6 ? (n / 1e6).toFixed(n >= 1e7 ? 0 : 1).replace(/\.0$/, '') + 'M' : n >= 1e3 ? Math.round(n / 1e3) + 'K' : String(n || 0);
    const pm = {}, core = {}, loading = {};
    window.MODS_INST = [];
    // partial = the launcher's disk-only rows, sent before a CurseForge lookup (modlocal.rs list_with): counts and
    // switches are right, titles of CurseForge jars may be file names for a moment, so the shared MODS_INST is left alone.
    function applyInstalled(id, rows, partial) {
      const p = D.profiles.find((x) => x.id === id);
      const list = [], bund = [], libs = [];
      core[id] = null;
      (rows || []).forEach((r) => {
        const n = r.title || r.file || r.key;
        if (r.source === 'core') { core[id] = r.version || ''; return; }
        if (r.source === 'bundled') { (r.toggle ? bund : libs).push({ n, a: r.author || '', icon: r.iconUrl || null, v: r.version || '', on: r.enabled !== false, toggle: r.toggle }); return; }
        const upd = r.update ? (r.update.to || 'Update') : null;
        list.push({ n, v: r.version || '', on: r.enabled !== false, pin: !!r.pinned, file: r.source === 'file', unknown: !r.id, optim: !!r.optimization, pid: r.id || '', key: r.key, path: r.file, src: r.source === 'curseforge' ? 'cf' : r.source === 'modrinth' ? 'mr' : '', upd,
          site: !r.id ? '' : r.source === 'curseforge' ? 'https://www.curseforge.com/projects/' + encodeURIComponent(r.id) : r.source === 'modrinth' ? 'https://modrinth.com/mod/' + encodeURIComponent(r.id) : '' });
        const meta = { n, a: r.author || '', icon: r.iconUrl || null, c: '#56606a', cats: [], cf: r.source === 'curseforge', versions: [{ v: upd || r.version || '', d: '', ch: 'release', deps: 0, log: upd ? logLines(r.update.changelog) : [], mb: 0 }] };
        const at = window.MODS_INST.findIndex((m) => m.n === n);
        if (partial && at >= 0) return;   // the short list knows less; a mod seen for the first time still needs its row
        if (at >= 0) window.MODS_INST[at] = meta; else window.MODS_INST.push(meta);
      });
      pm[id] = list;
      if (p) {
        p.mods = list.length + (core[id] != null ? 1 : 0) + bund.filter((b) => b.on).length;
        // a bundled switch is global for the version, so it shows the same in every profile on it
        V.BUND[p.ver] = bund.map((b) => [b.n, b.a, b.icon, b.v, !b.on]);
        V.BUND_LIB[p.ver] = libs.map((b) => [b.n, b.a, b.icon, b.v]);
        bundKey[p.ver] = Object.fromEntries(bund.map((b) => [b.n, b.toggle]));
        if (S.bund) Object.keys(S.bund).filter((k) => k.startsWith(p.ver + ':')).forEach((k) => delete S.bund[k]);
      }
    }
    const bundKey = {};
    // the profile's own "Mod updates" choice (null = the default from Settings), saved by modlocal.rs
    const tookPolicy = (id, r) => { if (!r) return; const own = (r.own || {}).updates; S.modAutoP = Object.assign({}, S.modAutoP, { [id]: own || null }); render(); };
    const loadPolicy = (id) => { soft(call('mods.policy.get')).then((r) => { if (r && r.updates) S.prefs.modUpd = r.updates; }); return soft(call('mods.policy.get', { profileId: id })).then((r) => tookPolicy(id, r)); };
    const savePolicy = (v) => { const id = S.detail; call('mods.policy.set', { profileId: id, updates: v }).then((r) => tookPolicy(id, r)).catch((e) => { toast(String(e.message || e), true); loadPolicy(id); }); };
    ACT.modautop = (v) => savePolicy(v);
    ACT.modautoclr = () => savePolicy(null);
    // "Ask first": what the check before Play found. A check from the Mods tab says its own result.
    on('mods.updates', (n) => {
      const p = n && D.profiles.find((x) => x.id === n.profileId), k = (n && n.items || []).length;
      if (p && k && (S.modNet || {})[p.id] !== 'checking') toast(`${k} mod ${k === 1 ? 'update' : 'updates'} ready for ${p.name}`);
    });
    const loadInstalled = (id) => {
      if (loading[id]) return loading[id];
      if (S.modAutoP === undefined || !(id in S.modAutoP)) loadPolicy(id);
      loading[id] = soft(call('mods.installed', { profileId: id })).then((rows) => { delete loading[id]; if (Array.isArray(rows)) { applyInstalled(id, rows); render(); } });
      return loading[id];
    };
    window.LIVE_PM = (p) => { if (!pm[p.id]) { loadInstalled(p.id); return []; } return pm[p.id]; };
    // the core jar only shows in the list once a launch has put it there; it is the launcher's own version either way
    window.LIVE_CORE = (p) => core[p.id] || launcherVersion;
    on('mods.installed', (p) => { if (p.partial && !loading[p.profileId]) return; applyInstalled(p.profileId, p.rows, p.partial); render(); });
    on('mods.progress', (p) => {
      const n = S.instBusy; if (!n) return;
      S.instP = S.instP || {}; S.instP[n] = { done: p.done, total: p.total, current: p.current };
      render();
    });
    const rowOf = (n) => (pm[S.detail] || []).find((r) => r.n === n);

    // What the browser is on: mods, or resource packs (`kind`, modrinth.rs target_for).
    const kindNow = () => (V.mbPack() ? { kind: 'resourcepack' } : {});
    const packCat = (c) => (c === 'gui' ? 'GUI' : c.charAt(0).toUpperCase() + c.slice(1).replace(/-(?=\w)/g, ' '));
    const catAsk = (n) => (V.mbPack() ? n.toLowerCase().replace(/ /g, '-') : V.mbF().src === 'cf' ? ((cfCats || []).find((c) => c.name === n) || {}).id || '' : catId(n));
    // Get mods: every filter change asks Modrinth again (the page's own filter then runs on what came back).
    let searchSeq = 0, searchT = 0;
    const verCache = {}; // mod versions by profile + mod id (loadVersions)
    // more: the next page, added under what is shown (Load more); otherwise a fresh first page
    const mbCatsSeen = {};
    const ckey = (p, c) => [V.mbKey(p), p.id, V.mbF().src || 'all', (S.modQ || '').trim().toLowerCase(), c].join('|');
    // CurseForge names its own mod categories, and is asked for them by number. Read once, when its list is first shown.
    let cfCats = null, cfCatsAsked = false;
    const loadCfCats = () => {
      if (cfCatsAsked) return; cfCatsAsked = true;
      soft(call('mods.categories', { source: 'curseforge' })).then((r) => { if (Array.isArray(r) && r.length) { cfCats = r; render(); } else cfCatsAsked = false; });
    };
    window.LIVE_MBCATS = (fallback) => {
      if (!V.mbPack()) return V.mbF().src === 'cf' ? [...new Set((cfCats || []).map((c) => c.name))] : Object.values(CAT_NAME).sort();
      const p = D.profiles.find((x) => x.id === S.detail), set = p && mbCatsSeen[ckey(p, '*')];
      return set && set.size ? [...set].sort((a, b) => a.localeCompare(b, 'en', { numeric: true })) : fallback;
    };
    const mapHit = (h, p) => ({
      n: h.title, id: h.id, slug: h.slug, srcRaw: h.source, a: h.author || '', d: h.summary || '', dl: big(h.downloads), dln: h.downloads || 0, fol: big(h.follows), foln: h.follows || 0,
      icon: h.iconUrl || null, cats: V.mbPack() ? (h.categories || []).map(packCat) : h.source === 'curseforge' ? (h.categories || []) : (h.categories || []).filter((c) => CAT_NAME[c]).map(catName), have: h.installed ? [p.id] : [], client: h.clientSide, server: h.serverSide, upd: (h.updated || '').slice(0, 10),
      lic: h.license || '', cf: (h.alsoOn || []).includes('curseforge') || h.source === 'curseforge', clash: h.clash || null, optim: (h.categories || []).some((c) => c === 'optimization' || c === 'Performance'), nodl: h.downloadable === false,
      versions: verCache[p.id + ':' + h.id] || [{ v: h.installedVersion || '', d: (h.updated || '').slice(0, 10), ch: 'release', deps: 0, log: [], mb: 0 }],
    });
    /* Discover with several profiles ticked. One
       search per distinct version + loader, merged in turn so each keeps its own relevance order. A mod's `fits` is
       every ticked profile whose search returned it, plus any whose version and loader its Modrinth listing names. */
    let multiOff = {};
    function searchMulti(p, profs, more) {
      const seq = ++searchSeq, K = V.mbKey(p), kind = kindNow(), f = V.mbF(), have = more ? (window.MODS[K] || []) : [];
      const groups = {}; profs.forEach((x) => { const k = x.ver + '|' + (V.mbPack() ? '' : String(x.loader || '').toLowerCase()); (groups[k] = groups[k] || []).push(x.id); });
      const keys = Object.keys(groups);
      if (!more) multiOff = {};
      if (more) S.mbMore = true; else S.mbNet = 'loading';
      render();
      const ask = (k) => soft(call('mods.search', { ...kind, profileId: groups[k][0], query: S.modQ || '', source: f.src === 'cf' ? 'curseforge' : f.src === 'all' ? 'both' : 'modrinth',
        category: f.cat && f.cat !== 'all' ? catAsk(f.cat) : '', sort: f.sort, env: V.mbPack() || f.src === 'cf' ? 'any' : f.env, offset: multiOff[k] || 0, limit: 30 }));
      return Promise.all(keys.map(ask)).then((rs) => {
        if (seq !== searchSeq) return;
        S.mbMore = false;
        if (rs.every((r) => !r)) { if (more) toast('Couldn’t load more', true); else S.mbNet = 'offline'; render(); return; }
        S.mbNet = rs.every((r) => !r || r.unavailable) && f.src === 'cf' ? 'cfdown' : null; if (!more) S.mbSeq = (S.mbSeq || 0) + 1;
        const lists = rs.map((r, i) => { const hits = (r && r.hits) || []; multiOff[keys[i]] = (multiOff[keys[i]] || 0) + hits.length; return hits; });
        const by = new Map(have.map((m) => [(m.slug || m.n).toLowerCase(), m])), out = have.slice();
        for (let i = 0; lists.some((l) => i < l.length); i++) {
          lists.forEach((l, li) => {
            const h = l[i]; if (!h) return;
            const key = (h.slug || h.title || '').toLowerCase();
            let m = by.get(key);
            if (!m) { m = mapHit(h, p); m.fitK = []; by.set(key, m); out.push(m); }
            if (!m.fitK) m.fitK = [];
            const add = (k) => { if (!m.fitK.includes(k)) m.fitK.push(k); };
            add(keys[li]);
            if (h.source === 'modrinth') keys.forEach((k) => { const [v, l2] = k.split('|'); if ((h.gameVersions || []).includes(v) && (!l2 || (h.loaders || []).includes(l2))) add(k); });
            m.fits = m.fitK.flatMap((k) => groups[k]);
          });
        }
        window.MODS[K] = out;
        const tot = Math.max(0, ...rs.map((r) => (r && !r.unavailable && r.total) || 0));
        V.MOD_TOTAL[K] = tot || out.length;
        if (!more) S.mbTotal = tot || null;
        render();
      });
    }
    function search(more) {
      const p = D.profiles.find((x) => x.id === S.detail); if (!p) return;
      if (V.mbF().src === 'cf' && !V.mbPack()) loadCfCats();
      if (V.discMulti()) return searchMulti(p, V.discTicked().map((id) => D.profiles.find((x) => x.id === id)).filter(Boolean), more);
      const seq = ++searchSeq, K = V.mbKey(p), kind = kindNow(), f = V.mbF(), have = more ? (window.MODS[K] || []) : [];
      if (more) S.mbMore = true; else S.mbNet = 'loading';
      render();
      return soft(call('mods.search', { ...kind, profileId: p.id, query: S.modQ || '', source: f.src === 'cf' ? 'curseforge' : f.src === 'all' ? 'both' : 'modrinth',
        category: f.cat && f.cat !== 'all' ? catAsk(f.cat) : '', sort: f.sort, env: V.mbPack() || f.src === 'cf' ? 'any' : f.env, offset: have.length, limit: 40 })).then((r) => {
        if (seq !== searchSeq) return;
        S.mbMore = false;
        if (!r) { if (more) toast('Couldn’t load more', true); else S.mbNet = 'offline'; render(); return; }
        S.mbNet = r.unavailable && f.src === 'cf' ? 'cfdown' : null; if (!more) S.mbSeq = (S.mbSeq || 0) + 1;
        const seen = new Set(have.map((m) => m.srcRaw + ':' + m.id));
        window.MODS[K] = have.concat((r.hits || []).filter((h) => !seen.has(h.source + ':' + h.id)).map((h) => mapHit(h, p)));
        V.MOD_TOTAL[K] = r.total || window.MODS[K].length;
        if (!more) {
          S.mbTotal = r.unavailable ? null : (r.total != null ? r.total : null);
        }
        const seenK = ckey(p, '*'), seen2 = mbCatsSeen[seenK] || (mbCatsSeen[seenK] = new Set());
        window.MODS[K].forEach((m) => m.cats.forEach((c) => seen2.add(c)));
        render();
      });
    }
    const origKind = ACT.mbkind;
    ACT.mbkind = (v, el, e) => { const r = origKind(v, el, e); clearTimeout(searchT); search(); return r; };
    ACT.mbmore = () => { if (!S.mbMore) search(true); return false; };
    ACT.mbretry = () => { clearTimeout(searchT); search(); return false; };
    const research = () => { clearTimeout(searchT); searchT = setTimeout(search, 300); };
    const origBrowse = ACT.browse, origMbset = ACT.mbset, origMbflip = ACT.mbflip;
    ACT.browse = (v, el, e) => { const r = origBrowse(v, el, e); if (S.browse) search(); return r; };
    // A pressed filter searches at once, so the list goes to its placeholders in one step; only typing waits.
    ACT.mbset = (v, el, e) => { const r = origMbset(v, el, e); clearTimeout(searchT); document.querySelectorAll('[data-sk="bres"]').forEach((x) => { x.scrollTop = 0; }); search(); return r; };
    const origMbreset = ACT.mbreset;
    ACT.mbreset = (v, el, e) => { const r = origMbreset(v, el, e); clearTimeout(searchT); search(); return r; };
    ACT.mbflip = (v, el, e) => { const r = origMbflip(v, el, e); return r; };
    document.getElementById('win').addEventListener('input', (e) => { if (e.target.id === 'modq') research(); });
    // Discover: picking another profile there reads what it already has, as opening it does
    const origDiscto = ACT.discto;
    ACT.discto = (v, el, e) => { const r = origDiscto(v, el, e); loadInstalled(v); return r; };
        const origOpen = ACT.open;
    ACT.open = (v, el, e) => { if (V.mbPack()) { searchSeq++; S.mbNet = null; } /* a pack search still on its way is dropped */ const r = origOpen(v, el, e); const p = D.profiles.find((x) => x.id === v); loadInstalled(v); if (p && !(window.MODS[p.ver] || []).some((m) => m.id)) search(); return r; };

    // The mod panel: its versions (for this profile's game version and loader) fill Versions, Changelog and
    // the About tab's "Needs N other mods"; asked once per mod per profile.
    const modOf = (n) => { const p = D.profiles.find((x) => x.id === S.detail); return p && (window.MODS[V.mbKey(p)] || []).find((m) => m.n === n); };
    // kept by profile + mod: a search that lands meanwhile makes new mod objects, and they pick these up
    const versionsAsked = {};
    function loadVersions(m) {
      const key = S.detail + ':' + m.id, pidNow = S.detail, name = m.n;
      if (!m.id || versionsAsked[key]) return;
      versionsAsked[key] = true;
      soft(call('mods.versions', { ...kindNow(), profileId: pidNow, id: m.id, source: m.srcRaw || 'modrinth' })).then((list) => {
        if (!Array.isArray(list) || !list.length) { delete versionsAsked[key]; return; }
        verCache[key] = list.slice().sort((a, b) => String(b.date || '').localeCompare(String(a.date || ''))).map((v) => ({
          v: v.number || v.name || '', id: v.id, d: (v.date || '').slice(0, 10), ch: v.channel || 'release',
          deps: (v.requiredDeps || []).length, mb: Math.max(0.1, Math.round((v.sizeBytes || 0) / 1e5) / 10),
          log: logLines(v.changelog),
          nodl: v.downloadable === false,
        }));
        const now = S.detail === pidNow && modOf(name); if (now && now.id === m.id) now.versions = verCache[key];
        m.versions = verCache[key];
        render();
      });
    }
    // a changelog is markdown or HTML (some Modrinth ones): the panel wants plain lines
    function logLines(text) {
      const t = String(text || '');
      if (/<\/?[a-z][^>]*>/i.test(t)) {
        const doc = new DOMParser().parseFromString(t, 'text/html');
        const els = [...doc.body.querySelectorAll('li, p, h1, h2, h3, h4, h5, h6')].filter((e) => !e.querySelector('li, p'));
        return (els.length ? els.map((e) => e.textContent) : [doc.body.textContent]).map((l) => l.replace(/\s+/g, ' ').trim()).filter(Boolean);
      }
      return t.split(/\r?\n/).map((l) => l.replace(/^\s*[-*+#>]+\s*/, '').trim()).filter(Boolean);
    }
    const origModpick = ACT.modpick;
    ACT.modpick = (v, el, e) => { const r = origModpick(v, el, e); const m = v && modOf(v); if (m) loadVersions(m); return r; };
    // "View on Modrinth / CurseForge" from an installed mod's menu: open it in Get mods, inside the launcher.
    ACT.modview = (v) => {
      const row = rowOf(v); S.menu = null; S.mbKind = 'mod';
      S.mb = Object.assign({}, S.mb || {}, { src: row && row.src ? row.src : 'all', cat: 'all' });
      S.browse = true; S.browseOut = false; S.modPick = null; S.modQ = v;
      const done = search();
      render();
      const pickIt = () => {
        const p = D.profiles.find((x) => x.id === S.detail), list = (p && window.MODS[p.ver]) || [];
        if (!list.length && S.browse && S.mb.src !== 'all') { S.mb = Object.assign({}, S.mb, { src: 'all' }); const again = search(); render(); if (again) again.then(pickIt); return; }
        const m = list.find((x) => row && row.pid && String(x.id) === String(row.pid)) || list.find((x) => x.n.toLowerCase() === String(v).toLowerCase()) || list[0];
        if (m && S.browse) { ACT.modpick(m.n); render(); }
      };
      if (done) done.then(pickIt);
      return false;
    };
    ACT.modpage = (v) => {
      const m = modOf(v); if (!m) return false;
      const cf = (m.srcRaw || '') === 'curseforge';
      const go = (url) => ACT.openurl(url);
      if (!cf && m.slug) return go((V.mbPack() ? 'https://modrinth.com/resourcepack/' : 'https://modrinth.com/mod/') + m.slug);
      soft(call('mods.project', { id: m.id, source: m.srcRaw || 'modrinth' })).then((r) => { if (r && r.links && r.links.page) go(r.links.page); else toast('Page not found'); });
      return false;
    };
    const pid = () => S.detail;
    const after = (r, ok) => { if (r && r.error) toast(r.error, true); else if (ok) toast(ok); loadInstalled(pid()); };
    // into each profile in turn (Discover with several profiles ticked, or the Add-to-which-profiles picker)
    function addInto(v, m, into) {
      S.inst[v] = 'busy'; S.instBusy = v; render();
      const names = [], blocked = [], kind = kindNow();
      into.reduce((chain, id) => chain.then(() => call('mods.install', { ...kind, profileId: id, id: m.id, source: m.srcRaw || 'modrinth' }).then((r) => {
        const q = D.profiles.find((x) => x.id === id); if (r && r.needsBrowser) blocked.push(q.name); else names.push(q.name); loadInstalled(id);
      })), Promise.resolve()).then(() => {
        S.instBusy = null; delete (S.instP || {})[v];
        if (blocked.length && !names.length) { S.inst[v] = null; toast(v + ' can only be downloaded on CurseForge’s own site'); }
        else { S.inst[v] = 'done'; toast(v + ' added to ' + (names.length > 2 ? names.length + ' profiles' : names.join(' and '))); }
        render();
      }).catch((err) => { S.instBusy = null; S.inst[v] = 'err'; toast(String(err.message || err).replace(/^bridge \S+ failed \((.*)\)$/, '$1'), true); into.forEach(loadInstalled); render(); });
    }
    V.HOOK.addInto = (v, ids) => {
      const p = D.profiles.find((x) => x.id === pid()), m = p && (window.MODS[V.mbKey(p)] || []).find((x) => x.n === v);
      if (!m || !m.id) return; addInto(v, m, ids);
    };
    ACT.modadd = (v, el, e) => {
      if (e) e.stopPropagation();
      const p = D.profiles.find((x) => x.id === pid()), m = (window.MODS[V.mbKey(p)] || []).find((x) => x.n === v);
      if (!m || !m.id) return false;
      if (V.warnAdd(m, el)) return false;
      // a version row's Add (modaddv) installs that version; every other Add takes the newest that fits
      const ver = el && el.dataset && el.dataset.a === 'modaddv' ? (m.versions || []).find((x) => x.v === el.dataset.x && x.id) : null;
      // Discover set to "Choose each time": every Add asks which profiles first.
      if (V.discEach() && V.discFits(m).length > 1) return ACT.discinto(v, el, e);
      // Discover with several profiles ticked: into each one it fits that does not have it yet, one after another.
      const into = V.discMulti() ? V.discFits(m).filter((id) => (V.mbPack() ? !(m.have || []).includes(id) : !V.isInst(D.profiles.find((x) => x.id === id), v))) : [];
      if (into.length > 1 || (into.length === 1 && into[0] !== p.id)) {
        addInto(v, m, into);
        return false;
      }
      S.inst[v] = 'busy'; S.instBusy = v; render();
      call('mods.install', Object.assign(kindNow(), { profileId: p.id, id: m.id, source: m.srcRaw || 'modrinth' }, ver ? { versionId: ver.id } : {})).then((r) => {
        S.instBusy = null; delete (S.instP || {})[v];
        if (r && r.needsBrowser) { S.inst[v] = null; (S.cfAsk = S.cfAsk || {})[v] = r; openDlg('cfManual', { x: v }); }
        else { S.inst[v] = 'done'; toast(v + (ver ? ' ' + ver.v : '') + ' added to ' + p.name); }
        loadInstalled(p.id); render();
      }).catch((err) => { S.instBusy = null; S.inst[v] = 'err'; toast(String(err.message || err).replace(/^bridge \S+ failed \((.*)\)$/, '$1'), true); render(); });
      return false;
    };
    ACT.modaddv = ACT.modadd;
    // Mods CurseForge only gives out on its own site: open the page, then watch Downloads for the file and add it (mods.pickUpDownload).
    const cfErr = (e) => toast(String(e.message || e).replace(/^bridge \S+ failed \((.*)\)$/, '$1'), true);
    const cfWatch = (v, id, ask, until) => {
      if (S.inst[v] !== 'wait' || S.cfAsk[v] !== ask) return;
      if (Date.now() > until) { delete S.inst[v]; toast(v + ' wasn’t found in Downloads'); render(); return; }
      call('mods.pickUpDownload', { profileId: id, fileName: ask.fileName, sha1: ask.sha1 }).then((r) => {
        if (S.inst[v] !== 'wait' || S.cfAsk[v] !== ask) return;
        (S.cfBad = S.cfBad || {})[v] = false;
        if (r && r.found) { S.inst[v] = 'done'; if (S.dialog && S.dialog.type === 'cfWait' && S.dialog.x === v) V.closeDlg(); toast(v + ' added to ' + D.profiles.find((x) => x.id === id).name); loadInstalled(id); render(); return; }
        setTimeout(cfWatch, 3000, v, id, ask, until);
      }, () => { const was = (S.cfBad = S.cfBad || {})[v]; S.cfBad[v] = true; if (!was) render(); setTimeout(cfWatch, 3000, v, id, ask, until); });
    };
    ACT.cfopen = (v) => {
      const id = pid(), p = D.profiles.find((x) => x.id === id), m = (window.MODS[V.mbKey(p)] || []).find((x) => x.n === v), had = (S.cfAsk = S.cfAsk || {})[v];
      const go = (r) => {
        if (!r || !r.needsBrowser) { S.inst[v] = 'done'; toast(v + ' added to ' + p.name); loadInstalled(id); render(); return; }
        const ask = S.cfAsk[v] = { ...r }; S.inst[v] = 'wait'; ACT.openurl(r.url); render(); cfWatch(v, id, ask, Date.now() + 15 * 60000);
      };
      V.closeDlg(() => { if (had) return go(had); if (!m) return; S.inst[v] = 'busy'; render(); call('mods.install', { profileId: id, id: m.id, source: 'curseforge' }).then(go, (e) => { S.inst[v] = null; cfErr(e); render(); }); });
      return false;
    };
    ACT.cfstop = (v) => { V.closeDlg(() => { delete S.inst[v]; render(); }); return false; };
    ACT.cfpick = (v) => { V.closeDlg(() => { delete S.inst[v]; render(); ACT.modfiles(); }); return false; };
    ACT.cfretry = (v) => { (S.cfBad = S.cfBad || {})[v] = false; V.closeDlg(); return false; };
    ACT.modon = (v) => { const r = rowOf(v); if (!r) return; r.on = !r.on; call('profiles.toggleMod', { profileId: pid(), path: r.path }).then((x) => after(x)).catch(() => after()); };
    ACT.bundon = (v) => {
      const p = D.profiles.find((x) => x.id === pid()), key = (bundKey[p.ver] || {})[v]; if (!key) return;
      call('profiles.toggleMod', { profileId: p.id, path: key }).then((x) => after(x)).catch(() => after());
      const row = (V.BUND[p.ver] || []).find((b) => b[0] === v); if (row) row[4] = !row[4];
    };
    ACT.modup = (v) => { const r = rowOf(v); if (!r) return; toast('Updating ' + v + '…'); call('mods.update', { profileId: pid(), keys: [r.key] }).then((x) => { const bad = (x && x.failed || [])[0]; after(x, bad ? `Couldn’t update ${v}: ${bad.error}` : v + ' updated'); }).catch((e) => toast(String(e.message || e), true)); };
    ACT.modupall = () => { const d = S.dialog || {}, id = d.x || pid(), keys = (pm[id] || []).filter((r) => r.upd && !r.pin && !(d.skip || {})[r.n]).map((r) => r.key);
      V.closeDlg(() => { toast('Updating mods…'); call('mods.update', { profileId: id, keys }).then((x) => { const n = (x && x.updated || []).length, bad = (x && x.failed || []).length; toast(bad ? `Updated ${n} ${n === 1 ? 'mod' : 'mods'}. ${bad} couldn’t be updated: ${x.failed[0].error}` : `Updated ${n} ${n === 1 ? 'mod' : 'mods'}`, !!bad); loadInstalled(id); }).catch((e) => toast(String(e.message || e), true)); }); return false; };
    ACT.modcheck = () => { S.modNet = S.modNet || {}; S.modNet[pid()] = 'checking'; render(); const id = pid(); soft(call('profiles.refreshMods'));
      call('mods.checkUpdates', { profileId: id }).then((items) => { delete S.modNet[id]; const n = (items || []).length; toast(n ? `${n} ${n === 1 ? 'update' : 'updates'} ready` : 'Added mods are up to date'); loadInstalled(id); })
        .catch(() => { S.modNet[id] = 'offline'; render(); }); };
    ACT.modcheckretry = ACT.modcheck;
    ACT.moddiag = () => { toast('Checking for problems…'); call('mods.diagnose', { profileId: pid() }).then((r) => { const n = (r && r.items || r || []).length || 0; toast(n ? `Fixed ${n} ${n === 1 ? 'thing' : 'things'}` : 'No problems found'); loadInstalled(pid()); }).catch((e) => toast(String(e.message || e), true)); };
    ACT.modpin = (v) => { S.menu = null; const r = rowOf(v); if (!r) return; call('mods.pin', { profileId: pid(), key: r.key, pinned: !r.pin }).then(() => loadInstalled(pid())).catch((e) => toast(String(e.message || e), true)); };
    // "Change version": every version made for this profile, then mods.rollback puts the picked one in (and locks it if asked).
    ACT.modvers = (v) => {
      const r = rowOf(v); if (!r) return; S.menu = null; openDlg('modVersions', { x: v });
      const d = S.dialog; call('mods.versions', { profileId: pid(), id: r.pid, source: r.src === 'cf' ? 'curseforge' : 'modrinth' }).then((list) => {
        d.vers = (list || []).filter((x) => x.downloadable !== false).map((x) => ({ v: x.number || x.name || '', id: x.id, d: (x.date || '').slice(0, 10), ch: x.channel || 'release' })).sort((a, b) => b.d.localeCompare(a.d));
        if (!d.vers.length) d.verr = 'No other versions found';
      }, () => { d.verr = 'Couldn’t load versions. Check your connection and try again.'; }).then(render);
    };
    ACT.modvset = () => {
      const d = S.dialog, r = rowOf(d.x), id = pid(); if (!r) return false;
      const to = d.sel && d.sel !== r.v ? (d.vers || []).find((x) => x.v === d.sel) : null, newest = to && to === d.vers[0], keep = !!(d.pin ?? (to && !newest ? true : r.pin));
      V.closeDlg(() => {
        if (to) toast('Changing ' + d.x + ' to ' + to.v + '…');
        call(to ? 'mods.rollback' : 'mods.pin', to ? { profileId: id, key: r.key, versionId: to.id, pin: keep } : { profileId: id, key: r.key, pinned: keep })
          .then(() => { if (to) toast(d.x + ' is now ' + to.v); loadInstalled(id); }, (e) => { toast(String(e.message || e), true); loadInstalled(id); });
      });
      return false;
    };
    ACT.modfiles = () => {
      const id = pid();
      const go = makeActive(id);
      go.then(() => call('profiles.addMods', {})).catch((e) => toast(String(e.message || e), true));
    };
    // "Drop .jar files here": the Installed list takes jars dragged in from Explorer. Each file goes to profiles.addMods as
    // name + base64 (profmods.rs checks it is a mod jar and puts it in the profile's mods folder), one after another so
    // the toasts and the Java 8 notice arrive in order.
    const modsWin = document.getElementById('win');
    const overMods = (e) => e.target.closest && e.target.closest('.mlist') && S.detail && S.dTab === 'mods' && e.dataTransfer && [...e.dataTransfer.types].includes('Files');
    const jarB64 = (file) => new Promise((ok, no) => {
      const r = new FileReader();
      r.onload = () => ok(String(r.result).replace(/^data:[^,]*,/, ''));
      r.onerror = () => no(r.error || new Error('Couldn’t read ' + file.name));
      r.readAsDataURL(file);
    });
    modsWin.addEventListener('dragover', (e) => { if (overMods(e)) { e.preventDefault(); e.dataTransfer.dropEffect = 'copy'; } });
    modsWin.addEventListener('drop', (e) => {
      if (!overMods(e) || !e.dataTransfer.files.length) return;
      e.preventDefault();
      const files = [...e.dataTransfer.files], id = pid();
      const jars = files.filter((f) => /\.jar$/i.test(f.name));
      if (!jars.length) { toast('Only .jar files can be added to the mods folder'); return; }
      if (jars.length < files.length) toast(`Skipped ${files.length - jars.length} file${files.length - jars.length === 1 ? '' : 's'} that ${files.length - jars.length === 1 ? 'is not a .jar' : 'are not .jar files'}`);
      const go = makeActive(id);
      jars.reduce((p, f) => p.then(() => jarB64(f)).then((data) => call('profiles.addMods', { name: f.name, data })), go)
        .catch((err) => toast(String(err.message || err), true));
    });
    on('toast', (p) => { if (p && p.message) toast(p.message, /could(n’t|n't| not)|can’t|failed|not there/i.test(p.message)); });
    on('profiles.mods', () => { if (S.detail) loadInstalled(S.detail); });
    const origDlgok = ACT.dlgok;
    ACT.dlgok = (v, el, e) => {
      const d = S.dialog;
      // Remove from Discover / Get mods: from every profile the dialog named.
      if (d && d.type === 'discRemove') {
        delete S.inst[d.x];
        (d.ids || []).forEach((id) => { const r = (pm[id] || []).find((x) => x.n === d.x); if (r) call('profiles.removeMod', { profileId: id, path: r.path }).then((x) => { if (x && x.error) toast(x.error, true); loadInstalled(id); }).catch((err) => toast(String(err.message || err), true)); });
      }
      // Select > Remove: one after another, then the list is read once. The first problem is shown and the rest still go.
      if (d && d.type === 'removeMods') {
        const id = pid(), rows = V.modPicked(D.profiles.find((x) => x.id === id)).map(rowOf).filter(Boolean); let bad = '';
        S.mSel = null;
        rows.reduce((p, r) => p.then(() => { delete S.inst[r.n]; return call('profiles.removeMod', { profileId: id, path: r.path }); }).then((x) => { if (x && x.error) bad = bad || x.error; }).catch((err) => { bad = bad || String(err.message || err); }), Promise.resolve())
          .then(() => { if (bad) toast(bad); loadInstalled(id); });
      }
      if (d && d.type === 'removeMod') { const r = rowOf(d.x); delete S.inst[d.x]; if (r) call('profiles.removeMod', { profileId: pid(), path: r.path }).then((x) => after(x)).catch((err) => toast(String(err.message || err), true)); }
      return origDlgok(v, el, e);
    };

    /* ---------------- Profile detail: settings, folder, new, delete (profiles.rs acts on the ACTIVE profile) ---------------- */
    let selected = null; // the last profiles.data `selected` + its lists
    const selectProfile = (id) => {
      if (id === active && selected && selected.id === id) return Promise.resolve(selected);
      return call('profiles.select', { id }).then((r) => { active = id; adoptSelected(r); return selected; });
    };
    function adoptSelected(r) {
      if (!r || !r.selected) return;
      const s = r.selected, p = D.profiles.find((x) => x.id === s.id);
      selected = Object.assign({ loaders: r.loaders, byLoader: r.versionsByLoader }, s);
      // the Fabric versions this account may pick, beta ones included: the New profile dialog's beta cards
      if (r.versionsByLoader && Array.isArray(r.versionsByLoader.Fabric)) D.fabricVers = r.versionsByLoader.Fabric;
      // systemRamMb is the PC's real RAM; ramMax is only the slider's cap and read as "Your PC has 32 GB" everywhere.
      if (r.systemRamMb > 0) D.pcGb = Math.round(r.systemRamMb / 1024);
      if (p) {
        p.mem = Math.round((s.ramMb || 4096) / 1024);
        p.args = s.jvmArgs || '';
        p.full = !!s.fullscreen; p.jnew = !!s.javaMajor; p.ownMods = s.ownMods || 0; p.gcCap = s.gcCapMb || 0;
        // Every modded loader's versions, the profile's own first: a Fabric profile can go to 1.8.9 Forge and back.
        // Save switches the loader with the version (savep); the launcher converts the options file.
        const own = loaderName(s.loader, s.version), byL = r.versionsByLoader || {};
        p.vers = (byL[own] || r.versions || [p.ver]).slice();
        Object.keys(byL).forEach((l) => { if (l !== own && l.toLowerCase() !== 'vanilla') (byL[l] || []).forEach((v) => { if (!p.vers.includes(v)) p.vers.push(v); }); });
        if (!p.vers.includes(p.ver)) p.vers = [p.ver, ...p.vers];
      }
    }
    on('profiles.versions', (r) => { if (r && r.selected) { adoptSelected(r); render(); } });
    const openDetail = ACT.open;
    ACT.open = (v, el, e) => { const r = openDetail(v, el, e); selectProfile(v).then(() => render()).catch(() => {}); return r; };
    ACT.pdup = (v) => {
      call('profiles.duplicate', { id: v }).then((r) => {
        if (r && r.ok === false) { toast(r.error || 'That profile couldn’t be copied', true); render(); return; }
        if (r && Array.isArray(r.profiles)) applyProfiles(r.profiles, r.selected);
        toast('Made ' + ((r && r.copyName) || 'a copy') + '. Its files are copying now'); render();
      }, (err) => { toast(String((err && err.message) || err), true); render(); });
      return false;
    };
    ACT.pexport = (v) => {
      toast('Packing the profile…'); render();
      call('profiles.export', { id: v }).then((r) => { if (r && r.ok === false) { toast(r.error || 'The export failed', true); render(); } }, (err) => { toast(String((err && err.message) || err), true); render(); });
      return false;
    };
    ACT.pfolder = (v) => { selectProfile(v).then(() => call('profiles.openFolder')).catch((err) => toast(String(err.message || err), true)); return false; };
    // The loader a picked version runs on: the profile's own when it has that version, else the modded loader that does.
    const loaderFor = (v) => {
      const own = loaderName(selected.loader, selected.version), byL = selected.byLoader || {};
      if (!byL[own] || byL[own].includes(v)) return own;
      return Object.keys(byL).find((l) => l.toLowerCase() !== 'vanilla' && (byL[l] || []).includes(v)) || own;
    };
    ACT.plogs = (v) => { S.menu = null; selectProfile(v).then(() => call('profiles.openLogsFolder')).catch((err) => toast(String(err.message || err), true)); return false; };
    // The launcher's own log: a launch that failed before the game started has no game log.
    ACT.launchlog = () => { call('profiles.openLogsFolder', { launcher: true }).catch((err) => toast(String(err.message || err), true)); return false; };
    const saveNow = () => {
      const p = D.profiles.find((x) => x.id === S.detail); if (!p || !selected) return Promise.resolve(false);
      const q = (id) => document.getElementById(id);
      const body = {
        name: q('pname') ? q('pname').value : p.name,
        loader: loaderFor(q('pver') ? q('pver').value : p.ver),
        version: q('pver') ? q('pver').value : p.ver,
        ramMb: (+p.mem || 4) * 1024,
        fullscreen: !!p.full,
        jvmArgs: q('pargs') ? q('pargs').value : p.args,
        gcCapMb: q('pgccap') ? +q('pgccap').value || 0 : p.gcCap || 0,
        // the experimental newer Java ("Run on Java 21 / 25"): 0 = the version's usual one
        javaMajor: p.jnew ? (p.ver === '1.21.11' ? 25 : 21) : 0,
      };
      return selectProfile(p.id).then(() => call('profiles.save', body)).then((r) => {
        if (r && r.error) { toast(r.error, true); return false; }
        S.dirty = false; adoptSelected(r); toast('Saved ' + body.name);
        soft(refreshPlaytime());   // a new name takes its hours along
        return refresh().then(() => true);
      }).catch((err) => { toast(String(err.message || err), true); return false; });
    };
    ACT.savep = () => { saveNow(); return false; };
    const leaveSaved = ACT.dosave;
    ACT.dosave = () => { saveNow().then((ok) => { if (ok && S.dialog && S.dialog.type === 'unsaved') leaveSaved(); else if (!ok) V.closeDlg(); }); return false; };
    // Profiles shows the picked profile beside the list: read its settings and mods whenever that changes.
    let shownP = null; const prevShown = V.HOOK.afterRender;
    V.HOOK.afterRender = () => {
      if (prevShown) prevShown();
      const id = S.page === 'profiles' ? S.detail : null; if (id === shownP) return; shownP = id;
      if (id && D.profiles.some((x) => x.id === id)) { loadInstalled(id); selectProfile(id).then(() => render()).catch(() => {}); }
    };
    ACT.dodelete = (v) => {
      const p = D.profiles.find((x) => x.id === v);
      const keepScreenshots = !S.delDrop;
      S.delDrop = false;
      // The launcher unlinks the shared folders, moves the screenshots (when kept) and sends the folder to the
      // Recycle Bin after it answers; a refusal arrives as its own toast.
      V.closeDlg(() => selectProfile(v).then(() => call('profiles.delete', { keepScreenshots })).then((r) => {
        if (r && r.error) { toast(r.error, true); return; }
        S.detail = null; delete pm[v]; toast('Deleted ' + (p ? p.name : 'the profile'));
        return refresh();
      }).catch((err) => toast(String(err.message || err), true)));
      return false;
    };
    ACT.docreate = () => {
      const v = (S.dialog && S.dialog.v) || '1.8.9';
      const n = ((document.getElementById('npname') || {}).value || '').trim() || (v === '1.8.9' ? 'Bedwars' : 'Survival');
      const loader = v === '1.8.9' ? 'Forge' : 'Fabric';   // 1.21.11 and the beta Fabric versions (26.3)
      const d = S.dialog || {};   // Advanced; untouched it keeps what profiles.create gave
      const adv = { ramMb: d.mem ? d.mem * 1024 : null, fullscreen: !!d.full, jvmArgs: (d.args || '').trim(), javaMajor: v !== '1.8.9' && v !== '1.21.11' ? 0 : (d.jnew === undefined ? v === '1.8.9' : d.jnew) ? (v === '1.21.11' ? 25 : 21) : 0 };   // a beta version (26.3) runs on its own json's Java
      const keysFrom = !d.nokeys && D.profiles.some((p) => p.id === S.sel) ? S.sel : null;   // the profile the dialog names
      V.closeDlg(() => call('profiles.create', { name: n }).then((r) => {
        adoptSelected(r); const s = r && r.selected; if (!s) throw new Error('The profile couldn’t be created.');
        active = s.id;   // s.name: n, or "n 2" when another profile has it
        return call('profiles.save', { name: s.name, loader, version: v, keysFrom, ramMb: adv.ramMb || s.ramMb || 4096, fullscreen: adv.fullscreen, jvmArgs: adv.jvmArgs, javaMajor: adv.javaMajor }).then((x) => {
          if (x && x.error) toast(x.error, true); else toast('Made ' + s.name);
          // "Browse mods" on the first step: the new profile opens on its Mods tab with the browser up. Through
          // ACT.browse, which also runs the first search - setting S.browse alone opened an empty browser.
          return refresh().then(() => { S.sel = s.id; S.page = 'profiles'; if (d.browse) { S.detail = s.id; S.dTab = 'mods'; ACT.browse(); } render(); });
        });
      }).catch((err) => toast(String(err.message || err), true)));
      return false;
    };

    /* ---------------- New profile, first step: import a modpack (modpack.rs) ---------------- */
    const origNpstart = ACT.npstart;
    ACT.npstart = (v, el, e) => {
      if (v === 'import') { ACT.dlg('import', { dataset: {} }, e); return; }
      if (v === 'modpack') { ACT.mpick(); return; }
      return origNpstart(v, el, e);
    };
    // the picker, then what modpack.rs read out of the file (or why it refused it), before anything is written
    ACT.mpick = () => {
      S.dialog = { type: 'modpack', busy: true }; render();
      call('modpack.pick').then((r) => {
        if (!S.dialog || S.dialog.type !== 'modpack') return;
        if (!r || r.cancelled) { S.dialog = { type: 'newProfile' }; render(); return; }
        if (r.error) { V.closeDlg(() => toast(r.error, true)); return; }
        S.dialog = Object.assign({ type: 'modpack' }, r); render();
      }).catch((err) => V.closeDlg(() => toast(String(err.message || err), true)));
      return false;
    };
    ACT.mpgo = () => {
      const d = S.dialog || {}, name = ((document.getElementById('mpname') || {}).value || '').trim() || d.name;
      if (!d.path) return false;
      V.closeDlg(() => call('modpack.import', { path: d.path, name }).then((r) => {
        if (r && r.error) { toast(r.error, true); return; }
        toast('Importing ' + (r.profile || name) + '. You can keep using the launcher');
        return refresh().then(() => { if (r && r.profile) { const p = D.profiles.find((x) => x.name === r.profile); if (p) S.sel = p.id; } S.page = 'profiles'; render(); });
      }).catch((err) => toast(String(err.message || err), true)));
      return false;
    };
    let mpLast = 0;
    on('modpack.progress', (n) => {
      const now = Date.now();
      if (!n || !n.total || now - mpLast < 2500 || n.done >= n.total) return;
      mpLast = now; toast(`Importing ${n.profile}: ${n.done} of ${n.total} files`);
    });
    on('modpack.done', () => { soft(refresh()); if (S.detail) loadInstalled(S.detail); });

    /* ---------------- Profile detail: rename, picture ---------------- */
    // every profiles.save carries the whole profile, so a rename sends what is already saved plus the new name
    const saveWith = (id, patch) => selectProfile(id).then((s) => call('profiles.save', Object.assign({
      name: s.name, loader: loaderName(s.loader, s.version), version: s.version, ramMb: s.ramMb || 4096, fullscreen: !!s.fullscreen, jvmArgs: s.jvmArgs || '',
    }, patch))).then((r) => { if (r && r.error) throw new Error(r.error); adoptSelected(r); soft(refreshPlaytime()); return refresh(); });
    // Added mods moved a 1.8.9 profile onto Java 8: say so, and let the player keep Java 21.
    on('profiles.java8', (n) => {
      if (!n || !n.profileId) return;
      S.dialog = { type: 'java8', x: n.profileId, name: n.name, mods: n.mods || [], keep: false }; render();
      if (S.detail === n.profileId) selectProfile(n.profileId).then(() => render()).catch(() => {});
    });
    // Both can come from one Play press: one dialog with both parts.
    const modNotice = (id, part) => { const d = S.dialog && S.dialog.type === 'modNotice' && S.dialog.x === id ? S.dialog : { type: 'modNotice', x: id }; S.dialog = Object.assign({}, d, part); render(); };
    on('mods.optimization', (n) => { if (n && (n.titles || []).length) modNotice(n.profileId, { optim: n.titles }); });
    on('mods.fixed', (n) => { const crash = (n && n.items || []).filter((i) => i.kind === 'crash'); if (crash.length) modNotice(n.profileId, { crash }); });
    on('optifine.missing', () => { S.dialog = { type: 'optifineMissing' }; render(); });
    ACT.j8keep = () => { if (S.dialog) S.dialog.keep = !S.dialog.keep; };
    ACT.java8done = () => {
      const d = S.dialog || {};
      V.closeDlg(() => {
        if (!d.keep) return;
        saveWith(d.x, { javaMajor: 21 }).then(() => toast((d.name || 'The profile') + ' stays on Java 21')).catch((err) => toast(String(err.message || err), true));
      });
      return false;
    };
    ACT.dorename = (v) => {
      const n = ((document.getElementById('renamein') || {}).value || '').trim();
      const p = D.profiles.find((x) => x.id === v);
      if (!n || !p || n === p.name) { V.closeDlg(); return false; }
      const d = S.dialog; if (d.busy) return false; d.busy = true;
      // The dialog stays open until the name is really changed, so a refusal shows under the box it is about.
      saveWith(v, { name: n }).then(() => { if (S.dialog === d) V.closeDlg(() => toast('Renamed to ' + n)); else toast('Renamed to ' + n); }, (e) => {
        d.busy = false; const why = String(e.message || e);
        if (S.dialog === d) { d.n = n; d.err = why; render(); } else toast(why, true);
      });
      return false;
    };
    // The picture is a 128 px square PNG made here (Rust checks and stores it as the profile's sourclient-icon.png).
    const ICON = 128;
    const square = (src) => new Promise((ok, fail) => {
      const img = new Image();
      img.onload = () => {
        const c = document.createElement('canvas'); c.width = c.height = ICON;
        const s = Math.min(img.naturalWidth, img.naturalHeight);
        const g = c.getContext('2d'); g.imageSmoothingQuality = 'high';
        g.drawImage(img, (img.naturalWidth - s) / 2, (img.naturalHeight - s) / 2, s, s, 0, 0, ICON, ICON);
        try { ok(c.toDataURL('image/png').replace(/^data:image\/png;base64,/, '')); } catch (e) { fail(e); }
      };
      img.onerror = () => fail(new Error('That image couldn’t be opened.'));
      // screenshots come from asset.localhost: without this the canvas is locked and toDataURL throws
      if (!/^(blob|data):/.test(src)) img.crossOrigin = 'anonymous';
      img.src = src;
    });
    const setIcon = (id, src) => square(src).then((data) => call('profiles.setIcon', { id, data })).then((r) => {
      if (r && r.error) throw new Error(r.error);
      const p = D.profiles.find((x) => x.id === id); const icon = r && (r.profiles || []).find((x) => x.id === id);
      if (p && icon && icon.icon) p.icon = icon.icon;
      render(); return refresh();
    });
    /* The page shows a profile's picture large, the stored icon is 128 px: use the screenshot it came from, or a 1280 px copy of an upload.
       shortcut: copies live in localStorage (about 200 KB each); when it is full the 128 px icon is shown. */
    const keepFull = (id, url) => { const m = store.get('picfull', {}); if (url) m[id] = url; else delete m[id]; try { store.set('picfull', m); } catch (e) { /* full: the icon is used */ } };
    window.LIVE_PICFULL = (p) => { const n = store.get('picshot', {})[p.id], s = n && D.shots.find((x) => x[0] === n); return s ? s[4] || s[3] : store.get('picfull', {})[p.id] || null; };
    const origSetart = ACT.setart;
    ACT.setart = (v, el, e) => {
      const p = D.profiles.find((x) => x.id === v), had = p && p.icon, r = origSetart(v, el, e), m = store.get('picshot', {}); delete m[v]; store.set('picshot', m); keepFull(v, null);
      if (had) call('profiles.clearIcon', { id: v }).then((x) => { if (x && x.error) toast(x.error, true); refresh(); }, (er) => toast(String(er.message || er)));
      return r;
    };
    window.LIVE_PICSHOT = (p) => store.get('picshot', {})[p.id] || null;
    ACT.picclear = (v) => {
      call('profiles.clearIcon', { id: v }).then((r) => {
        if (r && r.error) { toast(r.error, true); return; }
        const p = D.profiles.find((x) => x.id === v); if (p) p.icon = null;
        const m = store.get('picshot', {}); delete m[v]; store.set('picshot', m); keepFull(v, null);
        render(); refresh();
      }, (e) => toast(String(e.message || e), true));
      return false;
    };
    ACT.dosetpic = (v, el) => {
      const s = (D.shots || []).find((x) => x[0] === el.dataset.x); if (!s) return false;
      const m = store.get('picshot', {}); m[v] = s[0]; store.set('picshot', m); keepFull(v, null); render();
      setIcon(v, s[4] || s[3]).catch((e) => toast(String(e.message || e), true));
      return false;
    };
    // Copied into the backgrounds folder by Rust, which answers with the `appearance` event above.
    ACT.picupload = (v) => { soft(call('appearance.browse', { profile: v })); return false; };

    /* ---------------- Import from another client (imports.rs: detection reads, never writes, their folders) ---------------- */
    const CLIENT_NAME = { Lunar: 'Lunar Client', Badlion: 'Badlion Client', Feather: 'Feather', Vanilla: 'Minecraft Launcher' };
    let importSrc = null, importPick = {}, importProfs = {};
    const importLine = (s) => {
      if (!s.available) return 'Not installed';
      const n = (s.profiles || []).length;
      return n > 1 ? `${n} profiles · settings, keybinds, servers and HUD layout` : 'Settings, keybinds, servers and HUD layout';
    };
    // One row per client: {n, h, avail, on, k, profs: [{id, label, on}]} - a client with more than one profile lets
    // the player pick which come across, each becoming its own profile.
    window.LIVE_IMPORT = () => importSrc == null ? [{ n: 'Looking for other clients', h: '', avail: 0, on: 0, k: '', profs: [] }]
      : importSrc.map((s) => ({ n: CLIENT_NAME[s.client] || s.client, h: importLine(s), avail: s.available ? 1 : 0, on: importPick[s.client] ? 1 : 0, k: s.available ? s.client : '',
        profs: (s.profiles || []).map((x) => ({ id: x.id, label: x.label || x.id, on: !!(importProfs[s.client] || {})[x.id], mods: !!x.mods })) }));
    on('profiles.importSources', (p) => {
      importSrc = (p && p.sources) || [];
      importPick = {};
      // the other PvP clients start ticked; the plain Minecraft launcher is there to pick, not by default
      importSrc.forEach((s) => { if (s.available && s.client !== 'Vanilla') importPick[s.client] = true; });
      // each client's active profile starts ticked, the rest are the player's to add
      importProfs = {};
      importSrc.forEach((s) => { const ps = s.profiles || [], a = importPick[s.client] && (ps.find((x) => x.active) || ps[0]); importProfs[s.client] = a ? { [a.id]: true } : {}; });
      render();
    });
    const origDlg = ACT.dlg;
    ACT.dlg = (v, el, e) => { if (v === 'deleteProfile') S.delDrop = false; const r = origDlg(v, el, e); if (v === 'import') { importSrc = null; soft(call('profiles.importSources')); } return r; };
    ACT.impsel = (v) => { if (v) importPick[v] = !importPick[v]; };
    ACT.impprof = (v) => { const i = v.indexOf('|'), c = v.slice(0, i), id = v.slice(i + 1), m = importProfs[c] = importProfs[c] || {}; m[id] = !m[id]; importPick[c] = Object.values(m).some(Boolean); };
    // The client's own row: every profile on or off; a client without profiles is ticked itself.
    ACT.imp16c = (v) => { const src = (importSrc || []).find((x) => x.client === v); if (!src) return; const ps = src.profiles || []; if (!ps.length) { importPick[v] = !importPick[v]; return; } ACT.impall(v); importPick[v] = Object.values(importProfs[v]).some(Boolean); };
    ACT.impall = (v) => { const src = (importSrc || []).find((x) => x.client === v); if (!src) return; const ps = src.profiles || [], m = importProfs[v] = importProfs[v] || {}, all = ps.every((x) => m[x.id]); ps.forEach((x) => { m[x.id] = !all; }); };
    const importPicked = () => (importSrc || []).filter((s) => s.available && importPick[s.client]);
    // One call per picked profile (each becomes its own Sour Client profile); a client with profiles but none ticked
    // brings its settings without a HUD layout; what to bring across rides on every call (imports.rs flags).
    const runImport = (picked) => {
      const b = S.impBring || [];
      const jobs = [];
      picked.forEach((s) => {
        const base = { source: s.client, gameSettings: b[0] !== false, optifine: b[1] !== false, servers: b[2] !== false, hudLayout: b[3] !== false, extraMods: b[4] !== false };
        const ps = (s.profiles || []).filter((x) => (importProfs[s.client] || {})[x.id]);
        if (base.extraMods && ps.some((x) => x.mods)) toast('Importing. Extra mods can take a minute.');
        if (!(s.profiles || []).length) jobs.push(base);
        else if (!ps.length) jobs.push(Object.assign({}, base, { hudLayout: false }));
        ps.forEach((x) => jobs.push(Object.assign({}, base, { profile: x.id, profileLabel: x.label || x.id })));
      });
      return jobs.reduce((chain, j) => chain.then(() => call('profiles.import', j).then((r) => { if (r && r.error) toast(r.error, true); })), Promise.resolve())
        .catch((e) => toast(String(e.message || e), true)).then(() => refresh());
    };
    window.LIVE_IMPORT_RUN = () => runImport(importPicked());
    ACT.doimport = () => {
      const picked = importPicked();
      if (!picked.length) { toast('Select a client to import from'); return false; }
      V.closeDlg(() => runImport(picked));
      return false;
    };
    on('profiles.importDone', (p) => {
      if (!p) return;
      const n = Array.isArray(p.copied) ? p.copied.length : 0;
      const left = p.modsLeft || [], some = left.slice(0, 3).join(', ') + (left.length > 3 ? ` and ${left.length - 3} more` : '');
      toast((p.error ? p.error : n ? `Made ${p.profile}: ${n} ${n === 1 ? 'thing' : 'things'} copied across` : `Made ${p.profile}. There was nothing to copy`)
        + (p.modsError ? '. Your extra mods couldn’t be read' : left.length ? `. Couldn’t add ${some}` : ''), !!(p.error || p.modsError || left.length));
      refresh();
    });

    /* ---------------- Profile detail: resource packs (packs.rs; on/off + order = the instance's options.txt) ---------------- */
    const packs = {}, packLoading = {}, packProg = {}, packFail = {};
    function applyPacks(id, r) {
      if (!r || !Array.isArray(r.packs)) return;
      // g = the folder the pack sits in (one level deep), mc = the versions its pack_format was made for
      packs[id] = r.packs.map((k) => ({ name: k.name, t: k.title || k.name, d: k.desc || '', g: k.group || '', mc: k.mc || '', other: !!k.otherVersion, icon: k.icon || null, on: !!k.on, order: k.order || 0 }));
      const p = D.profiles.find((x) => x.id === id); if (p) p.packs = packs[id].length;
    }
    const loadPacks = (id) => {
      if (packLoading[id]) return packLoading[id];
      packLoading[id] = soft(call('packs.list', { profileId: id })).then((r) => { delete packLoading[id]; delete packProg[id]; if (r && Array.isArray(r.packs)) delete packFail[id]; else packFail[id] = Date.now(); applyPacks(id, r); render(); });
      return packLoading[id];
    };
    // read only when the tab shows: a first read of a big shared folder takes a moment
    window.LIVE_PACKS = (p) => { if (!packs[p.id]) { if (!(Date.now() - packFail[p.id] < 5000)) loadPacks(p.id); return []; } return packs[p.id]; };
    window.PACKS_FAIL = (p) => !!packFail[p.id];
    window.PACKS_BUSY = (p) => !!packLoading[p.id];
    // How far the read is: packs.rs pushes {done, total} up to ten times a second.
    let packTimer = 0;
    const packDraw = () => { if (!packTimer) packTimer = setTimeout(() => { packTimer = 0; render(); }, 60); };
    window.PACKS_PROG = (p) => packProg[p.id] || null;
    on('packs.progress', (p) => { if (p && p.profileId && packLoading[p.profileId]) { packProg[p.profileId] = { done: p.done || 0, total: p.total || 0 }; packDraw(); } });
    const savePacks = (id, on) => soft(call('packs.set', { profileId: id, on })).then((r) => {
      if (!r || r.error) { toast((r && r.error) || 'Couldn’t change your packs. Try again.', true); return loadPacks(id); }
      applyPacks(id, r); render();
      if (r && r.running) toast('Close the game to change packs here, or change them in game.');
    });
    const onList = (id) => (packs[id] || []).filter((k) => k.on).sort((a, b) => a.order - b.order).map((k) => k.name);
    ACT.packon = (v) => {
      const id = S.detail, k = (packs[id] || []).find((x) => x.name === v); if (!k) return false;
      // a pack switched on goes to the top, as the game's own menu puts it
      const on = k.on ? onList(id).filter((n) => n !== v) : [v, ...onList(id)];
      k.on = !k.on; render();
      savePacks(id, on);
      return false;
    };
    ACT.packfolder = () => { call('packs.openFolder', { profileId: S.detail }).then((r) => { if (r && r.error) toast(r.error, true); }).catch((e) => toast(String(e.message || e), true)); return false; };
    ACT.packadd = () => { call('packs.add', { profileId: S.detail }).catch((e) => toast(String(e.message || e), true)); return false; };
    on('packs.changed', (p) => { if (p && p.profileId) loadPacks(p.profileId); });
    // drag an on pack up or down to change its order
    let dragPack = null;
    const win = document.getElementById('win');
    win.addEventListener('dragstart', (e) => { const row = e.target.closest && e.target.closest('[data-pack]'); if (!row) return; dragPack = row.dataset.pack; e.dataTransfer.effectAllowed = 'move'; });
    win.addEventListener('dragover', (e) => { if (dragPack && e.target.closest('[data-pack]')) e.preventDefault(); });
    win.addEventListener('drop', (e) => {
      const row = e.target.closest('[data-pack]'); const from = dragPack; dragPack = null;
      if (!row || !from || row.dataset.pack === from) return;
      e.preventDefault();
      const id = S.detail, list = onList(id).filter((n) => n !== from), at = list.indexOf(row.dataset.pack);
      if (at < 0) return; // dropped on an off pack: nothing to order against
      const below = e.clientY > row.getBoundingClientRect().top + row.offsetHeight / 2;
      list.splice(below ? at + 1 : at, 0, from);
      list.forEach((n, i) => { const k = packs[id].find((x) => x.name === n); if (k) k.order = i + 1; });
      packs[id].sort((a, b) => (b.on - a.on) || (a.on ? a.order - b.order : a.t.localeCompare(b.t)));
      render(); savePacks(id, list);
    });
    win.addEventListener('dragend', () => { dragPack = null; });

    /* ---------------- Cosmetics > Wardrobe (cloak.rs: storecloak.data = owned store cloaks + accessories, goldcloak.data) ----------------
       The prototype's catalogue (IT/BY) is replaced in place by what this account owns; `face` is the store art.
       Gold cloak designs are cloak items `gold:<design>` worn in the current Gold colour and edge. */
    const ACC = ['wings', 'hat', 'glasses', 'bandana', 'necklace', 'watch', 'bracelet'];
    const SITE_CUT = 'https://sourclient.com/assets/img/store/cut/';
    let storeC = null, goldc = null;
    V.IT.length = 0; Object.keys(V.BY).forEach((k) => delete V.BY[k]);
    D.owned = Object.fromEntries(D.types.map((t) => [t.k, 0])); D.gold = []; D.incompat = {}; D.tintable = [];
    S.worn = {}; S.opts = {}; S.focus = null; S.cosState = 'ok'; D.cosWait = D.ccWait = D.skWait = true;
    // fit: [scale, x, y, z(, wrist)] in model units (±4); the prototype's sliders read ±20 from the wearer's side
    const K = 0.2;
    const fitToOpt = (f) => ({ pose: 'standing', size: f[0], up: Math.round(-f[2] / K), lr: Math.round(-f[1] / K), fb: Math.round(-f[3] / K), tint: null, wrist: f[4] || 0 });
    const optToFit = (o) => [Math.round(o.size * 100) / 100, -o.lr * K, -o.up * K, -o.fb * K, o.wrist || 0].map((v) => Math.round(v * 100) / 100);
    const parseFits = (text) => Object.fromEntries(String(text || '').split(';').map((p) => {
      const c = p.indexOf(':'); if (c <= 0) return null;
      const v = p.slice(c + 1).split(',').map(Number); if (v.length < 4 || v.some(isNaN)) return null;
      return [p.slice(0, c).trim(), [v[0] > 0 ? v[0] : 1, v[1], v[2], v[3], v[4] > 0.5 ? 1 : 0]];
    }).filter(Boolean));
    /* Accessory 3D models: storecloak.data used to carry every owned accessory's model text inline, ~10 KB each
       and ~3 MB on a big locker, re-sent on every load and every storecloak push. It now carries only `mv` (a short
       fingerprint of the model); the text comes once from storecloak.models and is kept here by id until its mv
       changes. */
    const ACC_MODELS = {};
    const accModel = (o) => o.model || (ACC_MODELS[o.id] && ACC_MODELS[o.id].mv === o.mv ? ACC_MODELS[o.id].model : '');
    const ownId = (p) => 'own:' + encodeURIComponent(p), atOf = (c) => (c.at ? { zoom: c.at[0], x: c.at[1], y: c.at[2] } : { zoom: 100, x: 0, y: 0 });
    // Own uploads (filled by the Custom cloak block below). wantCloak: the cloak being equipped; answers that arrive half way still name the old one.
    let ccLib = [], ccSaved = { path: null, on: false }, wantCloak, jobBusy = false;
    function applyCos() {
      const items = [];
      ((storeC && storeC.owned) || []).forEach((o) => items.push({ id: o.id, type: 'cloak', name: o.name, face: o.face || null, anim: o.faceGif || null, kind: 'store' }));
      if (goldc && goldc.visible) (goldc.designs || []).forEach((g) => items.push({ id: 'gold:' + g.id, type: 'cloak', name: g.name + ' cloak', face: g.face || null, kind: 'gold', design: g.id }));
      if (V.gold() || ccSaved.on) ccLib.forEach((c) => items.push({ id: ownId(c.path), type: 'cloak', name: c.name.replace(/\.[a-z]+$/i, ''), face: c.url, kind: 'own', path: c.path, at: ccSaved.on && c.path === ccSaved.path ? ccSaved.cc : atOf(c) }));
      // Accessories show the website store's cut-out render (the newer art), the old store face if it will not load.
      ACC.forEach((t) => ((storeC && storeC.acc && storeC.acc[t]) || []).forEach((o) => {
        const cut = SITE_CUT + encodeURIComponent(o.id) + '.webp?v=20261104y';
        if (o.face) window.IMG_FB[cut] = o.face;
        items.push({ id: o.id, type: t, name: o.name, face: cut, kind: 'acc', model: accModel(o), mv: o.mv });
      }));
      V.IT.length = 0; Object.keys(V.BY).forEach((k) => delete V.BY[k]);
      items.forEach((i) => { V.IT.push(i); V.BY[i.id] = i; });
      D.owned = Object.fromEntries(D.types.map((t) => [t.k, items.filter((i) => i.type === t.k).length]));
      D.gold = items.filter((i) => i.kind === 'gold').map((i) => i.id);
      D.storeNew = ((storeC && storeC.fresh) || []).map((o) => ({ name: o.name, kind: String(o.type || '').replace(/^./, (c) => c.toUpperCase()), face: o.face || SITE_CUT + encodeURIComponent(o.id) + '.webp?v=20261104y' }));
      const worn = {};
      ACC.forEach((t) => { const w = storeC && storeC.accWorn && storeC.accWorn[t]; if (w && V.BY[w]) worn[t] = w; });
      const gw = goldc && goldc.worn && 'gold:' + goldc.worn.design;
      worn.cloak = (storeC && storeC.worn && V.BY[storeC.worn]) ? storeC.worn : (gw && V.BY[gw]) ? gw : ccSaved.on && V.BY[ownId(ccSaved.path)] ? ownId(ccSaved.path) : null;
      if (wantCloak !== undefined) { if (worn.cloak === wantCloak && !jobBusy) wantCloak = undefined; else worn.cloak = wantCloak; }
      S.worn = worn;
      const fits = parseFits(storeC && storeC.accFit);
      ACC.forEach((t) => { if (worn[t] && fits[t] && !fitDraft[t]) S.opts[worn[t]] = fitToOpt(fits[t]); });
      if (S.focus && !V.BY[S.focus]) S.focus = null;
      if (!S.focus) S.focus = Object.values(worn).find(Boolean) || (items[0] && items[0].id) || null;
      S.cosState = storeC == null && goldc == null ? 'ok' : items.length ? 'ok' : 'empty';
    }
    const fitDraft = {};

    /* The 3D figure: skinview.js + sourmodel.js, the viewer the website store
       uses, drawing the player's own skin (cosmetics.preview skinOnly) wearing what is equipped, with the picked item tried on
       in its own slot. A store cloak's animated sheet comes from storecloak.preview; a Gold design from its sheet.
       One viewer while Cosmetics is open (it is a GL context); data-inj so morph() never removes it.
       RAM: every 3D viewer here (W3, the card baker CR, the hover CR.hv, SK3, CC3) is DESTROYED when the player
       leaves Cosmetics and rebuilt lazily on return. Hidden, they held ~350 MB in the GPU process for good. They
       also skip preserveDrawingBuffer (nothing reads them in a later task; toBlob runs straight after frame()). */
    const free3d = (o) => { if (!o.v) return; if (o.v.destroy) o.v.destroy(); if (o.el) o.el.remove(); o.v = null; o.el = null; };
    const W3 = { v: null, el: null, skin: null, asked: false, capes: {}, capeAsk: null, gold: {}, goldAsk: null, key: null, sk: null };
    const w3 = () => {
      if (W3.v === false) return null;
      if (!W3.v) {
        if (!window.SourSkinView || !window.SourSkinView.create) { W3.v = false; return null; }
        W3.el = document.createElement('div'); W3.el.className = 'skinstage'; W3.el.setAttribute('data-inj', '');
        const v = window.SourSkinView.create(W3.el, Object.assign({}, W3_VIEW.front, { preserve: false }));
        if (!v || !v.supported) { W3.v = false; return null; }
        W3.el.addEventListener('pointerdown', w3Took); W3.el.addEventListener('wheel', w3Took, { passive: true });
        W3.v = v;
      }
      return W3.v;
    };
    window.__w3 = W3; // test hook (cdp): the viewer's camera
    window.LIVE_3D = () => S.page === 'cosmetics' && W3.v !== false; // made after the page has painted (afterRender)
    on('cosmetics.preview', (p) => { if (p && p.cape && p.at) W3.own = { k: JSON.stringify([p.path, p.at]), p }; if (p && p.skin) { W3.skin = { skin: p.skin, slim: !!p.slim }; W3.key = null; w3push(); const h = document.getElementById('wstage3d'); if (h) h.classList.remove('wait'); crKick(); } });
    on('storecloak.preview', (p) => { if (p && p.id) { W3.capes[p.id] = p; W3.key = null; w3push(); } });
    const shownIn = (t) => { const f = S.focus && V.BY[S.focus]; return f && f.type === t ? f.id : S.worn[t]; };
    function w3push() {
      const v = w3(); if (!v || !W3.el.isConnected) return;
      if (!W3.skin) { if (!W3.asked) { W3.asked = true; soft(call('cosmetics.preview', { skinOnly: true })); } return; }
      const cid = shownIn('cloak'), c = cid && V.BY[cid];
      let cape = null, anim = null, ck = 'none', wait = false;
      if (c && c.kind === 'store') {
        const a = W3.capes[cid];
        if (a) { cape = a.cape || null; anim = a.capeSheet ? a : null; ck = 'store:' + cid; }
        else { wait = true; if (W3.capeAsk !== cid) { W3.capeAsk = cid; soft(call('storecloak.preview', { id: cid })); } }
      } else if (c && c.kind === 'gold' && goldc) {
        const k = [c.design, goldc.colour, goldc.edge].join('|');
        if (W3.gold[k]) { cape = W3.gold[k]; ck = 'gold:' + k; }
        else { wait = true; if (W3.goldAsk !== k) { W3.goldAsk = k; soft(call('goldcloak.data', { design: c.design, colour: goldc.colour, edge: goldc.edge })).then((r) => { if (r && r.sheet) { W3.gold[k] = r.sheet; w3push(); } }); } }
      } else if (c && c.kind === 'own') { // laid out by the launcher where it was saved
        const k = JSON.stringify([c.path, [c.at.zoom, c.at.x, c.at.y]]);
        if (W3.own && W3.own.k === k) { cape = W3.own.p.cape; anim = W3.own.p.capeSheet ? W3.own.p : null; ck = 'own:' + k; W3.ownAsk = null; }
        else { wait = true; if (W3.ownAsk !== k) { W3.ownAsk = k; soft(call('cosmetics.preview', { path: c.path, zoom: c.at.zoom, x: c.at.x, y: c.at.y })); } }
      }
      const sk = W3.skin.skin.length + '|' + W3.skin.skin.slice(-64) + '|' + W3.skin.slim, key = sk + '|' + ck;
      // A cape still on its way keeps the last one on, so changing capes never shows a bare back in between.
      if (W3.key !== key && !(wait && W3.sk === sk)) {
        v.setModel(Object.assign({ skin: W3.skin.skin, slim: W3.skin.slim, cape }, anim ? { capeSheet: anim.capeSheet, capeCols: anim.capeCols, capeFrames: anim.capeFrames, capeDelayMs: anim.capeDelayMs } : { capeSheet: null }));
        W3.key = key; W3.sk = sk;
      }
      if (v.setAccessories) v.setAccessories(ACC.map((t) => {
        const id = shownIn(t), it = id && V.BY[id];
        return it && it.model ? { model: it.model, type: t, fit: S.opts[id] ? optToFit(S.opts[id]) : null } : null;
      }).filter(Boolean));
      const f = S.focus && V.BY[S.focus];
      if (v.setWingMode) v.setWingMode(f && f.type === 'wings' && S.opts[f.id] ? ({ flying: 'fly', crouched: 'fold' }[S.opts[f.id].pose] || 'idle') : 'idle');
    }
    /* The locker camera: picking an item glides the
       camera to the spot it dresses, and Front / Back / Whole body frame the figure. Dragging and the wheel stay
       free; the glide starts from wherever the player left the camera, the short way round. */
    const W3_CAM = {
      cloak: { yaw: Math.PI * 0.9, pitch: 0.1, distance: 98, targetY: 16 }, wings: { yaw: Math.PI * 0.84, pitch: 0.12, distance: 152, targetY: 17 }, hat: { yaw: 0.5, pitch: 0.14, distance: 80, targetY: 23 }, bandana: { yaw: 0.4, pitch: 0.1, distance: 74, targetY: 23 },
      glasses: { yaw: 0.35, pitch: 0.06, distance: 72, targetY: 23 }, necklace: { yaw: 0.25, pitch: 0.1, distance: 82, targetY: 20 }, watch: { yaw: 1.2, pitch: 0.1, distance: 74, targetY: 14 }, bracelet: { yaw: -1.2, pitch: 0.1, distance: 74, targetY: 14 },
    };
    const CAPE_SIDE = { yaw: Math.PI * 0.66, pitch: 0.08, distance: 104, targetY: 16 };
    const W3_VIEW = { front: { yaw: 0.3, pitch: 0.08, distance: 100, targetY: 16 }, back: { yaw: Math.PI * 0.94, pitch: 0.1, distance: 104, targetY: 16 }, whole: { yaw: 1.25, pitch: 0.08, distance: 104, targetY: 16 } };
    // Closer while the item is being adjusted, further away when the preview is narrow, so nothing is cut off.
    const w3Fit = (to, el = W3.el) => { const r = el && el.getBoundingClientRect(), n = r && r.width && r.height ? Math.max(1, Math.min(1.7, 0.66 / (r.width / r.height))) : 1; return Object.assign({}, to, { distance: to.distance * n * (S.gear && el === W3.el ? 0.72 : 1) }); };
    let w3Glide = 0;
    const w3Aim = (view) => {
      const to = w3Fit(view);
      const v = W3.v, cam = v && v.camera ? v.camera() : null;
      if (!cam || !v.frame) return;
      if (document.body.classList.contains('no-motion')) { v.frame(to); return; }
      const from = { yaw: cam.yaw, pitch: cam.pitch, distance: cam.distance, targetY: cam.targetY, targetX: cam.targetX || 0 };
      let dy = (to.yaw != null ? to.yaw : from.yaw) - from.yaw;
      dy = Math.atan2(Math.sin(dy), Math.cos(dy));
      const t0 = performance.now(), my = ++w3Glide;
      const step = (now) => {
        if (my !== w3Glide) return;
        const k = Math.min(1, (now - t0) / 520), e = 1 - Math.pow(1 - k, 3), f = { yaw: from.yaw + dy * e };
        ['pitch', 'distance', 'targetY', 'targetX'].forEach((n) => { const b = to[n] != null ? to[n] : n === 'targetX' ? 0 : from[n]; f[n] = from[n] + (b - from[n]) * e; });
        v.frame(f);
        if (k < 1) requestAnimationFrame(step);
      };
      requestAnimationFrame(step);
    };
    ACT.v3view = (k) => { S.v3view = k; W3.aimed = S.focus + (S.gear ? '|adjust' : ''); render(); const f = V.BY[S.focus]; w3Aim(k === 'whole' && f && f.type === 'cloak' ? CAPE_SIDE : W3_VIEW[k] || W3_VIEW.whole); };
    // A drag or wheel turn ends the glide and the view pick (the buttons stop claiming a view that was left).
    const w3Took = () => { w3Glide++; if (S.v3view) { S.v3view = null; const b = document.querySelector('.v3views .on'); if (b) b.classList.remove('on'); } };
    const w3AimFocus = () => {
      const at = S.focus + (S.gear ? '|adjust' : ''); if (W3.aimed === at) return;
      // it opens facing you: the item picked for you on load does not turn it round
      if (!S.gear && (W3.aimed == null || W3.aimed === 'null')) { if (W3.aimed == null) { W3.v.frame(w3Fit(W3_VIEW.front)); W3.v.gaze(W3_VIEW.front.yaw * 0.6, 0); } W3.aimed = at; return; }
      const was = V.BY[String(W3.aimed || '').replace(/\|adjust$/, '')], now = V.BY[S.focus];
      if (was && now && was.type === 'cloak' && now.type === 'cloak') { W3.aimed = at; return; } // from cape to cape the view stays where it is
      W3.aimed = at;
      const f = S.focus && V.BY[S.focus];
      if (!f) return;
      S.v3view = null;
      document.querySelectorAll('.v3views .on').forEach((b) => b.classList.remove('on'));
      w3Aim(W3_CAM[f.type] || W3_VIEW.whole);
    };
    const prevAfter = V.HOOK.afterRender;
    V.HOOK.afterRender = () => {
      if (prevAfter) prevAfter();
      const host = document.getElementById('wstage3d');
      if (!host) {
        if (W3.v && W3.el && W3.el.isConnected) { W3.v.stop(); W3.el.remove(); }
        crLeave();
        // left Cosmetics altogether (a tab switch inside it keeps the figure, so coming back is instant)
        if (S.page !== 'cosmetics') { free3d(W3); W3.key = W3.sk = null; delete W3.aimed; if (CR.hv) { free3d({ v: CR.hv, el: CR.hel }); CR.hv = null; CR.hel = null; } }
        return;
      }
      host.classList.toggle('wait', !W3.skin);
      if (!W3.v) { clearTimeout(W3.t); W3.t = setTimeout(() => { if (!document.getElementById('wstage3d')) return; if (!w3()) { render(); return; } V.HOOK.afterRender(); }, 40); return; }
      if (W3.el.parentNode !== host) { host.appendChild(W3.el); W3.v.start(); if (W3.v.setPlaying) W3.v.setPlaying(true); }
      w3push();
      w3AimFocus();
      crKick();
      const over = document.querySelector('#win .citem:hover'); if (over) crHover(over); else crLeave();
    };
    /* Cosmetic cards drawn by the 3D figure (rather than the website's cut-out renders on a stock skin).
       Each wings / accessory card is a still of the player's own skin wearing that one
       item, from one hidden viewer, made in the background a few at a time; hovering a card puts a second, live
       viewer in it that plays the item (wings breathe, accessories run their animation). Cloaks keep their flat
       art and their GIF on hover. Stills are blob URLs keyed by item, dropped when the skin changes. */
    const CR_CAM = {
      cloak: { yaw: Math.PI * 0.76, pitch: 0.1, distance: 74, targetY: 14.5 },
      wings: { yaw: Math.PI * 0.86, pitch: 0.14, distance: 104, targetY: 19 }, hat: { yaw: 0.55, pitch: 0.2, distance: 44, targetY: 27.5 },
      glasses: { yaw: 0.45, pitch: 0.05, distance: 36, targetY: 26 }, bandana: { yaw: 0.45, pitch: 0.08, distance: 40, targetY: 25 },
      necklace: { yaw: 0.3, pitch: 0.14, distance: 46, targetY: 21.5 }, watch: { yaw: 1.45, pitch: 0.14, distance: 46, targetY: 13.5 },
      bracelet: { yaw: -1.45, pitch: 0.14, distance: 46, targetY: 13.5 },
    };
    /* A cape sheet (64 x 32 units) made from the flat picture, for the card stills only: outside, inside and the edges in its average colour. */
    const capeSheetOf = (it) => new Promise((ok) => {
      const img = new Image(); img.crossOrigin = 'anonymous'; img.onerror = () => ok(null);
      img.onload = () => { try {
        const u = 12, w = img.naturalWidth, h = img.naturalHeight, at = it.at || { zoom: 100, x: 0, y: 0 }, c = document.createElement('canvas'), f = document.createElement('canvas');
        c.width = 64 * u; c.height = 32 * u; f.width = 10 * u; f.height = 16 * u; const g = c.getContext('2d', { willReadFrequently: true }), fg = f.getContext('2d', { willReadFrequently: true });
        if (w === 64 && h === 32) { g.imageSmoothingEnabled = false; g.drawImage(img, 0, 0, c.width, c.height); ok(c.toDataURL()); return; }
        const k = Math.max(f.width / w, f.height / h) * at.zoom / 100, px = f.width / 250;
        fg.drawImage(img, 0, 0, 1, 1); fg.drawImage(img, 0, 0, w, h, 0, 0, 1, 1); const d = fg.getImageData(0, 0, 1, 1).data; fg.clearRect(0, 0, 1, 1);
        g.fillStyle = `rgb(${d[0]},${d[1]},${d[2]})`; g.fillRect(0, 0, 22 * u, 17 * u); fg.fillStyle = g.fillStyle; fg.fillRect(0, 0, f.width, f.height);
        fg.drawImage(img, (f.width - w * k) / 2 + at.x * px, (f.height - h * k) / 2 + at.y * px, w * k, h * k);
        g.drawImage(f, u, u); g.save(); g.translate(22 * u, u); g.scale(-1, 1); g.drawImage(f, 0, 0); g.restore(); ok(c.toDataURL());
      } catch (e) { ok(null); } };
      img.src = it.face;
    });
    const crKind = (i) => CR_CAM[i.type] && (i.type === 'cloak' ? i.face : i.model), crId = (i) => (i.type === 'cloak' ? i.id + '|' + String(i.face).slice(-48) + '|' + JSON.stringify(i.at || 0) : i.id);
    const CR = { v: null, el: null, skinKey: null, ready: false, pics: {}, queued: new Set(), queue: [], running: false, hv: null, hel: null, hid: null, flat: new Set(), toSave: [] };
    window.CARD_PIC = (id) => (V.BY[id] && CR.pics[crId(V.BY[id])]) || null;
    // A card whose 3D picture is on its way shows a placeholder, so it changes once instead of twice.
    const crOff = () => CR.v === false || W3.v === false || CR.noSkin;
    window.CARD_WAIT = (id) => { const i = V.BY[id]; return !!i && !crOff() && !CR.flat.has(crId(i)) && !!(crKind(i) || (CR_CAM[i.type] && i.mv && !CR.noModels)); };
    /* The pictures are kept on this PC (IndexedDB) by skin and item, so the page opens finished after the first time.
       Any failure here just means they are drawn again. */
    const crHash = (s) => { let a = 5381, b = 52711; for (let i = 0; i < s.length; i++) { const c = s.charCodeAt(i); a = (a * 33) ^ c; b = (b * 31) ^ c; } return (a >>> 0).toString(36) + (b >>> 0).toString(36); };
    const crKey = (i) => 'v1|' + CR.skinHash + '|' + crHash(i.type === 'cloak' ? i.id + '|' + i.face + '|' + JSON.stringify(i.at || 0) : i.id + '|' + i.model);
    const crDb = new Promise((ok) => { try { const r = indexedDB.open('sour-cards', 1); r.onupgradeneeded = () => r.result.createObjectStore('p'); r.onsuccess = () => ok(r.result); r.onerror = r.onblocked = () => ok(null); } catch (e) { ok(null); } });
    const crSaved = (hash) => Promise.race([new Promise((ok) => setTimeout(() => ok({}), 1200)), crDb.then((db) => new Promise((ok) => {
      if (!db) { ok({}); return; }
      try {
        const st = db.transaction('p').objectStore('p'), at = IDBKeyRange.bound('v1|' + hash + '|', 'v1|' + hash + '|\uffff'), out = {};
        const r = st.openCursor(at); r.onerror = () => ok(out);
        r.onsuccess = () => { const c = r.result; if (!c) { ok(out); return; } out[c.key] = c.value; c.continue(); };
      } catch (e) { ok({}); }
    }))]);
    // Saved together once the page has settled: one at a time held up the page that was still drawing.
    const crSave = () => { const l = CR.toSave.splice(0); if (l.length) Promise.all([crDb, ...l.map((x) => x[1].arrayBuffer())]).then(([db, ...bufs]) => { if (!db) return;
      const st = db.transaction('p', 'readwrite').objectStore('p'), n = st.count();
      n.onsuccess = () => { if (n.result > 1500) st.clear(); l.forEach(([key, b], i) => st.put({ buf: bufs[i], type: b.type }, key)); }; // shortcut: old skins go all at once, evict by age if people switch skins a lot
    }).catch(() => { /* drawn again next time */ }); };
    const crShow = (id, url) => document.querySelectorAll(`.citem[data-v="${CSS.escape(id)}"] .m`).forEach((m) => {
      let img = m.querySelector(':scope > img');
      if (!img) { img = document.createElement('img'); img.alt = ''; img.draggable = false; img.setAttribute('data-ld', ''); img.setAttribute('data-fb', ''); m.prepend(img); }
      img.className = 'img-in r3'; delete img.dataset.anim; img.src = url; m.classList.remove('cape', 'pend');
    });
    const crFlat = (it) => { CR.flat.add(crId(it)); render(); };
    // Cards on screen come first; the rest wait while the pointer moves or the page scrolls.
    let crMoved = 0;
    ['pointermove', 'wheel', 'scroll'].forEach((n) => window.addEventListener(n, () => { crMoved = performance.now(); }, { passive: true, capture: true }));
    const crSeen = () => {
      const now = performance.now();
      if (!CR.seen || now - CR.seenAt > 250) {
        CR.seenAt = now; CR.seen = new Set();
        const box = document.querySelector('.cgrid') && document.querySelector('.cgrid').closest('.scroll'), r = box && box.getBoundingClientRect();
        if (r) for (const c of box.querySelectorAll('.citem[data-v]')) { const q = c.getBoundingClientRect(); if (q.top > r.bottom) break; if (q.bottom > r.top) CR.seen.add(c.dataset.v); }
      }
      return CR.seen;
    };
    window.__cr = CR; // test hook (cdp)
    const crView = () => {
      if (CR.v === false) return null;
      if (!CR.v) {
        if (!window.SourSkinView || !window.SourSkinView.create) { CR.v = false; return null; }
        CR.el = document.createElement('div');
        CR.el.style.cssText = 'position:fixed;left:-10000px;top:0;width:220px;height:220px;pointer-events:none';
        document.body.appendChild(CR.el);
        const v = window.SourSkinView.create(CR.el, { yaw: 0.5, distance: 60, preserve: false, still: true });
        if (!v || !v.supported) { CR.v = false; return null; }
        CR.v = v; CR.vKey = null;
      }
      return CR.v;
    };
    const crSkinKey = () => W3.skin && W3.skin.skin.length + '|' + W3.skin.skin.slice(-64) + '|' + W3.skin.slim;
    function crKick() {
      if (S.page !== 'cosmetics') return;
      if (!W3.skin) { if (!CR.skinT) CR.skinT = setTimeout(() => { CR.skinT = 0; if (!W3.skin && S.page === 'cosmetics') { CR.noSkin = true; render(); } }, 8000); return; }
      CR.noSkin = false;
      const key = crSkinKey();
      if (CR.skinKey !== key) {
        Object.values(CR.pics).forEach((u) => { try { URL.revokeObjectURL(u); } catch (e) {} });
        CR.pics = {}; CR.queued.clear(); CR.queue = []; CR.flat.clear(); CR.skinKey = key; CR.skinHash = crHash(W3.skin.skin + W3.skin.slim); CR.saved = null;
        crSaved(CR.skinHash).then((m) => { if (CR.skinKey === key) { CR.saved = m; crKick(); } });
      }
      if (!CR.saved) return;
      V.IT.forEach((i) => {
        if (!crKind(i) || CR.pics[crId(i)] || CR.queued.has(crId(i))) return;
        const s = CR.saved[crKey(i)]; if (!s) return;
        crShow(i.id, CR.pics[crId(i)] = URL.createObjectURL(new Blob([s.buf], { type: s.type })));
      });
      V.IT.forEach((i) => { if (crKind(i) && !CR.pics[crId(i)] && !CR.queued.has(crId(i))) { CR.queued.add(crId(i)); CR.queue.push(i.id); } });
      if (!CR.queue.length) return;
      // the baker exists only while there is something to bake (crStep gives its context back after the last still)
      clearTimeout(CR.freeT);
      const v = crView(); if (!v) return;
      if (CR.vKey !== key) { CR.vKey = key; CR.ready = false; CR.cur = null; v.setModel({ skin: W3.skin.skin, slim: W3.skin.slim, cape: null }); }
      if (!CR.running) { CR.running = true; setTimeout(crStep, 60); }
    }
    function crStep() {
      const v = CR.v;
      if (!v || !CR.queue.length) {
        CR.running = false;
        // toBlob copied its last frame when it was called; a second later nothing can still need the context
        clearTimeout(CR.freeT);
        CR.freeT = setTimeout(() => { crSave(); if (!CR.running && !CR.queue.length && CR.v) { free3d(CR); CR.vKey = null; CR.cur = null; } }, 1000);
        return;
      }
      if (!CR.ready) {
        // the skin decodes asynchronously; nothing is worth a still until it has
        if (!(v.probe && v.probe().skin)) { setTimeout(crStep, 120); return; }
        CR.ready = true;
      }
      // One item at a time: dress, wait for its atlas to reach the GPU (first use of an atlas only), then take the still.
      const moving = performance.now() - crMoved < 160, seen = crSeen();
      if (!CR.cur) {
        const n = CR.queue.findIndex((q) => seen.has(q));
        if (n < 0 && moving) { setTimeout(crStep, 100); return; }
        if (n > 0) CR.queue.unshift(CR.queue.splice(n, 1)[0]);
      }
      const key = CR.skinKey, id = CR.queue[0], it = V.BY[id];
      if (!it || !crKind(it)) { CR.queue.shift(); setTimeout(crStep, 0); return; }
      if (CR.cur !== id) {
        CR.cur = id; CR.waits = 0; CR.sheet = it.type === 'cloak' ? undefined : null;
        if (it.type === 'cloak') capeSheetOf(it).then((s) => { if (CR.cur === id) { CR.sheet = s || false; if (s) v.setModel({ skin: W3.skin.skin, slim: W3.skin.slim, cape: s }); } });
        else v.setModel({ skin: W3.skin.skin, slim: W3.skin.slim, cape: null });
        v.setAccessories(it.type === 'cloak' ? [] : [{ model: it.model, type: it.type }]);
        if (v.setWingMode) v.setWingMode('idle');
      }
      if (CR.sheet === false) { CR.queue.shift(); CR.cur = null; crFlat(it); setTimeout(crStep, 0); return; } // unreadable picture: its card keeps the flat one
      if ((CR.sheet === undefined || !v.capeReady() || (v.accReady && !v.accReady())) && CR.waits++ < 60) { setTimeout(crStep, 30); return; }
      const pid = crId(it), saveAs = crKey(it), whole = CR.waits < 60; CR.queue.shift(); CR.cur = null;
      v.frame(CR_CAM[it.type]);
      v.canvas().toBlob((b) => {
        if (CR.skinKey !== key) return;
        if (!b) { crFlat(it); return; }
        crShow(id, CR.pics[pid] = URL.createObjectURL(b));
        if (whole) CR.toSave.push([saveAs, b]);
      }, 'image/webp', 0.92);
      setTimeout(crStep, seen.has(id) ? (moving ? 40 : 16) : 70);
    }
    // The hovered card's live viewer: one for the page, moved into whichever card the pointer is over.
    function crHover(card) {
      const id = card && card.dataset.v, it = id && V.BY[id];
      if (CR.hid === id && CR.hel && CR.hel.isConnected) return;
      crLeave();
      if (!it || it.type === 'cloak' || !CR_CAM[it.type] || !it.model || !CR.pics[crId(it)] || !W3.skin || !window.SourSkinView || CR.hv === false) return;
      if (!CR.hv) {
        CR.hel = document.createElement('div'); CR.hel.className = 'crlive'; CR.hel.setAttribute('data-inj', '');
        const v = window.SourSkinView.create(CR.hel, { yaw: 0.5, distance: 60, preserve: false });
        if (!v || !v.supported) { CR.hv = false; return; }
        CR.hv = v;
      }
      const m = card.querySelector('.m'); if (!m) return;
      CR.hid = id;
      m.appendChild(CR.hel);
      CR.hv.setModel({ skin: W3.skin.skin, slim: W3.skin.slim, cape: null });
      CR.hv.setAccessories([{ model: it.model, type: it.type }]);
      if (CR.hv.setWingMode) CR.hv.setWingMode('idle');
      CR.hv.frame(CR_CAM[it.type]);
      if (CR.hv.setPlaying) CR.hv.setPlaying(true);
      CR.hv.start();
      // shown once the skin and the item's picture are both in, so the still never gives way to a half drawn figure
      const live = () => { if (CR.hid !== id || !CR.hv) return; if (CR.hv.accReady() && CR.hv.probe().skin) requestAnimationFrame(() => { if (CR.hid === id) m.classList.add('live'); }); else setTimeout(live, 40); };
      setTimeout(live, 40);
    }
    function crLeave() {
      if (!CR.hid) return;
      CR.hid = null;
      if (CR.hv) { if (CR.hv.setPlaying) CR.hv.setPlaying(false); CR.hv.stop(); }
      if (CR.hel && CR.hel.parentNode) { CR.hel.parentNode.classList.remove('live'); CR.hel.remove(); }
    }
    document.addEventListener('mouseover', (e) => {
      if (S.page !== 'cosmetics') return;
      const card = e.target.closest && e.target.closest('.citem');
      if (card) crHover(card); else crLeave();
    });
    // Skins tab: the same WebGL figure as the wardrobe, wearing the picked saved skin (arms follow Classic / Slim).
    const SK3 = { v: null, el: null, key: null };
    const sk3 = () => {
      if (SK3.v === false) return null;
      if (!SK3.v) {
        if (!window.SourSkinView || !window.SourSkinView.create) { SK3.v = false; return null; }
        SK3.el = document.createElement('div'); SK3.el.className = 'skinstage'; SK3.el.setAttribute('data-inj', '');
        const v = window.SourSkinView.create(SK3.el, { yaw: 0.4, distance: 84, preserve: false });
        if (!v || !v.supported) { SK3.v = false; return null; }
        SK3.v = v;
      }
      return SK3.v;
    };
    window.LIVE_SK3D = () => S.page === 'cosmetics' && S.cosTab === 'skins' && !!sk3();
    // Every figure on screen looks at the pointer, and back at you when the pointer rests or it is turned away.
    let gazeT = 0;
    window.addEventListener('pointermove', (e) => {
      if (S.page !== 'cosmetics') return;
      const vs = [W3, SK3, CC3].filter((o) => o.v && o.el && o.el.isConnected); if (!vs.length) return;
      const cl = (x, m) => Math.max(-m, Math.min(m, x)), yaw = (o) => { const y = o.v.camera().yaw; return Math.atan2(Math.sin(y), Math.cos(y)); };
      vs.forEach((o) => { const r = o.el.getBoundingClientRect(); if (!r.width) return; const y = yaw(o), back = Math.abs(y) > 1.7, dx = (e.clientX - r.left - r.width / 2) / r.width;
        o.v.gaze(back ? cl(-dx * 0.5, 0.5) : cl(y * 0.7 + dx * 0.9, 0.95), cl((e.clientY - r.top - r.height * 0.24) / r.height * 0.7, 0.42)); });
      clearTimeout(gazeT); gazeT = setTimeout(() => vs.forEach((o) => { if (!o.v) return; const y = yaw(o); o.v.gaze(Math.abs(y) > 1.7 ? 0 : cl(y * 0.6, 0.6), 0); }), 4000);
    }, { passive: true });
    const prevAfterSk = V.HOOK.afterRender;
    V.HOOK.afterRender = () => {
      if (prevAfterSk) prevAfterSk();
      const host = document.getElementById('skstage3d');
      if (!host) { if (SK3.v && SK3.el && SK3.el.isConnected) { SK3.v.stop(); SK3.el.remove(); } if (S.page !== 'cosmetics') { free3d(SK3); SK3.key = null; } return; }
      if (SK3.el.parentNode !== host) { host.appendChild(SK3.el); SK3.v.start(); if (SK3.v.setPlaying) SK3.v.setPlaying(true); SK3.key = null; }
      const sk = D.skins[S.skinSel]; if (!sk || !sk.src) return;
      const slim = S.skinModel === 'slim', key = sk.src.length + ':' + sk.src.slice(-24) + ':' + slim;
      if (SK3.key !== key) { SK3.v.setModel({ skin: sk.src, slim, cape: null }); SK3.key = key; }
    };
    // A fresh owned list re-arms the preview ask for any cloak still without one (an ask made before the
    // launcher had read the store could come back empty).
    // Fetches the model text of any owned accessory not already held at its current mv (see ACC_MODELS).
    let modelsP = null;
    const fetchModels = () => {
      if (modelsP || !storeC || !storeC.acc) return;
      const ids = [];
      ACC.forEach((t) => (storeC.acc[t] || []).forEach((o) => { if (o.mv && !o.model && !(ACC_MODELS[o.id] && ACC_MODELS[o.id].mv === o.mv)) ids.push(o.id); }));
      if (!ids.length) return;
      modelsP = soft(call('storecloak.models', { ids })).then((r) => {
        modelsP = null;
        CR.noModels = true; // whatever has no model now keeps its flat picture
        if (!r || r.error || !r.models) { render(); return; }
        Object.assign(ACC_MODELS, r.models);
        applyCos(); render();
        if (S.page === 'cosmetics') { w3push(); crKick(); }
      });
    };
    const adoptStore = (d) => { if (d && !d.error && 'owned' in d) { const was = storeC && JSON.stringify(storeC.owned); storeC = d; if (was !== JSON.stringify(d.owned)) W3.capeAsk = null; applyCos(); render(); if (S.page === 'cosmetics') w3push(); fetchModels(); } };
    const adoptGold = (d) => { if (d && !d.error) { goldc = d; applyCos(); render(); } };
    const loadCos = () => Promise.all([
      soft(call('storecloak.data', { lean: true })).then((d) => { if (d && !d.error && 'owned' in d) { storeC = d; cosAt = Date.now(); } else if (!storeC) S.cosState = 'error'; }),
      soft(call('goldcloak.data', goldPick)).then((d) => { if (d && !d.error) goldc = d; }),
    ]).then(() => { D.cosWait = false; if (storeC) applyCos(); render(); fetchModels(); });
    /* Opening Cosmetics: storecloak.data is ~3 MB on a big locker (every accessory's 3D model inline), ~150 ms
       of IPC and parsing even when the launcher answers from memory, and it was asked again on every visit and tab. A
       visit now reuses an answer under 30 s old, and one already on its way. What changes it (an equip, a purchase,
       another account) still reloads it: equips call loadCos, the launcher pushes `storecloak`/`cloak`, and an account
       switch drops storeC. */
    let cosAt = 0, cosP = null;
    const loadCosIfStale = () => {
      if (storeC && Date.now() - cosAt < 30000) return Promise.resolve();
      if (!cosP) cosP = loadCos().finally(() => { cosP = null; });
      return cosP;
    };
    on('storecloak', adoptStore);
    on('cloak', () => loadCos());
    window.LIVE_NOFIT = (f) => !f || f.type === 'cloak';
    const errOr = (r, fn) => { if (r && r.error) { wantCloak = undefined; toast(r.error, true); applyCos(); render(); return; } return fn(r); };
    const wearReal = (id) => {
      const it = V.BY[id]; if (!it) return Promise.resolve();
      if (it.kind === 'acc') return call('storeacc.equip', { type: it.type, id }).then((r) => errOr(r, adoptStore));
      if (it.kind === 'store') return call('storecloak.equip', { id }).then((r) => errOr(r, (x) => { adoptStore(x); return loadCos(); }));
      if (it.kind === 'own') { checking(); return call('cloak.select', { path: it.path }).then((r) => { if (r && r.error) S.ccCheck = 'none'; return errOr(r, (x) => { applyCC(x); return loadCos(); }); }); }
      const sel = { design: it.design, colour: (goldc && goldc.colour) || 'gold', edge: (goldc && goldc.edge) || 'solid' };
      return call('goldcloak.equip', sel).then((r) => errOr(r, (x) => { adoptGold(x); return loadCos(); }));
    };
    const takeOff = (id) => {
      const it = V.BY[id]; if (!it) return Promise.resolve();
      if (it.kind === 'acc') return call('storeacc.equip', { type: it.type, id: null }).then((r) => errOr(r, adoptStore));
      if (it.kind === 'own') return call('cloak.setEnabled', { on: false }).then((r) => errOr(r, (x) => { S.ccCheck = 'none'; applyCC(x); return loadCos(); }));
      return call(it.kind === 'gold' ? 'goldcloak.unequip' : 'storecloak.unequip').then(() => loadCos());
    };
    const origWear = ACT.wear, origUnwear = ACT.unwear;
    // Equip and Unequip run one after another, and until the last one is done the page shows the cloak that was asked for.
    let jobs = Promise.resolve(), jobN = 0, jobT = 0;
    const cloakJob = (it, want, run) => {
      const cloak = it.type === 'cloak', n = ++jobN; jobBusy = true; clearTimeout(jobT); if (cloak) wantCloak = want;
      jobs = jobs.then(run).catch((err) => { toast(String(err.message || err), true); return loadCos(); }).then(() => {
        if (n !== jobN) return; jobBusy = false; applyCos(); render();
        // a store cloak is saved after its call has answered (it may still have to download)
        if (wantCloak !== undefined) jobT = setTimeout(() => { wantCloak = undefined; loadCos(); }, 20000);
      });
    };
    /* Gold cloaks come in several colours and edges. Choosing one draws every Gold cloak in it; Equip wears it. */
    let goldPick = {};
    window.LIVE_GOLDDIFF = (f) => f.kind === 'gold' && !!goldc && !!goldc.worn && S.worn.cloak === f.id && wantCloak === undefined && (goldc.worn.colour !== goldc.colour || goldc.worn.edge !== goldc.edge);
    window.LIVE_GOLDPICK = (f) => (f.kind !== 'gold' || !goldc ? '' : `<div class="gp9"><div class="sw" role="group" aria-label="Colour">${(goldc.colours || []).map((c) => `<button class="${goldc.colour === c.id ? 'on' : ''}" data-a="goldset" data-v="colour" data-x="${V.esc(c.id)}" title="${V.esc(c.name)}" aria-label="${V.esc(c.name)}" aria-pressed="${goldc.colour === c.id}" style="--c:${V.esc(c.swatch)}"></button>`).join('')}</div><div class="seg">${(goldc.edges || []).map((c) => `<button class="${goldc.edge === c.id ? 'on' : ''}" data-a="goldset" data-v="edge" data-x="${V.esc(c.id)}">${V.esc(c.name)}</button>`).join('')}</div></div>`);
    ACT.goldset = (k, el) => {
      goldPick = Object.assign({ colour: goldc.colour, edge: goldc.edge }, { [k]: el.dataset.x }); goldc = Object.assign({}, goldc, goldPick);
      const n = JSON.stringify(goldPick); soft(call('goldcloak.data', goldPick)).then((r) => { if (r && !r.error && n === JSON.stringify(goldPick)) adoptGold(r); });
    };
    ACT.wear = (v, el, e) => {
      const it = V.BY[v]; if (!it) return false;
      const already = S.worn[it.type] === v && !window.LIVE_GOLDDIFF(it);
      const r = origWear(v, el, e);
      if (!already) cloakJob(it, v, () => wearReal(v));
      return r;
    };
    ACT.unwear = (v, el, e) => { const r = origUnwear(v, el, e), it = V.BY[v]; if (it) cloakJob(it, null, () => takeOff(v)); return r; };
    // fit: the stage follows the slider at once; the account is written 600 ms after it stops (as the old page did)
    let fitT = 0;
    const saveFit = (id, reset) => {
      const it = V.BY[id]; if (!it || it.kind !== 'acc') return;
      fitDraft[it.type] = true;
      clearTimeout(fitT);
      fitT = setTimeout(() => {
        call('storeacc.fit', { type: it.type, fit: reset ? null : optToFit(S.opts[id] || fitToOpt([1, 0, 0, 0, 0])) })
          .then((r) => { delete fitDraft[it.type]; if (r && r.error) toast(r.error, true); })
          .catch(() => { delete fitDraft[it.type]; toast('Couldn’t save that fit', true); });
      }, 600);
    };
    document.getElementById('win').addEventListener('input', (e) => { if (e.target.dataset && e.target.dataset.in === 'opt' && S.focus) saveFit(S.focus); });
    const origReset = ACT.optreset;
    ACT.optreset = (v, el, e) => { const id = S.focus; const r = origReset(v, el, e); if (id) saveFit(id, true); return r; };
    /* ---------------- You > Logo mark (cloak.rs: cloak.marks, cloak.markPick) ---------------- */
    let markN = 0;
    const loadMarks = () => { const n = ++markN; if (D.marks && D.marks.error) D.marks = null; return soft(call('cloak.marks')).then((r) => { if (n === markN) { D.marks = r && r.ok ? r : D.marks || { error: true }; render(); } }); };
    ACT.markretry = () => { D.marks = null; loadMarks(); };
    ACT.markpick = (v) => {
      const was = D.marks; if (!was || (was.explicit && was.equipped === v)) return;
      const n = ++markN; D.marks = Object.assign({}, was, { equipped: v, explicit: true });
      soft(call('cloak.markPick', { id: v })).then((r) => { if (n !== markN) return; if (r && r.ok) D.marks = Object.assign({}, D.marks, r); else { D.marks = was; toast((r && r.error) || 'Couldn’t change your logo mark. Try again.', true); } render(); });
    };
    on('account', () => { markN++; D.marks = null; if (S.page === 'cosmetics' && S.cosTab === 'marks') loadMarks(); });
    const origCostab = ACT.costab;
    ACT.costab = (v, el, e) => { const r = origCostab(v, el, e); if (v === 'wardrobe') loadCosIfStale(); if (v === 'marks') { loadCosIfStale(); loadMarks(); } return r; };
    ACT.lkretry = () => { S.cosState = 'ok'; D.cosWait = true; storeC = null; loadCos(); };
    const origGo = ACT.go;
    ACT.go = (v, el, e) => { const r = origGo(v, el, e); if (S.page === 'cosmetics') { loadCosIfStale(); loadCC(); if (S.cosTab === 'marks') loadMarks(); } return r; };

    /* ---------------- Cosmetics > Custom cloak (cloak.rs: cloak.*) ----------------
       As the old page: Upload and Delete happen at once (an upload is also worn: cloak.upload selects it);
       the pick, the switch and the position are a draft that "Save cloak" sends. Saving publishes the cape
       and the check's verdict arrives as cape.check, in the launcher's own words.
       ⚠ The custom-cloak slot is the SAME slot a store or Gold cloak is worn in: turning this on replaces it. */
    let ccBase = { zoom: 100, x: 0, y: 0 }, ccTimer = 0;
    const isFileCloak = (p) => !!p && !/^(store|gold):/i.test(p);
    const clampN = (v, lo, hi, d) => { v = Math.round(Number(v)); return Number.isFinite(v) ? Math.max(lo, Math.min(hi, v)) : d; };
    window.LIVE_CCIMG = (i) => (ccLib[i] && ccLib[i].url) || '';
    const applyCC = (d, keepDraft) => {
      if (!d || !('library' in d)) return false;
      const pickedPath = ccLib[S.ccSel] && ccLib[S.ccSel].path;
      ccLib = d.library || [];
      D.cloaks = ccLib.map((c) => c.path); D.cloakNames = ccLib.map((c) => c.name);
      const custom = !!d.enabled && isFileCloak(d.selectedPath);
      const at = custom ? { zoom: clampN(d.zoom, 50, 300, 100), x: clampN(d.offsetX, -100, 100, 0), y: clampN(d.offsetY, -100, 100, 0) } : { zoom: 100, x: 0, y: 0 };
      ccSaved = { path: custom ? d.selectedPath : null, on: custom, cc: at }; applyCos();
      if (keepDraft) {
        const i = ccLib.findIndex((c) => c.path === pickedPath);
        S.ccSel = i >= 0 ? i : Math.min(S.ccSel, Math.max(0, ccLib.length - 1));
      } else {
        const i = custom ? ccLib.findIndex((c) => c.active) : -1;
        S.ccSel = Math.max(0, i);
        S.ccOn = custom;
        ccBase = Object.assign({}, custom || !ccLib[0] ? at : atOf(ccLib[0]));
        S.cc = Object.assign({}, ccBase);
      }
      S.ccPage = Math.min(S.ccPage, Math.max(0, Math.ceil(ccLib.length / 10) - 1));
      return true;
    };
    S.ccCheck = 'none';
    const loadCC = () => soft(call('cloak.data')).then((d) => { const was = D.ccWait; D.ccWait = false; if (applyCC(d) || was) render(); });
    const ccAfter = (r, keep) => { if (r && r.error) toast(r.error, true); if (applyCC(r, keep)) render(); return r; };
    const checking = () => {
      S.ccCheck = 'checking'; S.ccVerdict = null;
      clearTimeout(ccTimer); // no verdict (nothing to publish, or the check never ran): stop spinning
      ccTimer = setTimeout(() => { if (S.ccCheck === 'checking') { S.ccCheck = 'none'; render(); } }, 30000);
    };
    on('cloak', (d) => { if (applyCC(d, true)) render(); });
    on('cloak.notice', (p) => toast((p.title ? p.title + '. ' : '') + (p.message || '')));
    on('cape.check', (p) => {
      if (p.phase === 'checking') checking();
      else if (p.phase === 'cancelled' || !p.title) S.ccCheck = 'none';
      else { clearTimeout(ccTimer); S.ccCheck = 'live'; S.ccVerdict = [p.level === 'good' ? 'ok' : p.level === 'bad' ? 'bad' : 'wait', p.title, p.message || '']; }
      if (p.refused) toast(p.title + '. ' + p.message, true); // it came off, so the page that showed the check no longer does
      render();
    });
    const origCostab2 = ACT.costab;
    ACT.costab = (v, el, e) => { const r = origCostab2(v, el, e); if (v === 'cloak') loadCC(); return r; };
    window.LIVE_CCWORN = () => ({ i: ccSaved.on ? ccLib.findIndex((c) => c.path === ccSaved.path) : -1, cc: ccSaved.cc || ccBase });
    // Picking the cloak you wear shows it where you saved it.
    ACT.ccpick = (v) => { S.ccSel = +v; S.cc = Object.assign({}, ccSaved.on && ccLib[+v] && ccLib[+v].path === ccSaved.path ? ccSaved.cc : atOf(ccLib[+v] || {})); ccBase = Object.assign({}, S.cc); if (S.ccCheck === 'live') S.ccCheck = 'none'; };
    ACT.ccoff = () => { S.ccOn = false; call('cloak.setEnabled', { on: false }).then((r) => { if (r && r.error) toast(r.error, true); return call('cloak.data'); }).then((d) => { S.ccCheck = 'none'; applyCC(d); render(); loadCos(); }).catch((e) => toast(String(e.message || e), true)); };
    ACT.ccfolder = () => { soft(call('cloak.openFolder')); return false; };

    /* Custom cloak 3D: the player's skin wearing the DRAFT crop, laid out by Rust (cosmetics.preview path/zoom/x/y)
       without saving it - the same viewer as the Wardrobe and the website. A quick still sheet while dragging,
       the animated one once the drag settles. */
    const CC3 = { v: null, el: null, t: 0, t2: 0, last: '' };
    window.LIVE_CC3D = () => {
      if (CC3.v === false) return false;
      if (!CC3.v) {
        if (!window.SourSkinView || !window.SourSkinView.create) { CC3.v = false; return false; }
        CC3.el = document.createElement('div'); CC3.el.className = 'skinstage'; CC3.el.setAttribute('data-inj', '');
        const v = window.SourSkinView.create(CC3.el, { yaw: Math.PI * 0.8, distance: 70, preserve: false });
        if (!v || !v.supported) { CC3.v = false; return false; }
        CC3.v = v;
      }
      return true;
    };
    const ccAsk = (settled) => {
      const c = ccLib[S.ccSel]; if (!c || !c.path) return;
      soft(call('cosmetics.preview', { path: c.path, zoom: S.cc.zoom, x: S.cc.x, y: S.cc.y, live: !settled }));
    };
    V.HOOK.ccChanged = () => {
      if (!document.getElementById('ccstage3d') && !document.getElementById('tex1')) return;
      const key = S.ccSel + '|' + S.cc.zoom + '|' + S.cc.x + '|' + S.cc.y; if (key === CC3.last) return; CC3.last = key;
      clearTimeout(CC3.t); clearTimeout(CC3.t2);
      CC3.t = setTimeout(() => ccAsk(false), 90); CC3.t2 = setTimeout(() => ccAsk(true), 700);
    };
    on('cosmetics.preview', (p) => {
      const c = ccLib[S.ccSel]; if (!p || !p.at || !c || p.path !== c.path) return;
      S.ccFlat = p.cape || null; ['tex1', 'tex2'].forEach((id, i) => { const t = document.getElementById(id); if (t) t.style.cssText = V.ccTexStyle(i); });
      if (!p.skin || !CC3.v || !document.getElementById('ccstage3d')) return;
      // a quick picture without its animation keeps the animation going, unless it is another cloak
      CC3.v.setModel(p.capeSheet || CC3.path === p.path ? p : Object.assign({}, p, { capeSheet: null })); CC3.path = p.path;
    });
    const prevAfterCC = V.HOOK.afterRender;
    V.HOOK.afterRender = () => {
      if (prevAfterCC) prevAfterCC();
      const host = document.getElementById('ccstage3d');
      if (!host) { if (CC3.v && CC3.el && CC3.el.isConnected) { CC3.v.stop(); CC3.el.remove(); CC3.last = ''; } if (document.getElementById('tex1')) V.HOOK.ccChanged(); else CC3.last = ''; if (S.page !== 'cosmetics') { free3d(CC3); CC3.path = null; } return; }
      if (CC3.el.parentNode !== host) { host.appendChild(CC3.el); CC3.v.frame(w3Fit(W3_CAM.cloak, CC3.el)); CC3.v.start(); }
      V.HOOK.ccChanged();
    };
    const b64 = (file) => new Promise((ok, fail) => {
      const r = new FileReader();
      r.onload = () => ok(String(r.result).replace(/^data:[^,]*,/, ''));
      r.onerror = () => fail(new Error('Couldn’t read ' + file.name));
      r.readAsDataURL(file);
    });
    const ccUpload = (files) => {
      const list = [...files].filter((f) => /\.(png|jpe?g|webp|gif)$/i.test(f.name));
      if (!list.length) { toast('Pick a PNG, JPG, WEBP or GIF image'); return; }
      list.reduce((p, f) => p.then(() => b64(f)).then((data) => call('cloak.upload', { name: f.name, data })).then((r) => {
        if (r && r.error) { toast(r.error, true); return; }
        if (applyCC(r)) { checking(); render(); }
      }).catch((e) => toast(String(e.message || e), true)), Promise.resolve());
    };
    ACT.ccupload = () => {
      if (!V.gold()) return false;
      const f = document.createElement('input'); f.type = 'file'; f.multiple = true; f.accept = 'image/png,image/jpeg,image/webp,image/gif';
      f.onchange = () => { if (f.files && f.files.length) ccUpload(f.files); };
      f.click();
      return false;
    };
    // "or drop one": image files dropped anywhere on the Custom cloak page
    const win2 = document.getElementById('win');
    win2.addEventListener('dragover', (e) => { if (e.target.closest && e.target.closest('.cc17') && e.dataTransfer && [...e.dataTransfer.types].includes('Files')) e.preventDefault(); });
    win2.addEventListener('drop', (e) => {
      if (!(e.target.closest && e.target.closest('.cc17')) || !e.dataTransfer || !e.dataTransfer.files.length) return;
      e.preventDefault(); if (V.gold()) ccUpload(e.dataTransfer.files);
    });
    ACT.ccdel = (v) => {
      const c = ccLib[+v]; if (!c) return false;
      V.closeDlg(() => call('cloak.delete', { path: c.path }).then((r) => { ccAfter(r, true); })
        .catch((e) => toast(String(e.message || e), true)));
      return false;
    };
    ACT.ccsave = () => {
      if (!V.gold()) { openDlg('goldUpsell', { why: 'cloak' }); return; }
      const pick = ccLib[S.ccSel], jobs = [];
      if (!pick) { toast('Add an image first'); return false; }
      S.ccOn = true;
      if (!ccSaved.on || pick.path !== ccSaved.path) jobs.push(['cloak.select', { path: pick.path }]);
      if (!ccSaved.on || pick.path !== ccSaved.path || S.cc.zoom !== ccBase.zoom || S.cc.x !== ccBase.x || S.cc.y !== ccBase.y) jobs.push(['cloak.transform', { zoom: S.cc.zoom, x: S.cc.x, y: S.cc.y }]);
      if (!jobs.length) return false;
      checking();
      let err = null;
      jobs.reduce((p, [a, body]) => p.then(() => call(a, body).then((r) => { if (r && r.error) err = err || r.error; })), Promise.resolve())
        .then(() => soft(call('cloak.data')))
        .then((d) => {
          applyCC(d); loadCos();
          if (err) { toast(err, true); S.ccCheck = 'none'; }
          render();
        })
        .catch((e) => { S.ccCheck = 'none'; toast(String(e.message || e), true); render(); });
      render();
      return false;
    };

    /* ---------------- Cosmetics > Skins (skin.rs: skin.*) ----------------
       D.skins[0] is the skin the account wears (skin.current push - reading it can mean a trip to Mojang),
       then the library (PNG files in <data>\skins). Each figure is cut from the real texture (cutSkin).
       ⚠ "Use this skin" changes the account's REAL Minecraft skin (Mojang profile API): skin.apply answers ok
       at once and reports on skin.result. Copy = skin.lookup -> skin.found -> skin.saveFound (into the library). */
    const PARTS = {};
    const cutSkin = (src) => PARTS[src] || (PARTS[src] = new Promise((ok) => {
      const img = new Image();
      img.onload = () => {
        const k = img.naturalWidth / 64, legacy = img.naturalHeight * 2 === img.naturalWidth;
        const cut = (w, h, base, over, mirror) => {
          const c = document.createElement('canvas'); c.width = w; c.height = h;
          const g = c.getContext('2d', { willReadFrequently: true }); g.imageSmoothingEnabled = false;
          if (mirror) { g.translate(w, 0); g.scale(-1, 1); }
          g.drawImage(img, base[0] * k, base[1] * k, w * k, h * k, 0, 0, w, h);
          if (over) g.drawImage(img, over[0] * k, over[1] * k, w * k, h * k, 0, 0, w, h);
          const d = g.getImageData(0, 0, w, h).data; let r = 0, gr = 0, b = 0, n = 0;
          for (let i = 0; i < d.length; i += 4) if (d[i + 3] > 128) { r += d[i]; gr += d[i + 1]; b += d[i + 2]; n++; }
          return { url: c.toDataURL('image/png'), col: n ? `rgb(${Math.round(r / n)},${Math.round(gr / n)},${Math.round(b / n)})` : '#444' };
        };
        const o = (xy) => (legacy ? null : xy); // a 64x32 skin has no second layer except the hat
        // The game's own rule (ImageBufferDownload.setAreaTransparent): a hat area with no see-through pixel at all
        // is drawn as no hat. Old skins often fill it solid, which would cover the face.
        const hatArea = (() => { const c = document.createElement('canvas'); c.width = 32; c.height = 16; const g = c.getContext('2d', { willReadFrequently: true });
          g.drawImage(img, 32 * k, 0, 32 * k, 16 * k, 0, 0, 32, 16); const d = g.getImageData(0, 0, 32, 16).data;
          for (let i = 3; i < d.length; i += 4) if (d[i] < 128) return true; return false; })();
        const head = cut(8, 8, [8, 8], hatArea ? [40, 8] : null), body = cut(8, 12, [20, 20], o([20, 36]));
        const armR = cut(4, 12, [44, 20], o([44, 36])), armRs = cut(3, 12, [44, 20], o([44, 36]));
        const armL = legacy ? cut(4, 12, [44, 20], null, true) : cut(4, 12, [36, 52], [52, 52]);
        const armLs = legacy ? cut(3, 12, [44, 20], null, true) : cut(3, 12, [36, 52], [52, 52]);
        const legR = cut(4, 12, [4, 20], o([4, 36])), legL = legacy ? cut(4, 12, [4, 20], null, true) : cut(4, 12, [20, 52], [4, 52]);
        ok({ head: head.url, body: body.url, armR: armR.url, armRs: armRs.url, armL: armL.url, armLs: armLs.url, legR: legR.url, legL: legL.url, cBody: body.col, cArm: armR.col, cLeg: legR.col });
      };
      img.onerror = () => ok(null);
      img.src = src;
    }));
    let skCur = null, skLib = [], skBusy = false, skWant = null, skAsked = null, skSeq = 0;
    const meHead = () => { const h = V.ME().head; return /^(data:|https?:)/.test(h || '') ? h : ''; };
    const asSkin = (o, n, extra) => cutSkin(o.src).then((p) => Object.assign({ n, src: o.src, slim: !!o.slim, headUrl: p ? p.head : meHead(), parts: p,
      shirt: p ? p.cBody : '#3a3f47', arm: p ? p.cArm : '#3a3f47', pants: p ? p.cLeg : '#24242c' }, extra));
    const syncModel = () => { const s = D.skins[S.skinSel]; if (s && s.slim != null) S.skinModel = s.slim ? 'slim' : 'classic'; };
    const buildSkins = () => {
      const seq = ++skSeq, was = D.skins[S.skinSel] && D.skins[S.skinSel].key;
      const name = V.ME().n || 'Current';
      const cur = skCur && skCur.src ? asSkin(skCur, name, { key: 'current', kind: 'current' })
        : Promise.resolve({ n: name, key: 'current', kind: 'current', slim: false, headUrl: meHead(), parts: null, shirt: '#3a3f47', arm: '#3a3f47', pants: '#24242c' });
      return Promise.all([cur, ...skLib.map((g) => asSkin(g, g.name, { key: 'lib:' + g.id, id: g.id, kind: 'lib' }))]).then((list) => {
        if (seq !== skSeq) return;
        D.skins.splice(0, D.skins.length, ...list);
        const i = list.findIndex((s) => s.key === (skWant || was)); skWant = null;
        const keep = i >= 0 && list[i].key === was && was !== undefined;
        S.skinSel = Math.max(0, i);
        if (!keep) syncModel();
        render();
      });
    };
    let skRevert = false;
    const adoptSkins = (r) => { if (r && 'canRevert' in r) skRevert = !!r.canRevert; if (!r || !('library' in r)) return false; skLib = r.library || []; return true; };
    window.LIVE_SKINREVERT = () => skRevert;
    ACT.skinrevert = () => {
      if (skBusy) return false;
      skBusy = true; render(); 
      call('skin.revert').then((r) => { if (r && r.ok === false) { skBusy = false; toast(r.error || 'Something went wrong. Try again.', true); render(); } })
        .catch(() => { skBusy = false; toast('Something went wrong. Try again.'); render(); });
      return false;
    };
    const loadSkins = () => soft(call('skin.data')).then((r) => { if (adoptSkins(r)) { skBusy = !!r.busy; return buildSkins(); } }).then(() => { if (D.skWait) { D.skWait = false; render(); } });
    window.LIVE_SKINDIRTY = () => S.skinSel === 0 && !!skCur && !skCur.isDefault && (S.skinModel === 'slim') !== !!skCur.slim;
    window.LIVE_SKINBUSY = () => skBusy;
    on('skin.current', (p) => { if (p && p.current) { skCur = p.current; buildSkins(); } });
    on('skin.result', (p) => {
      if (!p) return;
      skBusy = false;
      if (!p.ok) { toast(p.message || 'Something went wrong. Try again.'); render(); return; }
      toast(p.message || 'Skin changed. It can take up to a minute to show on servers.');
      if (p.current) skCur = p.current;
      soft(call('skin.data')).then((r) => { if (r && 'canRevert' in r) { skRevert = !!r.canRevert; render(); } });
      adoptSkins(p); skWant = 'current'; buildSkins();
    });
    on('skin.found', (p) => {
      const about = String((p && p.query) || '').trim().toLowerCase();
      if (!p || about !== skAsked) return;
      skAsked = null; const q = p.query;
      if (!p.ok) S.skF = { q, st: 'err', say: p.error || 'Try again in a minute.' };
      else if (!p.src) S.skF = { q, st: 'err', n: p.name, say: 'This player uses the default skin.' };
      else { asSkin(p, p.name).then((sk) => { S.skF = { q, st: 'ok', n: p.name, sk }; render(); }); return; }
      render();
    });
    ACT.skinfx = () => { S.skF = null; };
    ACT.skinkeep = () => {
      const f = S.skF; if (!f || !f.sk || f.st === 'save') return false;
      f.st = 'save';
      call('skin.saveFound').then((r) => {
        if (r && r.ok === false) { f.st = 'ok'; toast(r.error || 'Couldn’t save that skin', true); render(); return; }
        if (adoptSkins(r)) { if (r.added) skWant = 'lib:' + r.added; S.skinCopy = ''; S.skF = null; buildSkins(); }
      }).catch((e) => { f.st = 'ok'; toast(String(e.message || e), true); render(); });
    };
    const origSkinpick = ACT.skinpick;
    ACT.skinpick = (v, el, e) => { const r = origSkinpick(v, el, e); syncModel(); return r; };
    ACT.skinmodel = (v) => {
      S.skinModel = v;
      const s = D.skins[S.skinSel];
      if (s && s.kind === 'lib') { // the arm width saved with a library skin (arms.properties): local only
        s.slim = v === 'slim'; const g = skLib.find((x) => x.id === s.id); if (g) g.slim = s.slim;
        soft(call('skin.arms', { id: s.id, slim: s.slim }));
      }
    };
    ACT.skinapply = () => {
      const s = D.skins[S.skinSel]; if (!s || skBusy) return false;
      const slim = S.skinModel === 'slim';
      const body = s.kind === 'current' ? { source: 'arms', slim } : { source: 'library', id: s.id, slim };
      skBusy = true; render(); 
      call('skin.apply', body).then((r) => { if (r && r.ok === false) { skBusy = false; toast(r.error || 'Something went wrong. Try again.', true); render(); } })
        .catch(() => { skBusy = false; toast('Something went wrong. Try again.'); render(); });
      return false;
    };
    ACT.skincopy = () => {
      const n = S.skinCopy.trim(); if (!n) return false;
      skAsked = n.toLowerCase(); S.skF = { q: n, st: 'busy' };
      call('skin.lookup', { name: n }).catch(() => { skAsked = null; S.skF = { q: n, st: 'err', say: 'Something went wrong. Try again.' }; render(); });
    };
    ACT.skinupload = () => {
      const f = document.createElement('input'); f.type = 'file'; f.multiple = true; f.accept = 'image/png';
      f.onchange = () => [...(f.files || [])].reduce((p, file) => p.then(() => b64(file)).then((data) => call('skin.add', { name: file.name, data })).then((r) => {
        if (r && r.ok === false) { toast(r.error || 'Couldn’t add ' + file.name, true); return; }
        if (adoptSkins(r)) { if (r.added) skWant = 'lib:' + r.added; buildSkins(); }
      }).catch((e) => toast(String(e.message || e), true)), Promise.resolve());
      f.click();
      return false;
    };
    ACT.skindel = (v) => {
      const s = D.skins[+v]; if (!s || s.kind !== 'lib') return false;
      V.closeDlg(() => call('skin.delete', { id: s.id }).then((r) => {
        if (r && r.ok === false) { toast(r.error || 'Couldn’t delete ' + s.n, true); return; }
        if (adoptSkins(r)) buildSkins();
      }).catch((e) => toast(String(e.message || e), true)));
      return false;
    };
    ACT.skinfolder = () => { S.menu = null; soft(call('skin.openFolder')); };
    const origCostab3 = ACT.costab;
    ACT.costab = (v, el, e) => { const r = origCostab3(v, el, e); if (v === 'skins' || v === 'cloak') loadSkins(); return r; };
    const origGo3 = ACT.go;
    ACT.go = (v, el, e) => { const r = origGo3(v, el, e); if (S.page === 'cosmetics') loadSkins(); return r; };
    on('account', () => { skCur = null; skLib = []; D.skWait = true; loadSkins(); });

    /* ---------------- data ---------------- */
    // One step that throws must not take the others down: Promise.all rejected on the first, so the playtime,
    // screenshots and installed-mods loads below never ran (the page stayed on example numbers).
    const step = (name, p) => p.catch((e) => { (window.LIVE_ERRS = window.LIVE_ERRS || []).push(name + ': ' + (e && e.stack || e)); console.error(name, e); });
    function refresh() {
      return Promise.all([
        step('account.list', soft(call('account.list')).then(applyRoster)),
        step('profiles.data', soft(call('profiles.data')).then((r) => r && applyProfiles(r.profiles, r.selected))),
        step('launch.state', soft(call('launch.state')).then(applyLaunchState)),
        step('home.data', soft(call('home.data')).then(applyStories)),
        step('friends.get', soft(call('friends.get')).then((r) => r && applyFriends(r.snapshot))),
      ]).then(() => { refreshPlaytime(); soft(call('screenshots.list')); D.profiles.forEach((p) => loadInstalled(p.id)); render(); });
    }
    on('account', (p) => { applyAccount(p.account); refresh(); window.LIVE_PLAN = null; stQ = []; soft(call('standing.get')).then(applyStanding); storeC = null; goldc = null; D.cosWait = true; loadCos(); if (window.__sourBgRecheck) window.__sourBgRecheck(); });
    // A Gold answer can land minutes after start on a bad line (a couple of minutes), long after settle() stopped
    // asking, so the roster push and the identity push both bring the saved Gold background back too.
    const bgRecheck = () => { if (window.__sourBgRecheck) window.__sourBgRecheck(); };
    on('accounts', () => refresh().then(() => soft(call('shell.boot')).then((b) => { if (b) { applyAccount(b.account); setView(); render(); } bgRecheck(); })));
    on('account.roster', (r) => { applyRoster(r); render(); });
    on('identityRefreshed', () => {
      soft(call('shell.boot')).then((b) => { if (b) applyAccount(b.account); render(); bgRecheck(); });
      // the server's notices are re-read (the launcher dropped its cached copy), so the one that explains the change shows
      soft(call('standing.get', { force: true })).then(applyStanding);
    });
    /* ---- Account notices (standing.get / standing.ack, event `standing`): one at a
       time in the server's order, and NOTHING when the backend could not be asked - being offline must never look
       like being banned. A ban is blocking and ends in signing out. */
    let stQ = [];
    const goldDay = (t) => { try { return t ? new Date(t).toLocaleDateString([], { weekday: 'long', day: 'numeric', month: 'long' }) : ''; } catch (e) { return ''; } };
    const PLAN = { gold_monthly: 'Monthly', gold_yearly: 'Yearly', gold_lifetime: 'Lifetime' };
    // What this PC last told each account about its Gold: {bought, given: the end date of Gold somebody gave them}.
    const goldLog = (name, set) => { const m = store.get('goldLog', {}); if (set) { m[name] = set; store.set('goldLog', m); } return m[name] || {}; };
    // Given Gold never renews, so its last three days get one reminder. Paid plans get none: the launcher can't tell which renew.
    const giveNudge = () => {
      const p = window.LIVE_PLAN, me = D.me && D.me.n, g = me ? goldLog(me) : {}, now = Date.now();
      if (!p || p.lifetime || !g.given || p.expiresAt !== g.given || g.given < now || g.given - now > 3 * 864e5 || stQ.length || S.dialog || S.tour != null || Object.keys(S.runs || {}).length) return;
      goldLog(me, Object.assign({}, g, { given: 0 }));
      V.openDlg('goldEnd', { v: 'goldEnding', g: { f: [['Ends', goldDay(p.expiresAt)]] } }); render();
    };
    const stShow = () => {
      const e = stQ[0];
      if (!e || S.dialog) return;
      const n = e.notice || {};
      if (e.kind === 'gold_granted') {
        const src = String(n.source || ''), me = D.me.n, g = goldLog(me), left = n.expiresAt ? Math.max(1, Math.round((n.expiresAt - (n.at || Date.now())) / 864e5)) : 0;
        // A renewal is a grant too: the second paid one in a row on this PC says so instead of welcoming them again.
        const v = n.trial ? 'trial' : n.bought ? (g.bought ? 'renewed' : 'bought') : src === 'beta-tester' ? 'beta' : src === 'creator_program' ? 'creator' : 'gifted';
        const code = (/creator code (\S+)/i.exec(n.reason || '') || [])[1], life = n.lifetime || !n.expiresAt;
        V.openDlg('goldWelcome', { st: e, v, f: [['Plan', n.bought ? PLAN[n.planId] || '' : ''], ['Code', code], ['Length', n.trial ? left + (left === 1 ? ' day' : ' days') : ''], ['Reason', v === 'gifted' ? n.reason : ''],
          [n.bought && !life ? 'Paid until' : 'Ends', life ? 'Never' : goldDay(n.expiresAt)]] });
        goldLog(me, { bought: !!n.bought || !!g.bought, given: !g.bought && (v === 'gifted' || v === 'beta') ? n.expiresAt || 0 : 0 });
      } else if (e.kind === 'gold_lapsed') {
        const pay = n.cause === 'payment_failed'; goldLog(D.me.n, {});
        V.openDlg('goldEnd', { st: e, v: pay ? 'payment' : 'expired', g: { f: [['Ended', goldDay(n.at)]] } });
      } else V.openDlg('standing', { st: e, e });
      render();
    };
    // a notice that could not open because another dialog was up gets another go once that one closes
    setInterval(() => { stShow(); giveNudge(); }, 3000);
    const applyStanding = (st) => {
      if (!st || !st.reachable) { if (stQ[0] && stQ[0].blocking) stQ = []; return; }
      const q = [];
      if (st.ban) q.push({ kind: 'ban', blocking: true, ban: st.ban });
      (st.notices || []).forEach((n) => q.push({ kind: n.kind, notice: n, gold: st.gold }));
      const plan = JSON.stringify(window.LIVE_PLAN || null); window.LIVE_PLAN = st.gold || null; if (plan !== JSON.stringify(window.LIVE_PLAN)) render();
      const showing = S.dialog && S.dialog.st;
      stQ = q;
      if (!showing) stShow();
    };
    V.HOOK.standingClosed = (e) => { if (e.blocking) return; soft(call('standing.ack', { kind: e.kind })); stQ = stQ.filter((x) => x.kind !== e.kind); setTimeout(stShow, 260); };
    ACT.stok = () => { V.closeDlg(); return false; };
    ACT.stgo = () => {
      const d = S.dialog, e = d && d.st;
      if (!e) { V.closeDlg(); return false; }
      if (e.blocking) {
        d.st = null; stQ = [];
        V.closeDlg(() => {
          const a = D.accounts.find((x) => x.active) || D.accounts[0];
          if (!a || !a.id) return;
          call('account.remove', { id: a.id }).then(() => { refresh(); soft(call('shell.boot')).then((b) => { if (b) applyAccount(b.account); render(); }); }, () => {});
        });
        return false;
      }
      if (e.kind === 'payment_failed' || e.kind === 'gold_lapsed') ACT.openurl('https://sourclient.com/account');
      else if (e.kind === 'gold_granted') { V.closeDlg(() => V.go('cosmetics:cloak')); return false; }
      V.closeDlg(); return false;
    };
    on('standing', (p) => applyStanding(p && p.standing));
    soft(call('standing.get')).then(applyStanding);

    // The prototype opens on its staff example; the real launcher opens on Home with nothing example left in.
    S.page = 'home'; S.hasUpdate = false; S.runs = {}; S.popHidden = {};
    // Blank tiles until the folder scan answers with the real screenshots (applyShots).
    D.shots = []; D.shotFolders = ['All']; D.shotsLoading = true;
    // Placeholders for the widgets until their first answer; an answer that never comes ends in the normal empty state.
    D.wait = { pt: true, fr: true }; setTimeout(() => { if (D.wait.pt || D.wait.fr) { D.wait = {}; render(); } }, 10000);
    const boot = soft(call('shell.boot')).then((b) => { if (b) { launcherVersion = b.version || ''; applyAccount(b.account); if (b.account && b.account.developer) staff = true; settle(b, 0); } });
    // The Gold check may still be running when the page asks; its "changed" push can land before this page
    // listens, so ask again until the answer is a settled one (at most ~20 s).
    function settle(b, n) {
      if (!b || !b.account || !b.account.resolving || n >= 12) return;
      setTimeout(() => soft(call('shell.boot')).then((nb) => { if (!nb) return; applyAccount(nb.account); setView(); render(); if (window.__sourBgRecheck) window.__sourBgRecheck(); settle(nb, n + 1); }), 1600);
    }
    const setView = () => { if (D.me && D.me.n) S.view = staff ? 'staff' : D.me.gold ? 'gold' : 'free'; };
    // The first frame waits for what Home draws, not for Cosmetics: storecloak.data is ~3 MB (every owned item's art)
    // and goldcloak.data ~300 KB, ~150 ms of IPC and parsing that held Home back. They load straight
    // after, while nobody can have reached the Cosmetics page yet (it starts empty, never on sample data: see applyCos).
    Promise.all([boot, refresh()]).then(() => { if (D.me) S.view = staff ? 'staff' : D.me.gold ? 'gold' : 'free'; ready(); mark('first frame'); setTimeout(loadCosIfStale, 0); if (window.__sourBgRecheck) window.__sourBgRecheck(); });
    // a page with no bridge (opened as a file) still draws, on the example data
    if (!window.sour) ready();
  }
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', start); else start();
})();
