/*
 * The page's half of the bridge to the launcher shell.
 *
 * Requests are one-shot calls; everything above this file wants promises, so this is the only
 * place that talks to the shell. It also owns the PUSH channel: the shell sends `sour-push` events
 * that land in `window.sour.push(payload)` for anything that arrives later than the request that
 * asked for it — playtime stats finishing their file parse, a skin head landing, the window being
 * maximized.
 */

(function () {
  'use strict';

  var listeners = {};
  /*
   * Pushes that land before any page script has subscribed to their type. page_ready can be called before the page's
   * own scripts have run, and a
   * push nobody listened to was simply gone. For the first 15 s they are kept (at most 60) and handed to the first
   * subscriber of their type, one tick later so every handler that page registers in the same pass gets them.
   */
  var early = [], bornAt = Date.now();
  function keepEarly(payload) {
    if (Date.now() - bornAt > 15000 || early.length >= 60) return;
    early.push(payload);
  }
  function replayEarly(type) {
    setTimeout(function () {
      var mine = early.filter(function (p) { return p.type === type; });
      if (!mine.length) return;
      early = early.filter(function (p) { return p.type !== type; });
      mine.forEach(function (p) { window.sour.push(p); });
    }, 0);
  }

  /**
   * Call a launcher action.
   *
   * A rejected promise is a real failure — an unknown action, or a handler that threw. It is never
   * a silent no-op: the shell always answers, because an unanswered request leaves this promise
   * pending forever, which in a UI looks like a button that does nothing.
   */
  /*
   * The launcher is a Tauri shell, which injects window.__TAURI__. Requests go to the Rust
   * `bridge_call` command.
   */
  var tauri = window.__TAURI__ && window.__TAURI__.core ? window.__TAURI__ : null;

  /*
   * The shell hands the page absolute file:/// URLs (skin heads, custom backgrounds, screenshots).
   * A Tauri page is not file:, so those go through the asset protocol instead.
   */
  function toAssetUrls(text) {
    if (!tauri || text.indexOf('file:///') < 0) return text;
    return text.replace(/file:\/\/\/[^"'\s)\\]+/g, function (url) {
      var path;
      try { path = decodeURIComponent(url.slice('file:///'.length)); } catch (e) { return url; }
      // A Mac or Linux path starts at "/", which the slice above took with it.
      return tauri.core.convertFileSrc(/^[A-Za-z]:/.test(path) ? path : '/' + path);
    });
  }

  function tauriCall(action, payload) {
    var request = JSON.stringify(Object.assign({ action: action }, payload || {}));
    return tauri.core.invoke('bridge_call', { request: request }).then(function (response) {
      try {
        return JSON.parse(toAssetUrls(response));
      } catch (e) {
        throw new Error('bridge returned non-JSON for ' + action + ': ' + response);
      }
    }, function (error) {
      throw new Error('bridge ' + action + ' failed (' + error + ')');
    });
  }

  function call(action, payload) {
    if (tauri) return tauriCall(action, payload);
    return new Promise(function (resolve, reject) {
      if (typeof window.cefQuery !== 'function') {
        reject(new Error('bridge unavailable: window.cefQuery is not defined'));
        return;
      }
      var request = Object.assign({ action: action }, payload || {});
      window.cefQuery({
        // Non-ASCII as \uXXXX: a raw emoji in the request could be cut short on the other side,
        // where the length is counted in one encoding and copied in another. Escaped, every request
        // is plain ASCII, and \u reads back one UTF-16 unit at a time, so surrogate pairs rebuild exactly.
        request: JSON.stringify(request).replace(/[\u007f-\uffff]/g, function (c) {
          return '\\u' + ('0000' + c.charCodeAt(0).toString(16)).slice(-4);
        }),
        onSuccess: function (response) {
          try {
            resolve(JSON.parse(response));
          } catch (e) {
            reject(new Error('bridge returned non-JSON for ' + action + ': ' + response));
          }
        },
        onFailure: function (code, message) {
          reject(new Error('bridge ' + action + ' failed (' + code + '): ' + message));
        }
      });
    });
  }

  window.sour = {
    call: call,

    /** Subscribe to a push type ('stats', 'account', 'window'). */
    on: function (type, handler) {
      var first = !listeners[type];
      (listeners[type] = listeners[type] || []).push(handler);
      if (first) replayEarly(type);
    },

    /**
     * Entry point for shell-initiated updates. Defensive because a throw here surfaces only as a
     * console line, so one bad payload must not take the whole page's update channel with it.
     */
    push: function (payload) {
      if (!payload || !payload.type) {
        return;
      }
      var handlers = listeners[payload.type] || [];
      if (!handlers.length) { keepEarly(payload); return; }
      for (var i = 0; i < handlers.length; i++) {
        try {
          handlers[i](payload);
        } catch (e) {
          console.error('push handler for ' + payload.type + ' threw', e);
        }
      }
    }
  };

  if (tauri) {
    // Subscribe FIRST, then tell the shell: it holds every push that arrived before this point
    // (the shell pushes at startup while the page is still loading) and replays them on page_ready.
    tauri.event.listen('sour-push', function (event) {
      var payload = event.payload;
      try { payload = JSON.parse(toAssetUrls(JSON.stringify(payload))); } catch (e) { /* keep raw */ }
      window.sour.push(payload);
    }).then(function () {
      return tauri.core.invoke('page_ready');
    }).catch(function (e) {
      console.error('push channel setup failed', e);
    });
  }
})();
