/*
 * SourSkinView — the player model, in raw WebGL.
 *
 * WHY THIS IS HAND-ROLLED. The page is a local resource, so a CDN copy of three.js cannot be
 * fetched and nothing may be bundled that we did not write. The alternative was a
 * CSS-3D box model, which is worse here for one concrete reason: fourteen boxes plus a cape need a
 * depth buffer, and CSS 3D has none — every rotation becomes a z-sorting problem that shows up as
 * an arm punching through a torso. About 400 lines of GL buys a real one.
 *
 * THE RULES THIS FILE KEEPS:
 *   · gl.NEAREST on both filters FOR THE SKIN. A bilinearly filtered Minecraft skin is a smear,
 *     and it is the single most obvious tell of a viewer built without care. A custom cape is the
 *     opposite case: it is a photo or a GIF at 16x, and the game samples it smooth (linear +
 *     mipmaps, SourCloakController) - drawn NEAREST it read as blocky next to the real thing.
 *   · Pointer events, never HTML5 drag. An embedded browser window may not start the OS drag loop
 *     for an in-page element, which leaves HTML5 drag dead on arrival.
 *   · The background is STATIC and lives in CSS behind a transparent canvas. No skybox, no moving
 *     scene — an explicit requirement, not a detail.
 *   · `body.no-motion` stops the loop, and so does leaving the screen.
 */
