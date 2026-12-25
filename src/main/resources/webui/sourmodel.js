/*
 * SourCosmeticModel for the web: the JavaScript copy of the game's SourCosmeticModel, so the
 * launcher's 3D stage, the website store and the catalogue viewer draw a store accessory from the SAME model
 * string the game does. Keep the two in step - the format is documented in the game's class.
 *
 *   var m = SourCosmeticModel.parse(text);
 *   m.emit(timeSec, phase, air, fold, fit, function (xyz12, rgb4, uv8OrNull, emissive) { ... });
 *   m.textureUrl   a data: URL of the embedded atlas (I=), or null; uv are 0..1 of it
 *   var w = SourCosmeticModel.pose(state, dtTicks, mode, m);   // wings: {phase, air, fold}
 *
 * Coordinates are model pixels in the anchor part's frame: x to the player's LEFT, y DOWN, z BACK.
 * Wings are a skeleton of joints swinging in and out (see the game's class), pieces are thick slabs.
 */
(function () {
  'use strict';

  var FIT_SCALE_MIN = 0.5, FIT_SCALE_MAX = 1.5, FIT_OFFSET = 4;
  var FLAT_BACK = 0.04;   // SourCosmeticModel.FLAT_BACK

  function num(s) {
    var v = parseFloat(s);
    return isFinite(v) ? v : 0;
  }

  function parse(text) {
    var m = {
      anchor: 'body', wings: false, wingSpeed: 1, wingIdle: 0.25, wingScale: 1, pixels: null, walls: [],
      rootX: 1.5, rootY: 3, rootZ: 2.6, rootLean: 0, anyEmissive: false, anyChroma: false,
      palette: [0xffffff], emissive: [false], chroma: [false],
      boxes: [], groups: [[0, 0, 0, 0, 0, 0, 0, 0, 0]], panels: [], joints: [], slabs: [], jboxes: [],
      planes: [], textureUrl: null, texW: 0, texH: 0, emitters: []
    };
    var group = 0;
    (text || '').split(';').forEach(function (stmt) {
      stmt = stmt.trim();
      if (!stmt) return;
      var eq = stmt.indexOf('=');
      var key = eq < 0 ? stmt : stmt.slice(0, eq).trim();
      var a = eq < 0 ? [] : stmt.slice(eq + 1).split(',');
      var i;
      if (key === 'A' && a.length) {
        var an = a[0].trim();
        m.anchor = an === 'head' || an === 'arm_l' || an === 'arm_r' ? an : 'body';
      } else if (key === 'P') {
        m.palette = []; m.emissive = []; m.chroma = [];
        a.forEach(function (h) {
          h = h.trim();
          var em = false, ch = false;
          while (h && '!~#'.indexOf(h[0]) >= 0) {
            if (h[0] === '!') em = true;
            if (h[0] === '~') ch = true;
            h = h.slice(1);
          }
          m.palette.push(h.length === 6 ? parseInt(h, 16) : 0xffffff);
          m.emissive.push(em); m.chroma.push(ch);
          if (em) m.anyEmissive = true;
          if (ch) m.anyChroma = true;
        });
      } else if (key === 'G') {
        var g = [0, 0, 0, 0, 0, 0, 0, 0, 0];
        for (i = 0; i < 6 && i < a.length; i++) g[i] = num(a[i]);
        if (a.length > 6) {
          var an = a[6].trim();
          g[6] = an === 'spin' ? 1 : an === 'bob' ? 2 : an === 'sway' ? 3 : an === 'tilt' ? 4 : an === 'roll' ? 5 : an === 'opt' ? 6 : an === 'frame' ? 7 : 0;   // opt: optional part (fit[4]); frame: flipbook page
          g[7] = a.length > 7 ? num(a[7]) : 1;
          g[8] = a.length > 8 ? num(a[8]) : 1;
        }
        m.groups.push(g);
        group = a.length === 0 ? 0 : m.groups.length - 1;
      } else if (key === 'B' && a.length >= 7) {
        var b = [];
        for (i = 0; i < 6; i++) b.push(num(a[i]));
        b.push(Math.floor(num(a[6])), group);
        m.boxes.push(b);
      } else if (key === 'T' && a.length >= 12) {
        var t = [];
        for (i = 0; i < 11; i++) t.push(num(a[i]));
        t.push(group);
        var data = a[11].trim(), cols = Math.floor(t[9]);
        if (cols > 0 && data.length >= cols) {
          var px = [];
          for (i = 0; i < data.length - data.length % cols; i++) px.push(data[i] === '.' ? -1 : parseInt(data[i], 36));
          m.panels.push({ t: t, px: px });
        }
      } else if (key === 'W') {
        m.wings = true;
        if (a.length > 0) m.wingSpeed = num(a[0]);
        if (a.length > 1) m.wingIdle = num(a[1]);
        if (a.length > 2 && num(a[2]) > 0) m.wingScale = num(a[2]);
        if (a.length > 3) m.wingSkew = Math.max(-0.8, Math.min(0.8, num(a[3])));
      } else if (key === 'O' && a.length >= 3) {
        m.rootX = num(a[0]); m.rootY = num(a[1]); m.rootZ = num(a[2]); m.rootLean = a.length > 3 ? Math.max(-45, Math.min(45, num(a[3]))) : 0;
      } else if (key === 'J' && a.length >= 16) {
        var j = [];
        for (i = 0; i < 16; i++) j.push(num(a[i]));
        j.push(a.length > 16 ? Math.max(1, num(a[16])) : 1);
        if (Math.floor(j[0]) < m.joints.length) m.joints.push(j);
      } else if (key === 'Q') {
        m.smooth = true;      // draw the atlas smooth whatever the type (a style-2 wing; SourCosmeticModel Q=)
      } else if (key === 'I' && a.length) {
        m.textureUrl = 'data:image/png;base64,' + a[0].trim();
        // the atlas size is in the PNG header (IHDR: width, height big-endian at bytes 16..23)
        try {
          var bin = atob(a[0].trim().slice(0, 44));
          m.texW = (bin.charCodeAt(16) << 24 | bin.charCodeAt(17) << 16 | bin.charCodeAt(18) << 8 | bin.charCodeAt(19)) >>> 0;
          m.texH = (bin.charCodeAt(20) << 24 | bin.charCodeAt(21) << 16 | bin.charCodeAt(22) << 8 | bin.charCodeAt(23)) >>> 0;
        } catch (e) { m.textureUrl = null; }
      } else if (key === 'U' && a.length >= 16) {
        var up = a.slice(0, 16).map(num);
        up.push(a.length > 16 ? Math.max(0, num(a[16])) : 0);
        m.planes.push(up);
        if (up[15] > 0.5) m.anyEmissive = true;         // SourCosmeticModel: a glowing plane needs its pass
      } else if (key === 'S' && a.length >= 17 && (a.length - 2) % 5 === 0) {
        m.slabs.push(a.map(num));
      } else if (key === 'X' && a.length >= 8) {
        m.jboxes.push(a.slice(0, 8).map(num));
      } else if (key === 'E' && a.length >= 10) {
        // a particle emitter: SourCosmeticModel.Emitter - joint,x,y,z,kind,rate,life,size,from,to[,g]
        var hex = function (s) { var h = parseInt(String(s).trim().replace('#', ''), 16); return isNaN(h) ? 0xffffff : h; };
        var kind = a[4].trim();
        m.emitters.push({
          joint: Math.floor(num(a[0])), x: num(a[1]), y: num(a[2]), z: num(a[3]),
          kind: kind === 'snow' ? 1 : kind === 'spark' ? 2 : 0,
          rate: Math.max(0, Math.min(20, num(a[5]))), life: Math.max(0.1, Math.min(6, num(a[6]))),
          size: Math.max(0.05, Math.min(4, num(a[7]))), from: hex(a[8]), to: hex(a[9]),
          glow: a.length > 10 && a[10].trim() === 'g'
        });
      }
    });
    return new Model(m);
  }

  function Model(d) {
    for (var k in d) this[k] = d[k];
  }

  Model.prototype.isEmpty = function () {
    return !this.boxes.length && !this.panels.length && !this.slabs.length && !this.jboxes.length && !this.planes.length;
  };

  /* —— colour —— */

  function scale(c, k) {
    // in 32-bit float, like the game's int * float: 90 * 0.65 is 58.5 in a double (rounds to 59) and 58.499996 in a
    // float (rounds to 58) - a channel landing on a half (the rain cloud's blue) would split the two copies
    var f = Math.fround(k);
    var r = Math.min(255, Math.round(Math.fround(((c >> 16) & 255) * f)));
    var g = Math.min(255, Math.round(Math.fround(((c >> 8) & 255) * f)));
    var b = Math.min(255, Math.round(Math.fround((c & 255) * f)));
    return (r << 16) | (g << 8) | b;
  }

  function hueShift(c, t) {
    var r = ((c >> 16) & 255) / 255, g = ((c >> 8) & 255) / 255, b = (c & 255) / 255;
    var max = Math.max(r, g, b), min = Math.min(r, g, b), d = max - min, h = 0;
    if (d > 1e-6) {
      if (max === r) h = ((g - b) / d) % 6; else if (max === g) h = (b - r) / d + 2; else h = (r - g) / d + 4;
      h /= 6; if (h < 0) h += 1;
    }
    var s = Math.max(0.55, max <= 0 ? 0 : d / max), v = Math.max(0.6, max);
    h = (h + t * 0.12) % 1;
    var i = Math.floor(h * 6) % 6, f = h * 6 - Math.floor(h * 6);
    var p = v * (1 - s), q = v * (1 - f * s), u = v * (1 - (1 - f) * s);
    var rgb = [[v, u, p], [q, v, p], [p, v, u], [p, q, v], [u, p, v], [v, p, q]][i];
    return (Math.round(rgb[0] * 255) << 16) | (Math.round(rgb[1] * 255) << 8) | Math.round(rgb[2] * 255);
  }

  /* The atlas pixels (RGBA, from a canvas once the image has loaded): extruded planes need them for their edge walls. */
  Model.prototype.setPixels = function (w, h, data) {
    this.pixels = { w: w, h: h, data: data };
    this.walls = [];
  };

  function texel(m, x, y) {
    var p = m.pixels;
    if (x < 0 || y < 0 || x >= p.w || y >= p.h) return -1;
    var i = (y * p.w + x) * 4;
    return p.data[i + 3] >= 128 ? (p.data[i] << 16) | (p.data[i + 1] << 8) | p.data[i + 2] : -1;
  }

  /* SourCosmeticModel.wallsFor: merged runs of exposed texel edges, {s0,t0,s1,t1,rgb,dir}. */
  function wallsFor(m, idx) {
    if (m.walls[idx]) return m.walls[idx];
    var u = m.planes[idx];
    var x0 = Math.round(u[10]), y0 = Math.round(u[11]), x1 = Math.round(u[12]), y1 = Math.round(u[13]);
    var cw = Math.max(1, x1 - x0), ch = Math.max(1, y1 - y0), out = [];
    for (var dir = 0; dir < 4; dir++) {
      var vertical = dir < 2, lines = vertical ? cw : ch, along = vertical ? ch : cw;
      for (var line = 0; line < lines; line++) {
        var run = -1, runCol = 0;
        for (var k = 0; k <= along; k++) {
          var col = -1, exposed = false;
          if (k < along) {
            var tx = vertical ? line : k, ty = vertical ? k : line;
            var px = texel(m, x0 + tx, y0 + ty);
            if (px >= 0) {
              var nx = tx + (dir === 0 ? -1 : dir === 1 ? 1 : 0), ny = ty + (dir === 2 ? -1 : dir === 3 ? 1 : 0);
              var ins = nx >= 0 && ny >= 0 && nx < cw && ny < ch;
              exposed = !ins || texel(m, x0 + nx, y0 + ny) < 0;
              col = px;
            }
          }
          if (run >= 0 && (!exposed || col !== runCol)) {
            var edge = vertical ? (dir === 0 ? line : line + 1) : (dir === 2 ? line : line + 1);
            out.push(vertical ? [edge / cw, run / ch, edge / cw, k / ch, runCol, dir] : [run / cw, edge / ch, k / cw, edge / ch, runCol, dir]);
            run = -1;
          }
          if (exposed && run < 0) { run = k; runCol = col; }
        }
      }
    }
    m.walls[idx] = out;
    return out;
  }

  var LX = 0.35, LY = -0.85, LZ = 0.40;
  function lightOf(nx, ny, nz) {
    var len = Math.sqrt(nx * nx + ny * ny + nz * nz);
    if (len < 1e-6) return 0.8;
    return 0.56 + 0.44 * Math.max(0, (nx * LX + ny * LY + nz * LZ) / (len * 1.0315));
  }

  Model.prototype.colour = function (i, t) {
    if (i < 0 || i >= this.palette.length) return 0xff00ff;
    return this.chroma[i] ? hueShift(this.palette[i], t) : this.palette[i];
  };

  /* —— transforms —— */

  function transform(g, x, y, z, t, out) {
    var rx = g[3], ry = g[4], rz = g[5], dy = 0, anim = g[6];
    if (anim === 1) ry += g[7] * t;
    else if (anim === 2) dy = Math.sin(t * g[7] * Math.PI * 2) * g[8];
    else if (anim === 3) rz += Math.sin(t * g[7] * Math.PI * 2) * g[8];
    else if (anim === 4) rx += Math.sin(t * g[7] * Math.PI * 2) * g[8];
    else if (anim === 5) rz += g[7] * t;   // roll: a pinwheel turn about the facing axis (SourCosmeticModel)
    var px = g[0], py = g[1], pz = g[2];
    var lx = x - px, ly = y - py, lz = z - pz, c, s, n1, n2;
    if (rz) { c = Math.cos(rz * Math.PI / 180); s = Math.sin(rz * Math.PI / 180); n1 = lx * c - ly * s; n2 = lx * s + ly * c; lx = n1; ly = n2; }
    if (ry) { c = Math.cos(ry * Math.PI / 180); s = Math.sin(ry * Math.PI / 180); n1 = lx * c + lz * s; n2 = -lx * s + lz * c; lx = n1; lz = n2; }
    if (rx) { c = Math.cos(rx * Math.PI / 180); s = Math.sin(rx * Math.PI / 180); n1 = ly * c - lz * s; n2 = ly * s + lz * c; ly = n1; lz = n2; }
    out[0] = px + lx; out[1] = py + ly + dy; out[2] = pz + lz;
  }

  /** The arm this model is drawn on once its fit is applied (as the game's SourCosmeticModel.armFor). */
  Model.prototype.armFor = function (fit) {
    if (!(fit && fit.length > 4 && fit[4] > 0.5)) return this.anchor;
    return this.anchor === 'arm_l' ? 'arm_r' : this.anchor === 'arm_r' ? 'arm_l' : this.anchor;
  };

  Model.prototype.fitPivot = function () {
    if (this.wings) return [0, this.rootY, this.rootZ];
    if (this.anchor === 'arm_l' || this.anchor === 'arm_r') return [0, 8, 0];
    return this.anchor === 'head' ? [0, -4, 0] : [0, 4, 0];
  };

  /**
   * SourCosmeticModel.emitterPoints: where every emitter is this frame, in model space (the wing posed, the lean and
   * the fit applied), [x,y,z] per entry - on a wing each emitter twice, the left wing's then the right's. Returns
   * [{e: emitter, x, y, z}].
   */
  Model.prototype.emitterPoints = function (phase, air, fold, fit) {
    var em = this.emitters || [], out = [];
    if (!em.length) return out;
    var wing = this.joints.length > 0, mats = null;
    if (wing) {
      mats = new Array(this.joints.length);
      var kk = (this.wingIdle + (1 - this.wingIdle) * clamp01(air)) * (1 - clamp01(fold)), fo = clamp01(fold);
      var D = Math.PI / 180, sk = this.wingSkew || 0, ks = this.wingScale;
      for (var i = 0; i < this.joints.length; i++) {
        var j = this.joints[i], beat = phase * j[16];
        var L = local(j[1], j[2], j[3], (j[4] + j[13] * fo + j[7] * kk * stroke(beat + j[10], sk)) * D,
          (j[5] + j[14] * fo + j[8] * kk * stroke(beat + j[11], sk)) * D, (j[6] + j[15] * fo + j[9] * kk * stroke(beat + j[12], sk)) * D);
        var parent = Math.floor(j[0]);
        mats[i] = parent < 0 ? mulA([ks, 0, 0, 0, ks, 0, 0, 0, ks, this.rootX, this.rootY, this.rootZ], L) : mulA(mats[parent], L);
      }
    }
    var tl = this.rootLean ? Math.tan(this.rootLean * Math.PI / 180) : 0;
    var fitted = fit && (fit[0] !== 1 || fit[1] !== 0 || fit[2] !== 0 || fit[3] !== 0), pv = fitted ? this.fitPivot() : null;
    for (var k = 0; k < em.length; k++) {
      for (var side = wing ? -1 : 1; side <= 1; side += 2) {
        var e = em[k], p;
        if (wing && e.joint >= 0 && e.joint < mats.length) p = apply(mats[e.joint], [e.x, e.y, e.z], side);
        else p = [e.x * side, e.y, e.z];
        if (wing && tl && this.rootY - p[1] > 0) p[2] += (this.rootY - p[1]) * tl;
        if (fitted) for (var c = 0; c < 3; c++) p[c] = pv[c] + (p[c] - pv[c]) * fit[0] + fit[1 + c];
        out.push({ e: e, x: p[0], y: p[1], z: p[2] });
      }
    }
    return out;
  };

  /* —— wing skeleton maths (affine 3x4: 9 rotation entries by rows, then the translation) —— */

  function mul3(a, b) {
    var o = new Array(9);
    for (var r = 0; r < 3; r++) for (var c = 0; c < 3; c++) o[r * 3 + c] = a[r * 3] * b[c] + a[r * 3 + 1] * b[3 + c] + a[r * 3 + 2] * b[6 + c];
    return o;
  }
  function mulA(a, b) {
    var r = mul3(a, b);
    r.push(a[0] * b[9] + a[1] * b[10] + a[2] * b[11] + a[9],
      a[3] * b[9] + a[4] * b[10] + a[5] * b[11] + a[10],
      a[6] * b[9] + a[7] * b[10] + a[8] * b[11] + a[11]);
    return r;
  }
  function local(ox, oy, oz, yaw, lift, twist) {
    var cy = Math.cos(yaw), sy = Math.sin(yaw), cl = Math.cos(lift), sl = Math.sin(lift), ct = Math.cos(twist), st = Math.sin(twist);
    var r = mul3([1, 0, 0, 0, ct, -st, 0, st, ct], mul3([cy, 0, -sy, 0, 1, 0, sy, 0, cy], [cl, sl, 0, -sl, cl, 0, 0, 0, 1]));
    r.push(ox, oy, oz);
    return r;
  }
  function apply(m, p, side) {
    var x = m[0] * p[0] + m[1] * p[1] + m[2] * p[2] + m[9];
    var y = m[3] * p[0] + m[4] * p[1] + m[5] * p[2] + m[10];
    var z = m[6] * p[0] + m[7] * p[1] + m[8] * p[2] + m[11];
    return [side * x, y, z];
  }
  /* SourCosmeticModel.stroke: the wing beat, a sine with its phase warped by skew (0 = pure). Float-rounded like the game's. */
  function stroke(x, skew) { skew = Math.fround(skew || 0); return Math.fround(Math.sin(x - skew * Math.sin(x))); }

  function clamp01(v) { return v < 0 ? 0 : v > 1 ? 1 : v; }

  /* —— emit —— */

  Model.prototype.emit = function (t, phase, air, fold, fit, sink) {
    var self = this;
    var out = sink;
    if (fit && (fit[0] !== 1 || fit[1] || fit[2] || fit[3])) {
      var k = fit[0], ox = fit[1], oy = fit[2], oz = fit[3], pv = this.fitPivot();
      var moved = new Array(12);
      out = function (q, c, uv, em) {
        for (var i = 0; i < 12; i += 3) {
          moved[i] = pv[0] + (q[i] - pv[0]) * k + ox;
          moved[i + 1] = pv[1] + (q[i + 1] - pv[1]) * k + oy;
          moved[i + 2] = pv[2] + (q[i + 2] - pv[2]) * k + oz;
        }
        sink(moved, c, uv, em);
      };
    }
    var q = new Array(12), qc = [0, 0, 0, 0];
    var pq = new Array(12), pc = [0, 0, 0, 0], pu = new Array(8);   // drawPlane's quads (see there)
    function face(a, b, c, d, col, em) {
      q[0] = a[0]; q[1] = a[1]; q[2] = a[2]; q[3] = b[0]; q[4] = b[1]; q[5] = b[2];
      q[6] = c[0]; q[7] = c[1]; q[8] = c[2]; q[9] = d[0]; q[10] = d[1]; q[11] = d[2];
      qc[0] = qc[1] = qc[2] = qc[3] = col;
      out(q, qc, null, em);
    }
    function boxFaces(w, col, em) {
      face(w[3], w[2], w[1], w[0], scale(col, 0.8), em);
      face(w[4], w[5], w[6], w[7], scale(col, 0.8), em);
      face(w[0], w[1], w[5], w[4], col, em);
      face(w[7], w[6], w[2], w[3], scale(col, 0.5), em);
      face(w[0], w[4], w[7], w[3], scale(col, 0.65), em);
      face(w[1], w[2], w[6], w[5], scale(col, 0.65), em);
    }
    function corners(x0, y0, z0, x1, y1, z1) {
      return [[x0, y0, z0], [x1, y0, z0], [x1, y1, z0], [x0, y1, z0], [x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]];
    }
    var extras = !!(fit && fit.length > 4 && fit[4] > 0.5);
    function optOff(g) {
      if (!g) return false;
      if (Math.floor(g[6]) === 6) return !extras;
      if (Math.floor(g[6]) === 7) {   // a flipbook page (SourCosmeticModel.frameOff)
        var idx = Math.floor(g[8] + 1e-4), n = Math.max(1, Math.round((g[8] - idx) * 100));
        return Math.floor(t * g[7]) % n !== idx;
      }
      return false;
    }
    this.boxes.forEach(function (b) {
      var g = self.groups[b[7]], ci = b[6];
      if (optOff(g)) return;
      var w = corners(b[0], b[1], b[2], b[3], b[4], b[5]).map(function (p) { var o = [0, 0, 0]; transform(g, p[0], p[1], p[2], t, o); return o; });
      boxFaces(w, self.colour(ci, t), !!self.emissive[ci]);
    });
    this.panels.forEach(function (p) {
      var tt = p.t, px = p.px, cols = Math.floor(tt[9]), rows = px.length / cols, g = self.groups[tt[11]];
      if (optOff(g)) return;
      var sh = tt[10] <= 0 ? 1 : tt[10];
      function pt(u, v) {
        var o = [0, 0, 0];
        transform(g, tt[0] + tt[3] * u + tt[6] * v, tt[1] + tt[4] * u + tt[7] * v, tt[2] + tt[5] * u + tt[8] * v, t, o);
        return o;
      }
      for (var r = 0; r < rows; r++) {
        var c0 = 0;
        while (c0 < cols) {
          var ci = px[r * cols + c0], run = c0 + 1;
          while (run < cols && px[r * cols + run] === ci) run++;
          if (ci >= 0) {
            var u0 = c0 / cols, u1 = run / cols, v0 = r / rows, v1 = (r + 1) / rows;
            face(pt(u0, v0), pt(u1, v0), pt(u1, v1), pt(u0, v1), scale(self.colour(ci, t), sh), !!self.emissive[ci]);
          }
          c0 = run;
        }
      }
    });
    var tw = this.texW || 1, th = this.texH || 1;
    function planeCorners(u) {
      return [[u[1], u[2], u[3]], [u[1] + u[4], u[2] + u[5], u[3] + u[6]],
        [u[1] + u[4] + u[7], u[2] + u[5] + u[8], u[3] + u[6] + u[9]], [u[1] + u[7], u[2] + u[8], u[3] + u[9]]];
    }
    /* SourCosmeticModel.drawPlane: posed corners -> lit faces, then the extruded texel-edge walls. */
    function drawPlane(u, pi, c, side, sk) {
      var ax = c[1][0] - c[0][0], ay = c[1][1] - c[0][1], az = c[1][2] - c[0][2];
      var bx = c[3][0] - c[0][0], by = c[3][1] - c[0][1], bz = c[3][2] - c[0][2];
      var nx = ay * bz - az * by, ny = az * bx - ax * bz, nz = ax * by - ay * bx;
      if (side < 0) { nx = -nx; ny = -ny; nz = -nz; }
      var nl = Math.sqrt(nx * nx + ny * ny + nz * nz), thick = u[16] * sk;
      var hx = 0, hy = 0, hz = 0;
      if (nl > 1e-6 && thick > 0) { var hh = thick / 2 / nl; hx = nx * hh; hy = ny * hh; hz = nz * hh; }
      var u0 = u[10] / tw, v0 = u[11] / th, u1 = u[12] / tw, v1 = u[13] / th;
      var sh = u[14] <= 0 ? 1 : u[14], em = u[15] > 0.5;
      var fr = scale(0xffffff, sh * lightOf(nx, ny, nz)), bk = scale(0xffffff, sh * lightOf(-nx, -ny, -nz) * 0.9);
      // a flat plane's back sits a hair behind its front, or the two z-fight (SourCosmeticModel.FLAT_BACK)
      var bkx = hx, bky = hy, bkz = hz;
      if (thick <= 0 && nl > 1e-6) { var fe = FLAT_BACK / nl; bkx = nx * fe; bky = ny * fe; bkz = nz * fe; }
      // Written into the reused pq/pc/pu arrays: this runs for every plane of a wing on every frame,
      // and the old per-corner arrays and [].concat were most of the Cosmetics page's 3D cost. Same sums, same order;
      // every sink reads the arrays before returning (the fit and lean wrappers copy them).
      var c0 = c[0], c1 = c[1], c2 = c[2], c3 = c[3];
      pq[0] = c0[0] + hx; pq[1] = c0[1] + hy; pq[2] = c0[2] + hz; pq[3] = c1[0] + hx; pq[4] = c1[1] + hy; pq[5] = c1[2] + hz;
      pq[6] = c2[0] + hx; pq[7] = c2[1] + hy; pq[8] = c2[2] + hz; pq[9] = c3[0] + hx; pq[10] = c3[1] + hy; pq[11] = c3[2] + hz;
      pc[0] = pc[1] = pc[2] = pc[3] = fr;
      pu[0] = u0; pu[1] = v0; pu[2] = u1; pu[3] = v0; pu[4] = u1; pu[5] = v1; pu[6] = u0; pu[7] = v1;
      out(pq, pc, pu, em);
      pq[0] = c3[0] - bkx; pq[1] = c3[1] - bky; pq[2] = c3[2] - bkz; pq[3] = c2[0] - bkx; pq[4] = c2[1] - bky; pq[5] = c2[2] - bkz;
      pq[6] = c1[0] - bkx; pq[7] = c1[1] - bky; pq[8] = c1[2] - bkz; pq[9] = c0[0] - bkx; pq[10] = c0[1] - bky; pq[11] = c0[2] - bkz;
      pc[0] = pc[1] = pc[2] = pc[3] = bk;
      pu[0] = u0; pu[1] = v1; pu[2] = u1; pu[3] = v1; pu[4] = u1; pu[5] = v0; pu[6] = u0; pu[7] = v0;
      out(pq, pc, pu, em);
      if (thick <= 0 || !self.pixels) return;
      var dl0 = lightOf(-ax, -ay, -az), dl1 = lightOf(ax, ay, az), dl2 = lightOf(-bx, -by, -bz), dl3 = lightOf(bx, by, bz);
      var walls = wallsFor(self, pi);
      for (var wi = 0; wi < walls.length; wi++) {
        var wl = walls[wi];
        var p0x = c0[0] + ax * wl[0] + bx * wl[1], p0y = c0[1] + ay * wl[0] + by * wl[1], p0z = c0[2] + az * wl[0] + bz * wl[1];
        var p1x = c0[0] + ax * wl[2] + bx * wl[3], p1y = c0[1] + ay * wl[2] + by * wl[3], p1z = c0[2] + az * wl[2] + bz * wl[3];
        var d = wl[5], wc = scale(wl[4], sh * (d === 0 ? dl0 : d === 1 ? dl1 : d === 2 ? dl2 : dl3) * 0.85);
        pq[0] = p0x + hx; pq[1] = p0y + hy; pq[2] = p0z + hz; pq[3] = p1x + hx; pq[4] = p1y + hy; pq[5] = p1z + hz;
        pq[6] = p1x - hx; pq[7] = p1y - hy; pq[8] = p1z - hz; pq[9] = p0x - hx; pq[10] = p0y - hy; pq[11] = p0z - hz;
        pc[0] = pc[1] = pc[2] = pc[3] = wc;
        out(pq, pc, null, em);
      }
    }
    if (this.textureUrl) {
      this.planes.forEach(function (u, pi) {
        var g = Math.floor(u[0]) - 1000;
        if (g < 0 || g >= self.groups.length || optOff(self.groups[g])) return;
        var c = planeCorners(u).map(function (p) { var o = [0, 0, 0]; transform(self.groups[g], p[0], p[1], p[2], t, o); return o; });
        drawPlane(u, pi, c, 1, 1);
      });
    }
    if (!this.joints.length) return;

    // the lean (O= 4th value): above the root, z grows by tan(lean) per pixel of height, before the fit (as in the game)
    if (this.rootLean) {
      var fitOut = out, tl = Math.fround(Math.tan(this.rootLean * Math.PI / 180)), ry = this.rootY, sheared = new Array(12);
      out = function (q, c, uv, em) {
        for (var i = 0; i < 12; i += 3) {
          var up = ry - q[i + 1];
          sheared[i] = q[i]; sheared[i + 1] = q[i + 1];
          sheared[i + 2] = up > 0 ? q[i + 2] + up * tl : q[i + 2];
        }
        fitOut(sheared, c, uv, em);
      };
    }

    // —— the wing skeleton: SourCosmeticModel.emitWings
    var n = this.joints.length, mats = new Array(n);
    var kk = (this.wingIdle + (1 - this.wingIdle) * clamp01(air)) * (1 - clamp01(fold));
    var fo = clamp01(fold);
    var D = Math.PI / 180;
    for (var i = 0; i < n; i++) {
      var j = this.joints[i], beat = phase * j[16];
      var sk = this.wingSkew || 0;
      var L = local(j[1], j[2], j[3], (j[4] + j[13] * fo + j[7] * kk * stroke(beat + j[10], sk)) * D,
        (j[5] + j[14] * fo + j[8] * kk * stroke(beat + j[11], sk)) * D, (j[6] + j[15] * fo + j[9] * kk * stroke(beat + j[12], sk)) * D);
      var parent = Math.floor(j[0]);
      var ks = this.wingScale;
      mats[i] = parent < 0 ? mulA([ks, 0, 0, 0, ks, 0, 0, 0, ks, this.rootX, this.rootY, this.rootZ], L) : mulA(mats[parent], L);
    }
    function fan(p, col, sh, em) {
      var m2 = p.length;
      for (var i2 = 1; i2 + 1 < m2; i2 += 2) {
        var idx = [0, i2, i2 + 1, Math.min(i2 + 2, m2 - 1)];
        for (var a = 0; a < 4; a++) {
          q[a * 3] = p[idx[a]][0]; q[a * 3 + 1] = p[idx[a]][1]; q[a * 3 + 2] = p[idx[a]][2];
          qc[a] = scale(col[idx[a]], sh);
        }
        out(q, qc, null, em);
      }
    }
    for (var side = -1; side <= 1; side += 2) {
      if (this.textureUrl) {
        this.planes.forEach(function (u, pi) {
          var jj = Math.floor(u[0]);
          if (jj < 0 || jj >= n) return;
          var c = planeCorners(u).map(function (p) { return apply(mats[jj], p, side); });
          drawPlane(u, pi, c, side, self.wingScale);
        });
      }
      this.slabs.forEach(function (s) {
        var cnt = (s.length - 2) / 5, em = !!self.emissive[s[6]];
        var p = [], col = [];
        for (var i3 = 0; i3 < cnt; i3++) {
          var at = 2 + i3 * 5, jj = Math.floor(s[at + 3]);
          p.push(jj >= 0 && jj < n ? apply(mats[jj], [s[at], s[at + 1], s[at + 2]], side) : [side * (self.rootX + s[at]), s[at + 1], s[at + 2]]);
          col.push(self.colour(s[at + 4], t));
        }
        var nx = 0, ny = 0, nz = 0;
        for (var e = 0; e < cnt; e++) {
          var A = p[e], B = p[(e + 1) % cnt];
          nx += (A[1] - B[1]) * (A[2] + B[2]); ny += (A[2] - B[2]) * (A[0] + B[0]); nz += (A[0] - B[0]) * (A[1] + B[1]);
        }
        var len = Math.sqrt(nx * nx + ny * ny + nz * nz);
        if (len < 1e-6) return;
        var h = s[0] / 2 / len;
        nx *= h; ny *= h; nz *= h;
        var sh = s[1] <= 0 ? 1 : s[1];
        var top = p.map(function (v) { return [v[0] + nx, v[1] + ny, v[2] + nz]; });
        var bot = p.map(function (v) { return [v[0] - nx, v[1] - ny, v[2] - nz]; });
        fan(top, col, sh, em);
        fan(bot, col, sh * 0.8, em);
        if (s[0] > 0.01) {
          for (var f = 0; f < cnt; f++) {
            var f2 = (f + 1) % cnt;
            q[0] = top[f][0]; q[1] = top[f][1]; q[2] = top[f][2]; q[3] = top[f2][0]; q[4] = top[f2][1]; q[5] = top[f2][2];
            q[6] = bot[f2][0]; q[7] = bot[f2][1]; q[8] = bot[f2][2]; q[9] = bot[f][0]; q[10] = bot[f][1]; q[11] = bot[f][2];
            qc[0] = qc[3] = scale(col[f], sh * 0.7);
            qc[1] = qc[2] = scale(col[f2], sh * 0.7);
            out(q, qc, null, em);
          }
        }
      });
      this.jboxes.forEach(function (b) {
        var jj = Math.floor(b[0]);
        if (jj < 0 || jj >= n) return;
        var ci = b[7];
        var w = corners(b[1], b[2], b[3], b[4], b[5], b[6]).map(function (pp) { return apply(mats[jj], pp, side); });
        boxFaces(w, self.colour(ci, t), !!self.emissive[ci]);
      });
    }
  };

  /*
   * The wing state, the game's SourAccessories.pose for a viewer: mode 'idle' (the standing breath), 'fly' (full
   * stroke), 'fold' (crouched). state is a small object the caller keeps per figure; dt is in game ticks.
   */
  function pose(state, dt, mode, m) {
    if (!state.init) { state.init = true; state.k = 0; state.phase = 0; }
    var target = mode === 'fold' ? -1 : mode === 'fly' ? 1 : 0;
    state.k += (target - state.k) * Math.min(1, dt * 0.15);
    var air = Math.max(0, state.k), fold = Math.max(0, -state.k);
    var speed = 0.21 * (m ? m.wingSpeed : 1);   // one steady breath (SourAccessories.BREATH)
    state.phase = (state.phase + dt * speed) % (Math.PI * 2 * 64);
    return { phase: state.phase, air: air, fold: fold };
  }

  function parseFit(text, type) {
    if (!text || !type) return null;
    var parts = String(text).split(';');
    for (var i = 0; i < parts.length; i++) {
      var c = parts[i].indexOf(':');
      if (c <= 0 || parts[i].slice(0, c).trim() !== type) continue;
      var v = parts[i].slice(c + 1).split(',').map(num);
      if (v.length < 4) return null;
      // a fifth value moves a wrist piece to the OTHER arm: 1 = swapped (SourCosmeticModel.armFor)
      var f = [v[0] <= 0 ? 1 : Math.max(FIT_SCALE_MIN, Math.min(FIT_SCALE_MAX, v[0])), v[1], v[2], v[3], v.length > 4 && v[4] > 0.5 ? 1 : 0];
      for (var j = 1; j < 4; j++) f[j] = Math.max(-FIT_OFFSET, Math.min(FIT_OFFSET, f[j]));
      return f;
    }
    return null;
  }

  /**
   * SourCosmeticParticles for a viewer: the same kinds, speeds and fades as the game's, in the viewer's own
   * space (model pixels, y DOWN as the model has it - so fire's rise is a negative y). One per figure.
   *   ps.emit(points, dt)   points from Model.emitterPoints, plus each point's world offset if the figure moves
   *   ps.tick(dt)           seconds
   *   ps.forEach(fn)        fn(x, y, z, half, rgb, alpha, glow), glowing ones last
   */
  function Particles() {
    this.list = [];
    this.debt = [];
    this.last = null;
  }
  Particles.MAX = 400;
  Particles.prototype.emit = function (points, dt) {
    if (!points.length || dt <= 0) return;
    dt = Math.min(dt, 0.1);
    if (this.debt.length !== points.length) { this.debt = points.map(function () { return 0; }); this.last = null; }
    for (var i = 0; i < points.length; i++) {
      var p = points[i], e = p.e, q = this.last ? this.last[i] : p;
      this.debt[i] += e.rate * dt;
      while (this.debt[i] >= 1) {
        this.debt[i] -= 1;
        if (this.list.length >= Particles.MAX) continue;
        var t = Math.random(), r = Math.random;
        var o = { x: q.x + (p.x - q.x) * t + (r() - 0.5) * 0.6, y: q.y + (p.y - q.y) * t + (r() - 0.5) * 0.6,
          z: q.z + (p.z - q.z) * t + (r() - 0.5) * 0.6, kind: e.kind, age: 0, life: e.life * (0.75 + r() * 0.5),
          size: e.size * (0.8 + r() * 0.4), seed: r() * 6.2832, from: e.from, to: e.to, glow: e.glow };
        // SourCosmeticParticles.spawn's speeds, in blocks a second: x16 for pixels, y negated (the model's y is down)
        if (e.kind === 0) { o.vx = (r() - 0.5) * 1.9; o.vy = -(4.5 + r() * 3.5); o.vz = (r() - 0.5) * 1.9; }
        else if (e.kind === 1) { o.vx = (r() - 0.5) * 1; o.vy = 0.8 + r() * 1.1; o.vz = (r() - 0.5) * 1; }
        else { o.vx = (r() - 0.5) * 19; o.vy = -(6.4 + r() * 9.6); o.vz = (r() - 0.5) * 19; }
        this.list.push(o);
      }
    }
    this.last = points.map(function (p) { return { x: p.x, y: p.y, z: p.z }; });
  };
  Particles.prototype.tick = function (dt) {
    dt = Math.min(dt, 0.1);
    var keep = [];
    for (var i = 0; i < this.list.length; i++) {
      var o = this.list[i];
      o.age += dt;
      if (o.age >= o.life) continue;
      var a = o.age;
      if (o.kind === 0) {
        o.vy *= 1 - 0.6 * dt;
        o.x += (o.vx + Math.sin(a * 9 + o.seed) * 0.96) * dt;
        o.z += (o.vz + Math.cos(a * 7 + o.seed) * 0.96) * dt;
      } else if (o.kind === 1) {
        o.x += (o.vx + Math.sin(a * 2.1 + o.seed) * 1.44) * dt;
        o.z += (o.vz + Math.cos(a * 1.7 + o.seed) * 1.44) * dt;
      } else {
        o.vy += 35 * dt;
        o.x += o.vx * dt; o.z += o.vz * dt;
        o.vx *= 1 - 1.5 * dt; o.vz *= 1 - 1.5 * dt;
      }
      o.y += o.vy * dt;
      keep.push(o);
    }
    this.list = keep;
  };
  Particles.prototype.forEach = function (fn) {
    for (var pass = 0; pass < 2; pass++) {
      for (var i = 0; i < this.list.length; i++) {
        var o = this.list[i];
        if (o.glow !== (pass === 1)) continue;
        var t = o.age / o.life, k = o.kind === 1 ? 0.7 : 0.6;
        var half = o.size * 0.5 * (o.kind === 0 ? 1 - 0.7 * t : 1);
        var alpha = t < k ? 1 : 1 - (t - k) / (1 - k);
        var r = ((o.from >> 16) & 255) + ((((o.to >> 16) & 255) - ((o.from >> 16) & 255)) * t);
        var g = ((o.from >> 8) & 255) + ((((o.to >> 8) & 255) - ((o.from >> 8) & 255)) * t);
        var b = (o.from & 255) + (((o.to & 255) - (o.from & 255)) * t);
        fn(o.x, o.y, o.z, half, (Math.round(r) << 16) | (Math.round(g) << 8) | Math.round(b), alpha, o.glow);
      }
    }
  };

  var api = {
    parse: parse, pose: pose, parseFit: parseFit, Particles: Particles,
    FIT_SCALE_MIN: FIT_SCALE_MIN, FIT_SCALE_MAX: FIT_SCALE_MAX, FIT_OFFSET: FIT_OFFSET
  };
  if (typeof window !== 'undefined') window.SourCosmeticModel = api;
  if (typeof module !== 'undefined' && module.exports) module.exports = api;
})();