(function () {
  'use strict';

  /* ————————————————————————— shaders ————————————————————————— */

  var VERTEX_SOURCE = [
    'attribute vec3 aPos;',
    'attribute vec2 aUv;',
    'attribute float aShade;',
    'uniform mat4 uMvp;',
    // An animated cloak arrives as ONE sheet of cape atlases. Rather than re-uploading a texture
    // per frame, the mesh keeps its atlas UVs and these two shrink and slide them onto whichever
    // tile is showing. (1,1)/(0,0) is a plain single-atlas texture.
    'uniform vec2 uUvScale;',
    'uniform vec2 uUvOffset;',
    'varying vec2 vUv;',
    'varying float vShade;',
    'void main() {',
    '  vUv = aUv * uUvScale + uUvOffset;',
    '  vShade = aShade;',
    '  gl_Position = uMvp * vec4(aPos, 1.0);',
    '}'
  ].join('\n');

  /* `discard` rather than blending: the hat and sleeve layers are mostly transparent, and discarding
     lets them share the depth buffer with the base layer instead of needing a back-to-front sort
     that would have to be redone every time the model turns. */
  var FRAGMENT_SOURCE = [
    'precision mediump float;',
    'uniform sampler2D uTex;',
    'varying vec2 vUv;',
    'varying float vShade;',
    'void main() {',
    '  vec4 texel = texture2D(uTex, vUv);',
    '  if (texel.a < 0.05) { discard; }',
    '  gl_FragColor = vec4(texel.rgb * vShade, 1.0);',
    '}'
  ].join('\n');

  /* Store accessories: untextured, one colour per vertex - the same quads the game's SourAccessoryLayer
     draws, from the same model string (sourmodel.js is SourCosmeticModel.java's twin). */
  var ACC_VERTEX_SOURCE = [
    'attribute vec3 aPos;',
    'attribute vec3 aCol;',
    'attribute vec2 aUv;',
    'uniform mat4 uMvp;',
    'varying vec3 vCol;',
    'varying vec2 vUv;',
    'void main() {',
    '  vCol = aCol;',
    '  vUv = aUv;',
    '  gl_Position = uMvp * vec4(aPos, 1.0);',
    '}'
  ].join('\n');
  /* Painted wings: the atlas is sampled NEAREST and cut at half alpha - pixel art with a crisp silhouette,
     as the game draws it. Untextured quads pass uUseTex = 0. Jewellery (necklace, wrist chain, watch) is the
     exception, as in the game (SourCosmeticModel.smooth): its rendered art is sampled LINEAR and blended on its own
     alpha (uSmooth = 1), so a style-2 chain's soft edges and contact shadow survive. A smooth wing (Q=1) is sampled
     LINEAR too but cut at half alpha, unblended (uSmooth = 2) - its overlapping planes are not depth-sorted. */
  var ACC_FRAGMENT_SOURCE = [
    'precision mediump float;',
    'uniform sampler2D uTex;',
    'uniform float uUseTex;',
    'uniform float uSmooth;',
    'uniform vec4 uTint;',
    'varying vec3 vCol;',
    'varying vec2 vUv;',
    'void main() {',
    '  vec4 t = uUseTex > 0.5 ? texture2D(uTex, vUv) : vec4(1.0);',
    '  vec3 c = t.rgb * vCol; c = mix(c, uTint.rgb * dot(c, vec3(0.3, 0.6, 0.1)) * 1.9, uTint.a);',
    '  if (uSmooth > 1.5) {',
    '    if (t.a < 0.5) { discard; }',
    '    gl_FragColor = vec4(c, 1.0);',
    '    return;',
    '  }',
    '  if (uSmooth > 0.5) {',
    '    if (t.a < 0.02) { discard; }',
    '    gl_FragColor = vec4(c, t.a);',
    '    return;',
    '  }',
    '  if (t.a < 0.5) { discard; }',
    '  gl_FragColor = vec4(c, 1.0);',
    '}'
  ].join('\n');

  /* Flat per-face light, the way the game lights a block: fixed to the FACE, not to the camera. A
     camera-relative light would make a skin's own shading fight the model's, and the whole point of
     a pixel-art figure is that its texture is already the lighting. */
  var SHADE = { top: 1.0, bottom: 0.55, front: 0.94, back: 0.74, side: 0.80 };

  /* One skin pixel is one model unit. Everything below is in those units, with the feet at y=0. */
  /* The figure is 32 units tall and a 30-degree vertical field at this distance shows about 39, so
     it stands in the frame with a couple of units of air above the hat and below the feet. Closer
     than this and the head touches the top edge of a 380px stage. */
  var VIEW_TARGET_Y = 16.5;
  var DEFAULT_DISTANCE = 72;
  var MIN_DISTANCE = 38;
  var MAX_DISTANCE = 130;
  var DEFAULT_PITCH = 0.06;
  var PITCH_LIMIT = 0.9;
  // How far a pointer zoom may move the aim: the feet to the top of a hat (model units, y up).
  var AIM_MIN_Y = 2;
  var AIM_MAX_Y = 32;

  /* Nudges the sampled rectangle a hair inside its region. With NEAREST, a UV that lands exactly on
     a region's far edge samples the FIRST texel of the next region — the classic one-pixel bleed
     that puts a stripe of the back of the head down the side of the face. */
  var TEXEL_INSET = 0.002;

  /* ————————————————————————— small matrix maths ————————————————————————— */

  function identity() {
    return new Float32Array([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]);
  }

  /** out = a * b, column-major, the layout GL wants. */
  function multiply(out, a, b) {
    for (var col = 0; col < 4; col++) {
      for (var row = 0; row < 4; row++) {
        out[col * 4 + row] = a[row] * b[col * 4]
          + a[4 + row] * b[col * 4 + 1]
          + a[8 + row] * b[col * 4 + 2]
          + a[12 + row] * b[col * 4 + 3];
      }
    }
    return out;
  }

  function perspective(out, fovY, aspect, near, far) {
    var f = 1 / Math.tan(fovY / 2);
    out[0] = f / aspect; out[1] = 0; out[2] = 0; out[3] = 0;
    out[4] = 0; out[5] = f; out[6] = 0; out[7] = 0;
    out[8] = 0; out[9] = 0; out[10] = (far + near) / (near - far); out[11] = -1;
    out[12] = 0; out[13] = 0; out[14] = (2 * far * near) / (near - far); out[15] = 0;
    return out;
  }

  function lookAt(out, eye, target) {
    var fx = target[0] - eye[0], fy = target[1] - eye[1], fz = target[2] - eye[2];
    var fl = Math.sqrt(fx * fx + fy * fy + fz * fz) || 1;
    fx /= fl; fy /= fl; fz /= fl;
    // s = forward x up, with up folded in as world +y. The pitch clamp keeps the camera off the
    // poles, so this cross product never degenerates and no fallback axis is needed.
    var sx = -fz, sy = 0, sz = fx;
    var sl = Math.sqrt(sx * sx + sy * sy + sz * sz) || 1;
    sx /= sl; sy /= sl; sz /= sl;
    var ux = sy * fz - sz * fy, uy = sz * fx - sx * fz, uz = sx * fy - sy * fx;
    out[0] = sx; out[1] = ux; out[2] = -fx; out[3] = 0;
    out[4] = sy; out[5] = uy; out[6] = -fy; out[7] = 0;
    out[8] = sz; out[9] = uz; out[10] = -fz; out[11] = 0;
    out[12] = -(sx * eye[0] + sy * eye[1] + sz * eye[2]);
    out[13] = -(ux * eye[0] + uy * eye[1] + uz * eye[2]);
    out[14] = fx * eye[0] + fy * eye[1] + fz * eye[2];
    out[15] = 1;
    return out;
  }

  /** Translate, then rotate about X — the cape's hinge at the top of the back. */
  function hinge(out, tx, ty, tz, angle) {
    var c = Math.cos(angle), s = Math.sin(angle);
    out[0] = 1; out[1] = 0; out[2] = 0; out[3] = 0;
    out[4] = 0; out[5] = c; out[6] = s; out[7] = 0;
    out[8] = 0; out[9] = -s; out[10] = c; out[11] = 0;
    out[12] = tx; out[13] = ty; out[14] = tz; out[15] = 1;
    return out;
  }

  /* ————————————————————————— geometry ————————————————————————— */

  /**
   * One quad, given its four corners as seen FROM OUTSIDE the box: top-left, top-right,
   * bottom-right, bottom-left. Taking the corners in viewing order is what keeps the texture the
   * right way up on every face without a table of special cases.
   */
  function quad(out, a, b, c, d, u0, v0, u1, v1, shade) {
    var verts = [a, b, c, a, c, d];
    var uvs = [[u0, v0], [u1, v0], [u1, v1], [u0, v0], [u1, v1], [u0, v1]];
    for (var i = 0; i < 6; i++) {
      out.push(verts[i][0], verts[i][1], verts[i][2], uvs[i][0], uvs[i][1], shade);
    }
  }

  /**
   * One box, unwrapped the way the game unwraps it.
   *
   * The sheet holds four side panels in a row at `v + depth`: [-x][+z][+x][-z], each as wide as the
   * dimension it covers; above them sit the top and bottom, each `width x depth`. `+z` is the face
   * the figure looks along, so the "front" panel — the one carrying the player's face at 8,8 — is
   * the second block, not the first.
   *
   * `flipZ` swaps which panel lands on which z face. The cape needs it: its decorated panel is at
   * u 1..11, the same slot a body's FRONT occupies, but it has to end up pointing away from the
   * player's back. Swapping the two panels does that without mirroring the artwork, which is what
   * rotating the box 180 degrees would have done.
   *
   * `mirror` reuses one side's artwork on the other, reversed — a legacy 64x32 skin has no left-arm
   * or left-leg regions at all, and the game mirrors the right ones exactly like this.
   */
  function pushBox(out, box) {
    var grow = box.inflate || 0;
    var hw = box.w / 2 + grow, hh = box.h / 2 + grow, hd = box.d / 2 + grow;
    var x0 = box.x - hw, x1 = box.x + hw;
    var y0 = box.y - hh, y1 = box.y + hh;
    var z0 = box.z - hd, z1 = box.z + hd;

    var tw = box.texW, th = box.texH;
    var u = box.u, v = box.v, w = box.w, d = box.d, h = box.h;

    var negX = [u, u + d];
    var posZ = [u + d, u + d + w];
    var posX = [u + d + w, u + d + w + d];
    var negZ = [u + d + w + d, u + d + w + d + w];
    if (box.flipZ) {
      // The WHOLE box turns (in game the cape is a box rotated 180 degrees), so the side walls swap
      // too and the caps turn below. Swapping only the z panels put the design's u=1 edge next to
      // the u 11..12 wall and left both caps reversed. The in-game viewer does the same.
      var swapZ = posZ; posZ = negZ; negZ = swapZ;
      var swapXf = posX; posX = negX; negX = swapXf;
    }
    if (box.mirror) {
      var swapX = negX; negX = posX; posX = swapX;
    }

    var vTop = v + d, vLow = v + d + h;
    var e = TEXEL_INSET;
    // `mirror` also reverses each panel's own direction, so the artwork reads as a reflection
    // rather than as the same side pasted on backwards.
    function span(block) {
      var lo = (block[0] + e) / tw, hi = (block[1] - e) / tw;
      return box.mirror ? [hi, lo] : [lo, hi];
    }
    var vt = (vTop + e) / th, vb = (vLow - e) / th;
    var vCapTop = (v + e) / th, vCapLow = (v + d - e) / th;

    var sz = span(posZ);
    quad(out, [x0, y1, z1], [x1, y1, z1], [x1, y0, z1], [x0, y0, z1],
      sz[0], vt, sz[1], vb, SHADE.front);

    var sZn = span(negZ);
    quad(out, [x1, y1, z0], [x0, y1, z0], [x0, y0, z0], [x1, y0, z0],
      sZn[0], vt, sZn[1], vb, SHADE.back);

    var sXp = span(posX);
    quad(out, [x1, y1, z1], [x1, y1, z0], [x1, y0, z0], [x1, y0, z1],
      sXp[0], vt, sXp[1], vb, SHADE.side);

    var sXn = span(negX);
    quad(out, [x0, y1, z0], [x0, y1, z1], [x0, y0, z1], [x0, y0, z0],
      sXn[0], vt, sXn[1], vb, SHADE.side);

    var sTop = span([u + d, u + d + w]);
    if (box.flipZ) {
      quad(out, [x0, y1, z0], [x1, y1, z0], [x1, y1, z1], [x0, y1, z1],
        sTop[1], vCapLow, sTop[0], vCapTop, SHADE.top);
    } else {
      quad(out, [x0, y1, z0], [x1, y1, z0], [x1, y1, z1], [x0, y1, z1],
        sTop[0], vCapTop, sTop[1], vCapLow, SHADE.top);
    }

    // The cape's underside artwork is the painted hem at u 1..11, v 17..18 (cloakimg.rs's
    // wrap_edges); the generic u+d+w.. slot on row 0 is never written, so sampling it drew a
    // transparent face - a hole at the bottom (bottomUv).
    var sBot, vBotTop = vCapTop, vBotLow = vCapLow;
    if (box.bottomUv) {
      sBot = span([box.bottomUv[0], box.bottomUv[1]]);
      vBotTop = (box.bottomUv[2] + e) / th;
      vBotLow = (box.bottomUv[3] - e) / th;
    } else {
      sBot = span([u + d + w, u + d + w + w]);
      // vanilla's down face runs v+d -> v: the region's LAST row meets the FRONT
      vBotTop = vCapLow;
      vBotLow = vCapTop;
    }
    if (box.flipZ) {
      quad(out, [x0, y0, z1], [x1, y0, z1], [x1, y0, z0], [x0, y0, z0],
        sBot[1], vBotLow, sBot[0], vBotTop, SHADE.bottom);
    } else {
      quad(out, [x0, y0, z1], [x1, y0, z1], [x1, y0, z0], [x0, y0, z0],
        sBot[0], vBotTop, sBot[1], vBotLow, SHADE.bottom);
    }
  }

  /**
   * The figure, in two passes: the solid body, then the second layer.
   *
   * Sizes and offsets are the game's own. The slim model is 3px arms sitting half a pixel lower at
   * the shoulder, which is how the game does it — NOT a scaled-down classic arm, and NOT guessed
   * from the skin's pixels.
   *
   * A legacy 64x32 skin has only the hat overlay and no left-side regions at all, so its left limbs
   * mirror the right ones. Reading a 64x32 sheet as though it were 64x64 samples empty space and
   * renders an invisible left arm.
   */
  function buildFigure(slim, legacy) {
    var texH = legacy ? 32 : 64;
    var armW = slim ? 3 : 4;
    var armX = 4 + armW / 2;
    var armY = slim ? 17.5 : 18;
    var base = [];
    var overlay = [];

    function part(list, x, y, z, w, h, d, u, v, inflate, mirror) {
      pushBox(list, {
        x: x, y: y, z: z, w: w, h: h, d: d, u: u, v: v,
        texW: 64, texH: texH, inflate: inflate || 0, mirror: !!mirror
      });
    }

    part(base, 0, 28, 0, 8, 8, 8, 0, 0);            // head
    part(base, 0, 18, 0, 8, 12, 4, 16, 16);         // body
    part(base, -armX, armY, 0, armW, 12, 4, 40, 16);  // right arm
    part(base, -1.9, 6, 0, 4, 12, 4, 0, 16);        // right leg
    if (legacy) {
      part(base, armX, armY, 0, armW, 12, 4, 40, 16, 0, true);
      part(base, 1.9, 6, 0, 4, 12, 4, 0, 16, 0, true);
    } else {
      part(base, armX, armY, 0, armW, 12, 4, 32, 48);
      part(base, 1.9, 6, 0, 4, 12, 4, 16, 48);
    }

    // The hat is the one overlay a legacy skin carries; the rest of the second layer arrived with
    // the 64x64 sheet and is simply not there on an old one.
    part(overlay, 0, 28, 0, 8, 8, 8, 32, 0, 0.5);
    if (!legacy) {
      part(overlay, 0, 18, 0, 8, 12, 4, 16, 32, 0.25);
      part(overlay, -armX, armY, 0, armW, 12, 4, 40, 32, 0.25);
      part(overlay, armX, armY, 0, armW, 12, 4, 48, 48, 0.25);
      part(overlay, -1.9, 6, 0, 4, 12, 4, 0, 32, 0.25);
      part(overlay, 1.9, 6, 0, 4, 12, 4, 0, 48, 0.25);
    }
    return { base: new Float32Array(base), overlay: new Float32Array(overlay) };
  }

  /**
   * The cape: 10 wide, 16 tall, 1 deep, hung from the top of the back.
   *
   * Built about its own hinge (origin at the top edge, hanging down -y) so the sway is one rotation
   * rather than a rebuilt mesh. The atlas is the one `CloakPipelineService.capeAtlas` writes — the
   * same layout other players download — so what is shown here and what they see are the same file
   * laid out the same way.
   */
  function buildCape() {
    var verts = [];
    pushBox(verts, {
      x: 0, y: -8, z: -0.5, w: 10, h: 16, d: 1,
      u: 0, v: 0, texW: 64, texH: 32, inflate: 0, flipZ: true, bottomUv: [1, 11, 17, 18]
    });
    return new Float32Array(verts);
  }

  /* ————————————————————————— GL plumbing ————————————————————————— */

  function compile(gl, type, source) {
    var shader = gl.createShader(type);
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
      var log = gl.getShaderInfoLog(shader);
      gl.deleteShader(shader);
      throw new Error('shader: ' + log);
    }
    return shader;
  }

  function buildProgram(gl) {
    var program = gl.createProgram();
    gl.attachShader(program, compile(gl, gl.VERTEX_SHADER, VERTEX_SOURCE));
    gl.attachShader(program, compile(gl, gl.FRAGMENT_SHADER, FRAGMENT_SOURCE));
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
      throw new Error('link: ' + gl.getProgramInfoLog(program));
    }
    return program;
  }

  /** NEAREST on BOTH filters and clamped at the edges — see the file header. `smooth` is the cape:
      linear, plus mipmaps where WebGL 1 allows them (power-of-two sizes only). */
  function makeTexture(gl, image, smooth) {
    var texture = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, image);
    var pot = function (n) { return n > 0 && (n & (n - 1)) === 0; };
    var mips = smooth && pot(image.width) && pot(image.height);
    if (mips) {
      gl.generateMipmap(gl.TEXTURE_2D);
    }
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER,
        mips ? gl.LINEAR_MIPMAP_LINEAR : (smooth ? gl.LINEAR : gl.NEAREST));
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, smooth ? gl.LINEAR : gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    return texture;
  }

  function loadImage(uri, onDone) {
    if (!uri) {
      onDone(null);
      return;
    }
    var image = new Image();
    image.onload = function () { onDone(image); };
    image.onerror = function () { onDone(null); };
    image.src = uri;
  }

  /**
   * A skin the way the GAME reads it: an outer-layer region with no transparent pixel in it at all
   * is not an outer layer, it is a skin from before outer layers had transparency, and the game
   * makes the whole region invisible (ImageBufferDownload.parseUserSkin's setAreaTransparent).
   *
   * Notch's skin is a solid 64x32 picture whose hat region is opaque black, and without this the
   * viewer drew it - a black box for a head. Every one of the six regions
   * below gets the same test the game gives it; a modern skin, which always has some transparency
   * there, comes back untouched.
   *
   * Returns a canvas (or the image itself when its pixels cannot be read, e.g. a file: picture).
   */
  var OUTER_REGIONS = [
    // [test x0, y0, x1, y1,  clear x0, y0, x1, y1]. The hat is TESTED over the 32-row block the
    // game tests and CLEARED over its own 16 rows: the game clears all 32 and then makes rows 16-32
    // opaque again, which nets out to exactly this.
    [32, 0, 64, 32, 32, 0, 64, 16],
    [0, 32, 16, 48, 0, 32, 16, 48],
    [16, 32, 40, 48, 16, 32, 40, 48],
    [40, 32, 56, 48, 40, 32, 56, 48],
    [0, 48, 16, 64, 0, 48, 16, 64],
    [48, 48, 64, 64, 48, 48, 64, 64]
  ];
  /* Which parts paint a SECOND layer (the same test the game makes): accessories sit just outside
     that layer, and where a skin has none they tuck in by its thickness so they rest on the skin. [head, body, armL, armR] */
  function skinLayers(image) {
    try {
      var w = image.naturalWidth || image.width, h = image.naturalHeight || image.height;
      var canvas = document.createElement('canvas');
      canvas.width = w; canvas.height = h;
      var g = canvas.getContext('2d', { willReadFrequently: true });
      g.drawImage(image, 0, 0);
      var data = g.getImageData(0, 0, w, h).data, k = w / 64, legacy = h * 2 <= w;
      var any = function (x0, y0, x1, y1) {
        for (var y = Math.floor(y0 * k); y < Math.floor(y1 * k) && y < h; y++)
          for (var x = Math.floor(x0 * k); x < Math.floor(x1 * k); x++) if (data[(y * w + x) * 4 + 3] > 16) return true;
        return false;
      };
      return [any(32, 0, 64, 16), !legacy && any(16, 32, 40, 48), !legacy && any(48, 48, 64, 64), !legacy && any(40, 32, 56, 48)];
    } catch (e) {
      return [true, true, true, true];
    }
  }
  var TUCK_HEAD = 4.12 / 4.62, TUCK_BODY_X = 4.12 / 4.37, TUCK_BODY_Z = 2.12 / 2.37, TUCK_ARM = 2.17 / 2.42;

  function cleanSkin(image) {
    var w = image.naturalWidth || image.width;
    var h = image.naturalHeight || image.height;
    if (w !== 64 || (h !== 64 && h !== 32)) {
      return image;
    }
    try {
      var canvas = document.createElement('canvas');
      canvas.width = w;
      canvas.height = h;
      var g = canvas.getContext('2d', { willReadFrequently: true });
      g.drawImage(image, 0, 0);
      var data = g.getImageData(0, 0, w, h).data;
      for (var r = 0; r < OUTER_REGIONS.length; r++) {
        var q = OUTER_REGIONS[r];
        if (q[1] >= h) {
          continue;
        }
        var solid = true;
        for (var y = q[1]; y < Math.min(q[3], h) && solid; y++) {
          for (var x = q[0]; x < q[2]; x++) {
            if (data[(y * w + x) * 4 + 3] < 128) {
              solid = false;
              break;
            }
          }
        }
        if (solid) {
          g.clearRect(q[4], q[5], q[6] - q[4], Math.min(q[7], h) - q[5]);
        }
      }
      return canvas;
    } catch (unreadable) {
      return image;
    }
  }

  /* ————————————————————————— idle gate ————————————————————————— */

  /* A swaying cape (or an animated cloak) redraws the WebGL figure sixty times a second, and Chromium pays for every
     frame in its GPU process. With the launcher on a second screen, or behind the game when "On game launch" keeps
     it open, nobody is watching that motion, yet it can cost close to an hour of GPU-process CPU in a day of use.
     So an animation loop stops scheduling frames while the window is NOT focused and the pointer has
     not moved over it for IDLE_MS; the figure keeps its last frame. Focus, a click or a hover wakes every sleeper.
     Focused, it runs exactly as before. Loops that want the same gate use whenAwake(fn) in place of
     requestAnimationFrame(fn). */
  var IDLE_MS = 3000;
  var lastActive = Date.now();
  var sleepers = [];
  function awake() {
    return document.hasFocus() || Date.now() - lastActive < IDLE_MS;
  }
  function wake() {
    lastActive = Date.now();
    if (!sleepers.length) {
      return;
    }
    var list = sleepers;
    sleepers = [];
    for (var i = 0; i < list.length; i++) {
      window.requestAnimationFrame(list[i]);
    }
  }
  window.addEventListener('focus', wake);
  window.addEventListener('pointermove', wake, { passive: true });
  window.addEventListener('pointerdown', wake, { passive: true });
  /** requestAnimationFrame(fn) while someone could be looking; otherwise fn waits for the next wake. */
  function whenAwake(fn) {
    if (awake()) {
      return window.requestAnimationFrame(fn);
    }
    if (sleepers.indexOf(fn) < 0) {
      sleepers.push(fn);
    }
    return 0;
  }
  /** Drop a parked callback (a loop that was stopped must not come back on the next wake beside its restart). */
  function forget(fn) {
    var at = sleepers.indexOf(fn);
    if (at >= 0) {
      sleepers.splice(at, 1);
    }
  }

  /* ————————————————————————— the viewer ————————————————————————— */

  /* `home` is where the camera starts and where a double-click returns it: a skin view opens on
     the face; a cape preview opens on the back, because the cape is the subject. */
  function create(container, home) {
    var start0 = { yaw: (home && home.yaw) || 0, distance: (home && home.distance) || DEFAULT_DISTANCE,
      // a caller-chosen pitch (the flat up-down wings are a line from level, so the store looks down on them)
      pitch: (home && typeof home.pitch === 'number') ? Math.max(-PITCH_LIMIT, Math.min(PITCH_LIMIT, home.pitch)) : DEFAULT_PITCH };
    var canvas = document.createElement('canvas');
    canvas.className = 'sv-canvas';
    var note = document.createElement('div');
    note.className = 'sv-note';
    var hint = document.createElement('div');
    hint.className = 'sv-hint';
    // One short line. The full sentence wrapped to two lines across a 300px stage and laid itself
    // over the model's face, which is the one thing the panel exists to show.
    hint.textContent = 'Drag to turn · scroll to zoom';
    container.classList.add('sv-stage');
    container.appendChild(canvas);
    container.appendChild(note);
    container.appendChild(hint);

    var gl = null;
    try {
      // preserveDrawingBuffer so a caller can read pixels back in a LATER task than the draw. It keeps a
      // second full-size buffer per canvas that the GPU process may never discard,
      // so a caller that never reads later passes { preserve: false } (the v2 launcher). probe()
      // and toBlob() straight after a frame() read the buffer in the same task and need neither.
      var keep = !(home && home.preserve === false);
      gl = canvas.getContext('webgl', { alpha: true, antialias: false, preserveDrawingBuffer: keep })
        || canvas.getContext('experimental-webgl', { alpha: true, antialias: false, preserveDrawingBuffer: keep });
    } catch (ignored) {
      gl = null;
    }
    if (!gl) {
      canvas.remove();
      hint.remove();
      note.textContent = 'This preview needs graphics acceleration, which is switched off here.';
      note.classList.add('on');
      return { setModel: function () {}, start: function () {}, stop: function () {}, spin: function () {}, destroy: function () { note.remove(); }, supported: false };
    }

    var program = buildProgram(gl);
    var accProgram = (function () {
      var p = gl.createProgram();
      gl.attachShader(p, compile(gl, gl.VERTEX_SHADER, ACC_VERTEX_SOURCE));
      gl.attachShader(p, compile(gl, gl.FRAGMENT_SHADER, ACC_FRAGMENT_SOURCE));
      gl.linkProgram(p);
      return p;
    })();
    var accPos = gl.getAttribLocation(accProgram, 'aPos');
    var accCol = gl.getAttribLocation(accProgram, 'aCol');
    var accUv = gl.getAttribLocation(accProgram, 'aUv');
    var accMvp = gl.getUniformLocation(accProgram, 'uMvp');
    var accTexU = gl.getUniformLocation(accProgram, 'uTex');
    var accUseTex = gl.getUniformLocation(accProgram, 'uUseTex');
    var accTint = gl.getUniformLocation(accProgram, 'uTint');
    var accSmooth = gl.getUniformLocation(accProgram, 'uSmooth');
    /* One GL texture per model atlas, keyed by its data URL. */
    var accTextures = {};
    var accPixels = {};
    /* The jewellery texture: LINEAR, with each fully transparent texel given its neighbours' colour first (the
       game's SourAccessoryLayer.bleed) so filtering at an edge never averages the metal with black. */
    var accSmoothTextures = {};
    function accSmoothTexture(url) {
      if (accSmoothTextures[url] !== undefined) return accSmoothTextures[url];
      accSmoothTextures[url] = null;
      var img = new Image();
      img.onload = function () {
        var w = img.width, h = img.height, px;
        try {
          var cv = document.createElement('canvas');
          cv.width = w; cv.height = h;
          var g2 = cv.getContext('2d', { willReadFrequently: true });
          g2.drawImage(img, 0, 0);
          px = g2.getImageData(0, 0, w, h).data;
        } catch (ignored) { return; }
        for (var pass = 0; pass < 4; pass++) {
          var src = new Uint8ClampedArray(px), any = false;
          for (var y = 0; y < h; y++) {
            for (var x = 0; x < w; x++) {
              var i = (y * w + x) * 4;
              if (src[i + 3] !== 0 || (pass > 0 && (src[i] | src[i + 1] | src[i + 2]) !== 0)) continue;
              var r = 0, g = 0, b = 0, n = 0;
              for (var dy = -1; dy <= 1; dy++) {
                for (var dx = -1; dx <= 1; dx++) {
                  var nx = x + dx, ny = y + dy;
                  if ((!dx && !dy) || nx < 0 || ny < 0 || nx >= w || ny >= h) continue;
                  var j = (ny * w + nx) * 4;
                  if (src[j + 3] === 0 && (pass === 0 || (src[j] | src[j + 1] | src[j + 2]) === 0)) continue;
                  r += src[j]; g += src[j + 1]; b += src[j + 2]; n++;
                }
              }
              if (n) { px[i] = r / n; px[i + 1] = g / n; px[i + 2] = b / n; any = true; }
            }
          }
          if (!any) break;
        }
        var t = gl.createTexture();
        gl.bindTexture(gl.TEXTURE_2D, t);
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(px.buffer));
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
        accSmoothTextures[url] = t;
        nudge();
      };
      img.src = url;
      return null;
    }
    function accTexture(url, model, smooth) {
      if (!url) return null;
      if (smooth) return accSmoothTexture(url);
      if (accTextures[url] !== undefined) return accTextures[url];
      accTextures[url] = null;
      var img = new Image();
      img.onload = function () {
        var t = gl.createTexture();
        gl.bindTexture(gl.TEXTURE_2D, t);
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, img);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
        accTextures[url] = t;
        // the extruded planes' edge walls need the pixels: read them once off a canvas
        try {
          var cv = document.createElement('canvas');
          cv.width = img.width; cv.height = img.height;
          var g2 = cv.getContext('2d', { willReadFrequently: true });
          g2.drawImage(img, 0, 0);
          var px = g2.getImageData(0, 0, img.width, img.height).data;
          acc.list.forEach(function (it) { if (it.model.textureUrl === url) it.model.setPixels(img.width, img.height, px); });
          accPixels[url] = { w: img.width, h: img.height, data: px };
        } catch (ignored) { /* a tainted canvas: faces still draw, the walls do not */ }
        nudge();
      };
      img.src = url;
      return null;
    }
    var accBuffer = gl.createBuffer();
    /* What is worn: [{model (parsed), type, fit}] plus the animation clock, which only runs while playing. */
    var acc = { list: [], playing: true, mode: 'idle', time: 0, last: 0, wingState: {} };
    var attrPos = gl.getAttribLocation(program, 'aPos');
    var attrUv = gl.getAttribLocation(program, 'aUv');
    var attrShade = gl.getAttribLocation(program, 'aShade');
    var uniformMvp = gl.getUniformLocation(program, 'uMvp');
    var uniformTex = gl.getUniformLocation(program, 'uTex');
    var uniformUvScale = gl.getUniformLocation(program, 'uUvScale');
    var uniformUvOffset = gl.getUniformLocation(program, 'uUvOffset');

    var buffers = { base: gl.createBuffer(), overlay: gl.createBuffer(), cape: gl.createBuffer() };
    var counts = { base: 0, overlay: 0, cape: 0 };
    var textures = { skin: null, cape: null, sheet: null };
    /** What is already on the GPU, so an unchanged push costs nothing. See setModel. */
    var applied = { skin: null, slim: false, cape: null, sheet: null };
    /** An animated cloak: a square grid of cape atlases and the rate to walk it at. */
    var animation = { cols: 0, frames: 0, delayMs: 100, tile: null };
    /** Which sheet tile the last drawn frame used. Read back by the automation hook. */
    var lastFrame = -1;

    var camera = { yaw: start0.yaw, pitch: start0.pitch, distance: start0.distance,
      /* a close-up stage (the cosmetics lab's shot page) aims lower and comes closer than the launcher's */
      targetY: (home && home.targetY) || VIEW_TARGET_Y, minDistance: (home && home.minDistance) || MIN_DISTANCE };
    var running = false;
    var frame = 0;
    var startedAt = Date.now();
    var capeVertices = buildCape();

    var projection = identity();
    var view = identity();
    var viewProjection = identity();
    var model = identity();
    var mvp = identity();

    gl.enable(gl.DEPTH_TEST);
    // Culling is off on purpose: the figure's local space is the game's mirrored in z so the face
    // points at the camera, and a reflection reverses every winding. With a depth buffer and closed
    // boxes, culling is an optimisation worth exactly nothing here.
    gl.disable(gl.CULL_FACE);
    gl.clearColor(0, 0, 0, 0);

    /* Swapping a texture without deleting the old one leaks a whole skin per cloak edit, and the
       cloak editor pushes a new model on every slider release. */
    function setTexture(slot, image) {
      if (textures[slot]) {
        gl.deleteTexture(textures[slot]);
      }
      textures[slot] = image ? makeTexture(gl, image, slot === 'cape' || slot === 'sheet') : null;
    }

    function upload(name, vertices) {
      gl.bindBuffer(gl.ARRAY_BUFFER, buffers[name]);
      gl.bufferData(gl.ARRAY_BUFFER, vertices, gl.STATIC_DRAW);
      counts[name] = vertices.length / 6;
    }

    // Read the stage's size only when it can have changed: clientWidth on every frame forced a
    // layout of the whole page whenever it had changed since, at the display's refresh rate.
    // The ResizeObserver below marks it stale (it also fires once when observing starts); a pixel-ratio change (a
    // move to another monitor) is checked here. Without ResizeObserver it reads every frame as before.
    var sizeStale = true, sizeRatio = 0;
    function resize() {
      var ratio = window.devicePixelRatio || 1;
      if (sizer && !sizeStale && ratio === sizeRatio) return;
      sizeStale = false; sizeRatio = ratio;
      var w = Math.max(1, Math.round(container.clientWidth * ratio));
      var h = Math.max(1, Math.round(container.clientHeight * ratio));
      if (canvas.width !== w || canvas.height !== h) {
        canvas.width = w;
        canvas.height = h;
      }
    }

    var dead = false;
    function draw() {
      if (dead) {
        return;
      }
      resize();
      gl.viewport(0, 0, canvas.width, canvas.height);
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      if (!textures.skin || !counts.base) {
        return;
      }
      gl.useProgram(program);

      var aspect = canvas.width / Math.max(1, canvas.height);
      perspective(projection, 30 * Math.PI / 180, aspect, 1, 400);
      var cp = Math.cos(camera.pitch);
      var eye = [
        (camera.targetX || 0) + camera.distance * cp * Math.sin(camera.yaw),
        camera.targetY + camera.distance * Math.sin(camera.pitch),
        camera.distance * cp * Math.cos(camera.yaw)
      ];
      lookAt(view, eye, [camera.targetX || 0, camera.targetY, 0]);
      multiply(viewProjection, projection, view);

      gl.activeTexture(gl.TEXTURE0);
      gl.uniform1i(uniformTex, 0);

      gl.uniformMatrix4fv(uniformMvp, false, viewProjection);
      gl.uniform2f(uniformUvScale, 1, 1);
      gl.uniform2f(uniformUvOffset, 0, 0);
      gl.bindTexture(gl.TEXTURE_2D, textures.skin);
      poseBody();
      drawParts('base', ['head', 'body', 'armR', 'body', 'armL', 'body']);
      drawParts('overlay', ['head', 'body', 'armR', 'armL', 'body', 'body']);
      gl.uniformMatrix4fv(uniformMvp, false, viewProjection);

      drawAccessories();

      if ((textures.sheet || textures.cape) && counts.cape) {
        // 8 degrees at rest with a slow 2-degree breath, hinged at the top of the back. The figure
        // itself stands still — this is the only idle motion in the scene.
        var swing = 8;
        if (!document.body.classList.contains('no-motion')) {
          swing += 2.2 * Math.sin((Date.now() - startedAt) * 0.0009);
        }
        hinge(model, 0, 24, -2, swing * Math.PI / 180);
        multiply(mvp, viewProjection, model);
        gl.uniformMatrix4fv(uniformMvp, false, mvp);

        if (textures.sheet && animation.frames > 1) {
          // Walk the sheet in real time rather than one tile per drawn frame: the cloak then plays
          // at the GIF's own speed whatever the display is doing, instead of running fast on a
          // 144Hz panel and slow on a busy one.
          var index = 0;
          if (!document.body.classList.contains('no-motion')) {
            index = Math.floor((Date.now() - startedAt) / animation.delayMs) % animation.frames;
          }
          lastFrame = index;
          var t = animation.tile;
          if (t) {
            // A packed sheet of CROPPED frames (the website's store.js capeSheet): atlas UV -> tile + pad.
            // Keep this branch in BOTH copies (launcher and website): without it every animated cloak
            // shows a corner of the sheet stepping tile to tile.
            gl.uniform2f(uniformUvScale, t.scaleU, t.scaleV);
            gl.uniform2f(uniformUvOffset, (index % animation.cols) * t.w + t.padU,
              Math.floor(index / animation.cols) * t.h + t.padV);
          } else {
            var span = 1 / animation.cols;
            gl.uniform2f(uniformUvScale, span, span);
            gl.uniform2f(uniformUvOffset, (index % animation.cols) * span,
              Math.floor(index / animation.cols) * span);
          }
          gl.bindTexture(gl.TEXTURE_2D, textures.sheet);
        } else {
          gl.bindTexture(gl.TEXTURE_2D, textures.cape);
        }
        drawGroup('cape');
      }
    }

    /**
     * The accessories, rebuilt every frame (a flap, a bob, a chroma cycle all move the vertices). Model frame ->
     * this figure: both anchors pivot at the neck (y 24 here), y is up here and down there, and the figure faces
     * +z where the model's face is at -z - so (x, 24 - y, -z), a rotation, not a mirror.
     */
    // Reused vertex buffers: the accessories are re-emitted every frame, and building them as plain arrays
    // (48 pushes a quad) and copying each into a new Float32Array cost ~1/3 of the Cosmetics page's main thread.
    // Writing straight into a kept Float32Array gives the GPU the same floats.
    function vbuf() { return { a: new Float32Array(16384), n: 0 }; }
    function vput(b, x, y, z, r, g, bl, u, v) {
      if (b.n + 8 > b.a.length) { var na = new Float32Array(b.a.length * 2); na.set(b.a.subarray(0, b.n)); b.a = na; }
      var a = b.a, i = b.n;
      a[i] = x; a[i + 1] = y; a[i + 2] = z; a[i + 3] = r; a[i + 4] = g; a[i + 5] = bl; a[i + 6] = u; a[i + 7] = v;
      b.n = i + 8;
    }
    var vbPlain = vbuf(), vbTex = vbuf(), QUAD_ORDER = [0, 1, 2, 0, 2, 3];
    /* Built geometry is kept per worn item and rebuilt only when something that shapes it changed:
       the model, its fit, the skin's layers and arm width, whether its atlas pixels (the extruded walls) have arrived,
       the wing pose for a winged model, and the clock ONLY for a model that animates over time (a spinning, bobbing,
       swaying or rolling group, a flipbook page, a chroma colour). A still hat, glasses or necklace is built once; a
       breathing wing still rebuilds each frame, because its pose really moves. Each item keeps its own GL buffers so
       an unchanged one is not even re-uploaded. window.__accVerify = true rebuilds anyway and counts any float that
       differs from the kept copy in window.__accVerifyStats (the proof the cache draws the same thing). */
    function timeDependent(m) {
      if (m.__timeDep === undefined) {
        m.__timeDep = m.chroma.some(Boolean) || m.groups.some(function (g) { var a = Math.floor(g[6]); return (a >= 1 && a <= 5) || a === 7; });
      }
      return m.__timeDep;
    }
    function dropGeo(it) {
      if (it && it.geo) { gl.deleteBuffer(it.geo.bufPlain); gl.deleteBuffer(it.geo.bufTex); it.geo = null; }
    }
    function drawAccessories() {
      if (!acc.list.length || !window.SourCosmeticModel) {
        return;
      }
      var now = Date.now();
      var dtMs = acc.last ? Math.min(100, now - acc.last) : 0;
      acc.last = now;
      if (acc.playing) {
        acc.time += dtMs / 1000;
      }
      var wing = { phase: 0, air: 0, fold: 0 };
      var sparks = [];
      gl.useProgram(accProgram);
      gl.uniformMatrix4fv(accMvp, false, viewProjection);
      gl.uniform1i(accTexU, 0);
      acc.list.forEach(function (it) {
        var m = it.model;
        // arm anchors (watches, bracelets): the model is about the arm's middle on a 4-wide arm, y down from the
        // shoulder pivot (arm top at -2); onto this figure's arm, 3/4 as wide on a slim skin
        var armId = m.armFor ? m.armFor(it.fit) : m.anchor;
        var arm = armId === 'arm_l' ? 1 : armId === 'arm_r' ? -1 : 0;
        var turn = arm && armId !== m.anchor ? -1 : 1;   // a swapped wrist piece is turned half round, never mirrored
        // no second layer on this part: tuck in by its thickness (SourAccessoryLayer.tuck)
        var lay = applied.layers || [true, true, true, true];
        var tk = [1, 1, 1], tc = 0;
        if (!m.wings) {
          if (m.anchor === 'head') { if (!lay[0]) { tk = [TUCK_HEAD, TUCK_HEAD, TUCK_HEAD]; tc = -4; } }
          else if (arm) { if (!lay[armId === 'arm_l' ? 2 : 3]) tk = [TUCK_ARM, 1, TUCK_ARM]; }
          else if (!lay[1]) tk = [TUCK_BODY_X, 1, TUCK_BODY_Z];
        }
        var ax = arm ? arm * (4 + (applied.slim ? 3 : 4) / 2) : 0, sx = arm && applied.slim ? 0.75 : 1;
        var ay = arm ? (applied.slim ? 23.5 : 24) - 2 : 24;
        if (m.wings) {
          wing = window.SourCosmeticModel.pose(acc.wingState, acc.playing ? dtMs / 50 : 0, acc.mode, m);
        }
        if (m.emitters && m.emitters.length && window.SourCosmeticModel.Particles) {
          // real particles: born on the posed wing, then on their own, as the game's SourCosmeticParticles does
          if (!it.particles) it.particles = new window.SourCosmeticModel.Particles();
          var pdt = acc.playing ? dtMs / 1000 : 0;
          it.particles.tick(pdt);
          it.particles.emit(m.emitterPoints(wing.phase, wing.air, wing.fold, it.fit), pdt);
          sparks.push({ ps: it.particles, ax: ax, ay: ay });
        }
        var key = [m.joints.length ? wing.phase + '|' + wing.air + '|' + wing.fold : '', timeDependent(m) ? acc.time : '',
          it.fit ? it.fit.join(',') : '', tk.join(','), tc, ax, ay, sx, turn, m.pixels ? 1 : 0].join(';');
        var hit = !!(it.geo && it.geo.key === key), verify = hit && window.__accVerify;
        var plain = vbPlain, tex = vbTex;
        plain.n = 0; tex.n = 0;
        if (!hit || verify) m.emit(acc.time, wing.phase, wing.air, wing.fold, it.fit, function (q, c, uv, em) {
          var k = em ? 1.12 : 1;
          var order = QUAD_ORDER;
          var into = uv ? tex : plain;
          for (var i = 0; i < 6; i++) {
            var v = order[i], col = c[v];
            // A TUCKED HEAD ITEM MAY NOT SINK INTO THE HEAD.
            // The tuck shrinks a head item toward the head's centre by the missing layer's thickness, which is
            // right for its outer shell - but a part that sat just proud of the face, like a lens recessed behind
            // its rim, landed a hair BEHIND the face once a fit scale under 1 was on top (shades at 0.95: the lens
            // front came to z 3.98 against a face at 4). Anything that started outside the head stays outside it.
            var qx = q[v * 3] * tk[0], qy = tc + (q[v * 3 + 1] - tc) * tk[1], qz = q[v * 3 + 2] * tk[2];
            if (tc === -4 && tk[0] !== 1) {
              if (Math.abs(q[v * 3]) > 4 && Math.abs(qx) < 4.04) qx = (qx < 0 ? -1 : 1) * 4.04;
              if (Math.abs(q[v * 3 + 2]) > 4 && Math.abs(qz) < 4.04) qz = (qz < 0 ? -1 : 1) * 4.04;
            }
            vput(into, ax + turn * qx * sx, ay - qy, -turn * qz,
              Math.min(1, ((col >> 16) & 255) / 255 * k), Math.min(1, ((col >> 8) & 255) / 255 * k),
              Math.min(1, (col & 255) / 255 * k), uv ? uv[v * 2] : 0, uv ? uv[v * 2 + 1] : 0);
          }
        });
        if (verify) {
          var vs = window.__accVerifyStats = window.__accVerifyStats || { checked: 0, floats: 0, differ: 0 };
          if (it.geo.plain) [[plain, it.geo.plain], [tex, it.geo.tex]].forEach(function (pr) {
            var a = pr[0].a, b = pr[1];
            vs.checked++;
            if (pr[0].n !== b.length) { vs.differ += Math.abs(pr[0].n - b.length) || 1; return; }
            for (var i = 0; i < b.length; i++) { vs.floats++; if (a[i] !== b[i]) vs.differ++; }
          });
        }
        if (!hit) {
          if (!it.geo) it.geo = { bufPlain: gl.createBuffer(), bufTex: gl.createBuffer() };
          it.geo.key = key;
          it.geo.nPlain = plain.n; it.geo.nTex = tex.n;
          // a copy of the floats only while verifying (nothing else reads them back)
          it.geo.plain = window.__accVerify ? plain.a.slice(0, plain.n) : null;
          it.geo.tex = window.__accVerify ? tex.a.slice(0, tex.n) : null;
          gl.bindBuffer(gl.ARRAY_BUFFER, it.geo.bufPlain);
          gl.bufferData(gl.ARRAY_BUFFER, plain.a.subarray(0, plain.n), gl.DYNAMIC_DRAW);
          gl.bindBuffer(gl.ARRAY_BUFFER, it.geo.bufTex);
          gl.bufferData(gl.ARRAY_BUFFER, tex.a.subarray(0, tex.n), gl.DYNAMIC_DRAW);
        }
        if (m.textureUrl && !m.pixels && accPixels[m.textureUrl]) {
          var ap = accPixels[m.textureUrl];
          m.setPixels(ap.w, ap.h, ap.data);
        }
        multiply(partMvp, viewProjection, m.wings ? body.body : m.anchor === 'head' ? body.head : arm > 0 ? body.armL : arm < 0 ? body.armR : body.body);
        gl.uniformMatrix4fv(accMvp, false, partMvp);
        var tn = it.tint; gl.uniform4f(accTint, tn ? (tn >> 16 & 255) / 255 : 0, tn ? (tn >> 8 & 255) / 255 : 0, tn ? (tn & 255) / 255 : 0, tn ? 1 : 0);
        var smooth = it.type === 'necklace' || it.type === 'bracelet' || it.type === 'watch' || !!m.smooth;
        // the walls of an extruded plane still need the pixels, read by the nearest texture's loader
        var t = accTexture(m.textureUrl, m);
        if (smooth) t = accTexture(m.textureUrl, m, true);
        if (m.textureUrl && !t) return; // its picture is still loading: the untextured parts alone are a flash of plain colour
        [[it.geo.nPlain, null, it.geo.bufPlain, false], [it.geo.nTex, t, it.geo.bufTex, true]].forEach(function (pair) {
          var count = pair[0];
          if (!count || (pair[3] && !pair[1])) return;
          gl.uniform1f(accUseTex, pair[1] ? 1 : 0);
          // a smooth wing (Q=1) is cut at half alpha, unblended (SourAccessoryLayer: unsorted soft edges haloed)
          var wingCut = smooth && !!m.wings;
          gl.uniform1f(accSmooth, pair[1] && smooth ? (wingCut ? 2 : 1) : 0);
          if (pair[1] && smooth && !wingCut) {
            gl.enable(gl.BLEND);
            gl.blendFuncSeparate(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA, gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
          } else {
            gl.disable(gl.BLEND);
          }
          if (pair[1]) {
            gl.activeTexture(gl.TEXTURE0);
            gl.bindTexture(gl.TEXTURE_2D, pair[1]);
          }
          gl.bindBuffer(gl.ARRAY_BUFFER, pair[2]);
          gl.enableVertexAttribArray(accPos);
          gl.vertexAttribPointer(accPos, 3, gl.FLOAT, false, 32, 0);
          gl.enableVertexAttribArray(accCol);
          gl.vertexAttribPointer(accCol, 3, gl.FLOAT, false, 32, 12);
          gl.enableVertexAttribArray(accUv);
          gl.vertexAttribPointer(accUv, 2, gl.FLOAT, false, 32, 24);
          gl.drawArrays(gl.TRIANGLES, 0, count / 8);
        });
      });
      gl.uniformMatrix4fv(accMvp, false, viewProjection); gl.uniform4f(accTint, 0, 0, 0, 0);
      if (sparks.length) drawSparks(sparks);
      gl.disable(gl.BLEND);
      gl.disableVertexAttribArray(accCol);
      gl.disableVertexAttribArray(accUv);
      gl.useProgram(program);
    }

    /**
     * The particles as flat squares facing the camera (the game draws them the same way: pixel squares, no texture).
     * The accessory shader has no alpha, so a glowing one is ADDED onto what is behind it and fades by darkening, and
     * a plain one (snow) is opaque and fades by shrinking.
     */
    function drawSparks(sparks) {
      var sy = Math.sin(camera.yaw), cy = Math.cos(camera.yaw), sp = Math.sin(camera.pitch), cp = Math.cos(camera.pitch);
      var rx = cy, rz = -sy, ux = -sy * sp, uy = cp, uz = -cy * sp;
      var plain = [], glow = [];
      sparks.forEach(function (s) {
        s.ps.forEach(function (x, y, z, half, rgb, alpha, isGlow) {
          var h = isGlow ? half : half * Math.max(0.15, alpha), k = isGlow ? alpha : 1;
          var fx = s.ax + x, fy = s.ay - y, fz = -z;
          var r = ((rgb >> 16) & 255) / 255 * k, g = ((rgb >> 8) & 255) / 255 * k, b = (rgb & 255) / 255 * k;
          var into = isGlow ? glow : plain;
          var cs = [[-1, -1], [1, -1], [1, 1], [-1, -1], [1, 1], [-1, 1]];
          for (var i = 0; i < 6; i++) {
            var a = cs[i][0] * h, c = cs[i][1] * h;
            into.push(fx + rx * a + ux * c, fy + uy * c, fz + rz * a + uz * c, r, g, b, 0, 0);
          }
        });
      });
      gl.uniform1f(accUseTex, 0);
      gl.uniform1f(accSmooth, 0);
      [[plain, false], [glow, true]].forEach(function (pair) {
        var arr = pair[0];
        if (!arr.length) return;
        if (pair[1]) {
          gl.enable(gl.BLEND);
          gl.blendFunc(gl.ONE, gl.ONE);
          gl.depthMask(false);
        } else {
          gl.disable(gl.BLEND);
        }
        gl.bindBuffer(gl.ARRAY_BUFFER, accBuffer);
        gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(arr), gl.DYNAMIC_DRAW);
        gl.enableVertexAttribArray(accPos);
        gl.vertexAttribPointer(accPos, 3, gl.FLOAT, false, 32, 0);
        gl.enableVertexAttribArray(accCol);
        gl.vertexAttribPointer(accCol, 3, gl.FLOAT, false, 32, 12);
        gl.enableVertexAttribArray(accUv);
        gl.vertexAttribPointer(accUv, 2, gl.FLOAT, false, 32, 24);
        gl.drawArrays(gl.TRIANGLES, 0, arr.length / 8);
        gl.depthMask(true);
      });
    }

    /* Round 8: the figure is alive. Same boxes, drawn one by one, each about its own joint. */
    var body = { head: identity(), armR: identity(), armL: identity(), body: identity() }, gazeTo = [0, 0], gazeAt = [0, 0], partMvp = identity();
    function joint(out, px, py, pz, rx, ry, rz) { // T(p) * Rz * Ry * Rx * T(-p)
      var a = Math.cos(rx), b = Math.sin(rx), c = Math.cos(ry), d = Math.sin(ry), e = Math.cos(rz), f = Math.sin(rz);
      out[0] = c * e; out[1] = c * f; out[2] = -d; out[3] = 0;
      out[4] = b * d * e - a * f; out[5] = b * d * f + a * e; out[6] = b * c; out[7] = 0;
      out[8] = a * d * e + b * f; out[9] = a * d * f - b * e; out[10] = a * c; out[11] = 0;
      out[12] = px - (out[0] * px + out[4] * py + out[8] * pz); out[13] = py - (out[1] * px + out[5] * py + out[9] * pz);
      out[14] = pz - (out[2] * px + out[6] * py + out[10] * pz); out[15] = 1;
    }
    function poseBody() {
      var still = document.body.classList.contains('no-motion') || (home && home.still), t = still ? 0 : (Date.now() - startedAt) / 50;
      if (still) gazeAt = gazeTo.slice(); else { gazeAt[0] += (gazeTo[0] - gazeAt[0]) * 0.09; gazeAt[1] += (gazeTo[1] - gazeAt[1]) * 0.09; }
      joint(body.head, 0, 24, 0, gazeAt[1], gazeAt[0], 0);
      var lean = still ? 0 : 0.05 + Math.cos(t * 0.09) * 0.05, swing = Math.sin(t * 0.067) * 0.05; // the game's own idle arms
      joint(body.armR, -5, 22, 0, swing, 0, -lean); joint(body.armL, 5, 22, 0, -swing, 0, lean);
    }
    function drawParts(name, order) {
      if (!counts[name]) return;
      var all = counts[name];
      for (var i = 0; i * 36 < all; i++) {
        multiply(partMvp, viewProjection, body[order[i] || 'body']);
        gl.uniformMatrix4fv(uniformMvp, false, partMvp);
        drawGroup(name, i * 36, 36);
      }
    }
    function drawGroup(name, from, many) {
      if (!counts[name]) {
        return;
      }
      gl.bindBuffer(gl.ARRAY_BUFFER, buffers[name]);
      var stride = 6 * 4;
      gl.enableVertexAttribArray(attrPos);
      gl.vertexAttribPointer(attrPos, 3, gl.FLOAT, false, stride, 0);
      gl.enableVertexAttribArray(attrUv);
      gl.vertexAttribPointer(attrUv, 2, gl.FLOAT, false, stride, 3 * 4);
      gl.enableVertexAttribArray(attrShade);
      gl.vertexAttribPointer(attrShade, 1, gl.FLOAT, false, stride, 5 * 4);
      gl.drawArrays(gl.TRIANGLES, from || 0, many || counts[name]);
    }

    function tick() {
      if (!running) {
        return;
      }
      draw();
      frame = whenAwake(tick);
    }

    function start() {
      if (running || dead) {
        return;
      }
      running = true;
      forget(tick);
      // A still model needs one frame, not sixty a second. Only the cape earns the loop — its sway,
      // or its animation if the cloak is a GIF — so a no-motion page, or a figure with no cape at
      // all, draws once and stops.
      if ((document.body.classList.contains('no-motion') && !acc.list.length) || (home && home.still)) {
        running = false;
        nudge();
        return;
      }
      frame = window.requestAnimationFrame(tick);
    }

    function stop() {
      running = false;
      forget(tick);
      window.cancelAnimationFrame(frame);
    }

    /** Redraw now, whether or not the loop is running — every interaction ends here. */
    function nudge() {
      if (home && home.still) return; // the card pictures: drawn once, by frame(), when everything is on
      if (!running) {
        draw();
      }
    }

    /* —— input. Pointer events, never HTML5 drag; see the file header. —— */
    var drag = null;
    canvas.addEventListener('pointerdown', function (event) {
      if (event.button !== 0) {
        return;
      }
      drag = { x: event.clientX, y: event.clientY, yaw: camera.yaw, pitch: camera.pitch };
      try {
        canvas.setPointerCapture(event.pointerId);
      } catch (ignored) {
        // A pointer id the browser does not consider active — a synthesised event from the
        // automation hook, chiefly. The drag still works off the move handler; only the
        // out-of-canvas half of it is lost, and refusing to start would be worse.
      }
      container.classList.add('turning');
    });
    // Move and release listen on WINDOW, the same reason the cloak stage's drag does: a turn that
    // ends with the cursor off the panel — which is most of them, the panel being 300px wide —
    // would otherwise never see its release and the model would stay glued to the pointer.
    function onMove(event) {
      if (!drag) {
        return;
      }
      // BOTH signs are negative because the gesture is grabbing the FIGURE, not flying the camera
      // around it. Drag right and the model turns right, following the pointer. Moving the camera
      // in the direction of the drag — which is what the arithmetic does if you write it the
      // obvious way — sends the model the opposite way and reads as inverted controls.
      camera.yaw = drag.yaw - (event.clientX - drag.x) * 0.011;
      camera.pitch = Math.max(-PITCH_LIMIT,
        Math.min(PITCH_LIMIT, drag.pitch + (event.clientY - drag.y) * 0.008));
      nudge();
    }
    window.addEventListener('pointermove', onMove);
    function endDrag(event) {
      if (!drag) {
        return;
      }
      drag = null;
      container.classList.remove('turning');
      try {
        canvas.releasePointerCapture(event.pointerId);
      } catch (ignored) {
        // Already released if the pointer left the window; nothing to undo.
      }
    }
    window.addEventListener('pointerup', endDrag);
    window.addEventListener('pointercancel', endDrag);

    canvas.addEventListener('wheel', function (event) {
      event.preventDefault();
      // Zoom toward the pointer (vertically): the height under the cursor stays under the cursor, so scrolling in
      // over the head ends on the head. Zooming only toward the body's middle meant close up you could
      // never reach a hat. Half-height of the view at distance d is
      // d*tan(15deg) (30 degree fovY); the aim is held to the figure's own height.
      var before = camera.distance;
      camera.distance = Math.max(camera.minDistance,
        Math.min(MAX_DISTANCE, camera.distance * (event.deltaY > 0 ? 1.09 : 0.92)));
      var box = canvas.getBoundingClientRect();
      if (box.height > 0 && camera.distance !== before) {
        var off = 0.5 - (event.clientY - box.top) / box.height, half = Math.tan(15 * Math.PI / 180) * 2 * Math.cos(camera.pitch);
        var under = camera.targetY + off * before * half;
        camera.targetY = Math.max(AIM_MIN_Y, Math.min(AIM_MAX_Y, under - off * camera.distance * half));
      }
      nudge();
    }, { passive: false });

    canvas.addEventListener('dblclick', function () {
      camera.yaw = start0.yaw;
      camera.pitch = start0.pitch;
      camera.distance = start0.distance;
      camera.targetY = (home && home.targetY) || VIEW_TARGET_Y;
      camera.targetX = 0;
      nudge();
    });

    var sizer = null;
    if (window.ResizeObserver) {
      sizer = new window.ResizeObserver(function () { sizeStale = true; nudge(); });
      sizer.observe(container);
    } else {
      window.addEventListener('resize', nudge);
    }

    /**
     * Take a new model: skin, arm width, cape.
     *
     * Textures load asynchronously, so the mesh is uploaded up front and each image swaps itself in
     * when it arrives — a cape that decodes a frame later must not hold the figure off screen.
     */
    function setModel(payload) {
      var data = payload || {};
      note.textContent = data.reason || '';
      note.classList.toggle('on', !!data.reason);

      /* A live slider drag pushes a model every 90ms, and only the CAPE changes in it. Decoding and
         re-uploading an unchanged skin at that rate — and rebuilding all 216 vertices with it — is
         the difference between a drag that tracks and one that stutters. The data URI is its own
         identity: same string, same pixels. */
      if (data.skin && data.skin === applied.skin && textures.skin
          && !!data.slim === applied.slim) {
        applyCape(data);
        return;
      }
      applied.skin = data.skin || null;
      applied.slim = !!data.slim;

      loadImage(data.skin, function (image) {
        if (!image) {
          setTexture('skin', null);
          counts.base = 0;
          counts.overlay = 0;
          if (!note.textContent) {
            note.textContent = 'No skin to show yet.';
            note.classList.add('on');
          }
          nudge();
          return;
        }
        var legacy = image.naturalHeight <= 32;
        // as the game reads it: an all-opaque outer layer is not drawn (see cleanSkin)
        applied.layers = skinLayers(image);
        var skinPixels = cleanSkin(image);
        var figure = buildFigure(!!data.slim, legacy);
        upload('base', figure.base);
        upload('overlay', figure.overlay);
        setTexture('skin', skinPixels);
        nudge();
        start();
      });

      applyCape(data);
    }

    function applyCape(data) {
      applyCapeSheet(data);
      if (data.cape && data.cape === applied.cape && textures.cape) {
        return;
      }
      applied.cape = data.cape || null;
      loadImage(data.cape, function (image) {
        if (applied.cape !== (data.cape || null)) return;   // another one was asked for while this decoded
        applied.capeOn = applied.cape;
        if (!image) {
          setTexture('cape', null);
          if (!textures.sheet) {
            counts.cape = 0;
          }
          nudge();
          return;
        }
        upload('cape', capeVertices);
        setTexture('cape', image);
        nudge();
        start();
      });
    }

    /**
     * The animated half of a GIF cloak.
     *
     * A live slider drag deliberately arrives WITHOUT a sheet — rebuilding sixteen atlases ten times
     * a second is not affordable — so an absent sheet must not drop the one already loaded, or the
     * cloak would stop animating for good the first time you touched a slider. It is cleared only
     * when the cape itself goes away.
     */
    function applyCapeSheet(data) {
      if (!data.capeSheet) {
        if (!data.cape || data.capeSheet === null) {   // null: another cloak, one that does not move
          setTexture('sheet', null);
          applied.sheet = null;
          animation.frames = 0;
        }
        return;
      }
      animation.cols = data.capeCols || 1;
      animation.tile = data.capeTile || null;
      animation.frames = data.capeFrames || 0;
      animation.delayMs = Math.max(20, data.capeDelayMs || 100);
      if (data.capeSheet === applied.sheet && textures.sheet) {
        return;
      }
      applied.sheet = data.capeSheet;
      loadImage(data.capeSheet, function (image) {
        if (!image) {
          setTexture('sheet', null);
          animation.frames = 0;
          nudge();
          return;
        }
        upload('cape', capeVertices);
        setTexture('sheet', image);
        nudge();
        start();
      });
    }

    /**
     * One full turn, eased out, ending exactly where it began: the Skin tab's "it is on" flourish.
     *
     * Its own short rAF chain rather than the main loop, which only runs for a cape. A drag ends
     * it at once - the figure is in the player's hand then, and a turn fighting the pointer reads as a bug.
     * Under `no-motion` it does nothing at all.
     */
    var turning = 0;
    function spin(ms) {
      window.cancelAnimationFrame(turning);
      if (document.body.classList.contains('no-motion') || !textures.skin || drag) {
        return;
      }
      var from = camera.yaw;
      var began = 0;
      var length = ms || 900;
      turning = window.requestAnimationFrame(function step(now) {
        if (!began) {
          began = now;
        }
        if (drag) {
          return;
        }
        var k = Math.min(1, (now - began) / length);
        var eased = 1 - Math.pow(1 - k, 3);
        camera.yaw = k < 1 ? from + eased * Math.PI * 2 : from;
        nudge();
        if (k < 1) {
          turning = window.requestAnimationFrame(step);
        }
      });
    }

    /**
     * Wear store accessories: [{model: <model string>, type, fit: [scale, x, y, z] | null}]. Parsed here once per
     * call, so a fit slider drag only re-sends the fit.
     */
    function setAccessories(list) {
      var cache = {}, geos = {};
      acc.list.forEach(function (it) { cache[it.text] = it.model; if (it.geo) geos[it.type + '|' + it.text] = it; });
      acc.list = (list || []).filter(function (it) { return it && it.model; }).map(function (it) {
        var model = cache[it.model] || (window.SourCosmeticModel ? window.SourCosmeticModel.parse(it.model) : null);
        // the page calls this on every render: an item still worn keeps its built geometry (its key decides reuse)
        var was = geos[it.type + '|' + it.model], geo = null;
        if (was) { geo = was.geo; delete geos[it.type + '|' + it.model]; }
        return { text: it.model, model: model, type: it.type, fit: it.fit || null, tint: it.tint || 0, geo: geo };
      }).filter(function (it) { return !!it.model; });
      Object.keys(geos).forEach(function (k) { dropGeo(geos[k]); });
      acc.last = 0;
      nudge();
      if (acc.list.length && acc.playing) {
        stop();
        start();
      }
    }

    function setPlaying(on) {
      acc.playing = !!on;
      acc.last = 0;
      if (acc.playing) {
        stop();
        start();
      } else {
        nudge();
      }
    }

    /* 'idle' (standing breath), 'fly' (full flap), 'fold' (crouched) - the game's three wing poses. */
    function setWingMode(mode) {
      acc.mode = mode === 'fly' || mode === 'fold' ? mode : 'idle';
      nudge();
    }

    /**
     * Give the GL context back. The GPU process holds every context's buffers and textures for
     * as long as the context lives, and a page that only hides its viewer keeps all of it: five viewers held
     * ~350 MB after one visit to Cosmetics. After this the object is inert; the caller makes a new one.
     */
    function destroy() {
      if (dead) {
        return;
      }
      stop();
      window.cancelAnimationFrame(turning);
      dead = true;
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', endDrag);
      window.removeEventListener('pointercancel', endDrag);
      if (sizer) {
        sizer.disconnect();
      } else {
        window.removeEventListener('resize', nudge);
      }
      try {
        Object.keys(textures).forEach(function (k) { if (textures[k]) gl.deleteTexture(textures[k]); textures[k] = null; });
        [accTextures, accSmoothTextures].forEach(function (set) {
          Object.keys(set).forEach(function (k) { if (set[k]) gl.deleteTexture(set[k]); });
        });
        Object.keys(buffers).forEach(function (k) { gl.deleteBuffer(buffers[k]); });
        gl.deleteBuffer(accBuffer);
        gl.deleteProgram(program);
        gl.deleteProgram(accProgram);
        var lose = gl.getExtension('WEBGL_lose_context');
        if (lose) {
          lose.loseContext();
        }
      } catch (ignored) {
        // a context already lost: nothing left to free
      }
      accTextures = {};
      accSmoothTextures = {};
      accPixels = {};
      acc.list = [];
      canvas.width = 1;
      canvas.height = 1;
      canvas.remove();
      note.remove();
      hint.remove();
      container.classList.remove('sv-stage', 'turning');
    }

    return {
      supported: true,
      destroy: destroy,
      setAccessories: setAccessories,
      setPlaying: setPlaying,
      isPlaying: function () { return acc.playing; },
      setWingMode: setWingMode,
      /* True once every worn accessory's atlas (and its smooth copy, for jewellery and Q=1 wings) is on the GPU: a
         still taken before then draws the model without its texture (v2 Cosmetics cards, live.js CR). Asking also
         starts any load not yet begun. */
      accReady: function () {
        return acc.list.every(function (it) {
          var m = it.model, url = m.textureUrl;
          if (!url) return true;
          var smooth = it.type === 'necklace' || it.type === 'bracelet' || it.type === 'watch' || !!m.smooth;
          return !!accTexture(url, m) && (!smooth || !!accTexture(url, m, true));
        });
      },
      /* Turn the camera to face the figure from `yaw` (0 = the face), keeping pitch and distance. */
      look: function (yaw) { window.cancelAnimationFrame(turning); camera.yaw = yaw; camera.pitch = DEFAULT_PITCH; nudge(); },
      /* Frame a still (the lab's shot page): any of yaw, pitch, distance, targetY; then draws once. */
      frame: function (o) { window.cancelAnimationFrame(turning); ['yaw', 'pitch', 'distance', 'targetY', 'targetX'].forEach(function (k) { if (o && o[k] != null) camera[k] = o[k]; }); draw(); },
      /* The live camera, read (never written) by the Cosmetics locker to draw its slot-to-body leader lines. */
      camera: function () { return camera; },
      /* The WebGL canvas (preserveDrawingBuffer), so the locker can stop a leader line at the figure's silhouette. */
      canvas: function () { return canvas; },
      setModel: setModel,
      capeReady: function () { return (applied.capeOn || null) === (applied.cape || null); },
      start: start,
      stop: stop,
      spin: spin,
      /* Where the head looks: yaw and pitch in radians, eased. */
      gaze: function (y, p) { gazeTo = [y, p]; },
      /* Read back by the automation hook. A still shows a silhouette; this shows whether the model
         is actually there and where its texture landed. */
      probe: function () {
        draw();
        var pixels = new Uint8Array(4);
        gl.readPixels(Math.floor(canvas.width / 2), Math.floor(canvas.height / 2),
          1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
        return {
          size: canvas.width + 'x' + canvas.height,
          base: counts.base, overlay: counts.overlay, cape: counts.cape,
          skin: !!textures.skin, capeTex: !!textures.cape,
          sheet: !!textures.sheet, frames: animation.frames, cols: animation.cols,
          delayMs: animation.delayMs, frame: lastFrame,
          centre: pixels[0] + ',' + pixels[1] + ',' + pixels[2] + ',' + pixels[3],
          yaw: camera.yaw.toFixed(3), distance: camera.distance.toFixed(1),
          accessories: acc.list.length, playing: acc.playing, accTime: acc.time.toFixed(2)
        };
      }
    };
  }

  window.SourSkinView = { create: create, cleanSkin: cleanSkin, whenAwake: whenAwake };
})();
