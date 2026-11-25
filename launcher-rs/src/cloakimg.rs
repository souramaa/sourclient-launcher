#![allow(dead_code)]

//! The cloak pictures: the editor's framing, the vanilla cape atlas, and the drawing they are made of.
//!
//! **Why the drawing reproduces Java2D bit for bit.** These pictures are what the wearer's game reads and what
//! other players download, and earlier launcher versions made them with Java2D. A cape that comes out a shade
//! different after an update is a cape somebody notices. So `draw_image` is not "a bilinear resize": it is
//! Java2D's software loops - the pixel-centre mapping in 32.32 fixed point, the 8-bit blend fractions and their
//! rounding (`TransformHelper.c` BilinearInterp), premultiplied samples, and the 8-bit multiply / divide tables
//! the SrcOver blit uses (`AlphaMath.c`). `parity_cloak` compares against reference pictures pixel for pixel.

use crate::exports::Image;

/// A picture as `BufferedImage.TYPE_INT_ARGB` holds it: one `0xAARRGGBB` per pixel, not premultiplied.
#[derive(Clone, Debug, PartialEq)]
pub struct Pic {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
}

impl Pic {
    pub fn new(w: i32, h: i32) -> Pic {
        Pic { w, h, px: vec![0; (w.max(0) * h.max(0)) as usize] }
    }

    pub fn from_image(img: &Image) -> Pic {
        let px = img.rgba.chunks_exact(4).map(|p| (p[3] as u32) << 24 | (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32).collect();
        Pic { w: img.w as i32, h: img.h as i32, px }
    }

    /// RGBA bytes, for the PNG encoder.
    pub fn rgba(&self) -> Vec<u8> {
        self.px.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8, (p >> 24) as u8]).collect()
    }

    pub fn png(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let mut enc = png::Encoder::new(&mut out, self.w as u32, self.h as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        if let Ok(mut writer) = enc.write_header() {
            let _ = writer.write_image_data(&self.rgba());
        }
        out
    }

    pub fn get(&self, x: i32, y: i32) -> u32 {
        self.px[(y * self.w + x) as usize]
    }

    fn set(&mut self, x: i32, y: i32, v: u32) {
        self.px[(y * self.w + x) as usize] = v;
    }

    pub fn fill(&mut self, argb: u32) {
        self.px.fill(argb);
    }

    /// `getSubimage` (a copy; nothing here writes through one).
    pub fn sub(&self, x: i32, y: i32, w: i32, h: i32) -> Pic {
        let mut out = Pic::new(w, h);
        for row in 0..h {
            let from = ((y + row) * self.w + x) as usize;
            out.px[(row * w) as usize..((row + 1) * w) as usize].copy_from_slice(&self.px[from..from + w as usize]);
        }
        out
    }
}

// ---- Java2D's arithmetic --------------------------------------------------------------------------

/// `mul8table[a][b]`: a*b/255, rounded the way AlphaMath.c's 8.24 loop rounds it.
fn mul8(a: u32, b: u32) -> u32 {
    if a == 0 || b == 0 {
        return 0;
    }
    (0x10101u32.wrapping_mul(a).wrapping_mul(b).wrapping_add(1 << 23)) >> 24
}

/// `div8table[a][b]`: b*255/a, saturating.
fn div8(a: u32, b: u32) -> u32 {
    if a == 0 {
        return 0;
    }
    if b >= a {
        return 255;
    }
    let inc = (0xff00_0000u32 + a / 2) / a;
    ((1u32 << 23).wrapping_add(inc.wrapping_mul(b))) >> 24
}

fn premultiply(p: u32) -> u32 {
    let a = p >> 24;
    match a {
        0 => 0,
        255 => p,
        _ => a << 24 | mul8(a, (p >> 16) & 255) << 16 | mul8(a, (p >> 8) & 255) << 8 | mul8(a, p & 255),
    }
}

/// SrcOver of one sample onto an INT_ARGB pixel. `pre`: the sample's colours are already premultiplied
/// (what the bilinear loop produces); otherwise it is a plain ARGB pixel (the nearest loops).
fn over(dst: u32, src: u32, pre: bool) -> u32 {
    let sa = src >> 24;
    if sa == 0 {
        return dst;
    }
    if sa == 255 {
        return src;
    }
    let chan = |shift: u32| {
        let c = (src >> shift) & 255;
        if pre { c } else { mul8(sa, c) }
    };
    let da = mul8(255 - sa, dst >> 24);
    let ra = sa + da;
    let mix = |shift: u32| {
        let v = chan(shift) + mul8(da, (dst >> shift) & 255);
        if ra != 0 && ra < 255 { div8(ra, v) } else { v }
    };
    ra << 24 | mix(16).min(255) << 16 | mix(8).min(255) << 8 | mix(0).min(255)
}

/// `(jlong)(d * 2^32)`.
fn fixed(d: f64) -> i64 {
    (d * 4_294_967_296.0) as i64
}

/// `Graphics2D.drawImage(img, dx1, dy1, dx2, dy2, sx1, sy1, sx2, sy2, null)` with SrcOver onto an INT_ARGB
/// picture, `bilinear` or nearest. A flipped rectangle flips; the part of the source rectangle outside the
/// source is not drawn (what is under it stays), and at the source's edge the neighbour is the edge itself.
pub fn draw_image(dst: &mut Pic, src: &Pic, d: (i32, i32, i32, i32), s: (i32, i32, i32, i32), bilinear: bool) {
    let (dx1, dy1, dx2, dy2) = d;
    let (sx1, sy1, sx2, sy2) = s;
    if dx1 == dx2 || dy1 == dy2 || sx1 == sx2 || sy1 == sy2 {
        return;
    }
    // One axis: where the destination run starts, how long it is, the source value at its first pixel
    // centre and the step per pixel (negative when exactly one of the two rectangles is flipped).
    // `c0` is the first destination pixel actually drawn (the fixed-point walk starts at the CLIPPED
    // origin, so a rectangle hanging off the top-left does not carry rounding in from outside).
    let axis = |d1: i32, d2: i32, s1: i32, s2: i32| {
        let (d0, dn) = (d1.min(d2), (d2 - d1).abs());
        let (s0, sn) = (s1.min(s2), (s2 - s1).abs());
        let c0 = d0.max(0);
        let flip = (d2 < d1) != (s2 < s1);
        // The inverse of the forward transform, as Java2D's AffineTransform.createInverse computes it:
        // scale 1/m00 and translate -m02/m00, with m00 = dn/sn and m02 = d0.
        let m00 = dn as f64 / sn as f64;
        let step = 1.0 / m00;
        let rel = (c0 as f64 + 0.5) * step + (-(d0 as f64) / m00);
        let (first, step) = if flip { (fixed(sn as f64 - rel), fixed(-step)) } else { (fixed(rel), fixed(step)) };
        (d0, dn, c0, s0, sn, first + ((s0 as i64) << 32), step)
    };
    let (dx0, dw, cx0, sx0, sw, x_first, x_step) = axis(dx1, dx2, sx1, sx2);
    let (dy0, dh, cy0, sy0, sh, y_first, y_step) = axis(dy1, dy2, sy1, sy2);
    // The source rectangle, kept inside the source.
    let (bx1, bx2) = (sx0.max(0), (sx0 + sw).min(src.w));
    let (by1, by2) = (sy0.max(0), (sy0 + sh).min(src.h));
    if bx1 >= bx2 || by1 >= by2 {
        return;
    }
    let (cw, ch) = (bx2 - bx1, by2 - by1);
    const HALF: i64 = 0x8000_0000;
    for dy in dy0.max(0)..(dy0 + dh).min(dst.h) {
        let yl = y_first + (dy - cy0) as i64 * y_step;
        let yw = (yl >> 32) as i32;
        if yw < by1 || yw >= by2 {
            continue;
        }
        for dx in dx0.max(0)..(dx0 + dw).min(dst.w) {
            let xl = x_first + (dx - cx0) as i64 * x_step;
            let xw = (xl >> 32) as i32;
            if xw < bx1 || xw >= bx2 {
                continue;
            }
            let at = (dy * dst.w + dx) as usize;
            if !bilinear {
                dst.px[at] = over(dst.px[at], src.get(xw, yw), false);
                continue;
            }
            // BilinearInterp: back half a pixel, the four neighbours (clamped to the rectangle), 8-bit fractions.
            let tap = |l: i64, base: i32, size: i32| {
                let l = l - HALF;
                let mut whole = (l >> 32) as i32 - base;
                let frac = ((l as u64 & 0xFFFF_FFFF) >> 24) as i32;
                let mut delta = i32::from(whole + 1 < size);
                if whole < 0 {
                    whole = 0;
                    delta = 0;
                    // The fraction is kept; both taps are the same pixel, so it does not matter.
                }
                (whole + base, delta, frac)
            };
            let (x, xd, xf) = tap(xl, bx1, cw);
            let (y, yd, yf) = tap(yl, by1, ch);
            let p = [premultiply(src.get(x, y)), premultiply(src.get(x + xd, y)), premultiply(src.get(x, y + yd)), premultiply(src.get(x + xd, y + yd))];
            let mut out = 0u32;
            for shift in [24u32, 16, 8, 0] {
                let c = |i: usize| ((p[i] >> shift) & 255) as i32;
                let top = (c(0) << 8) + (c(1) - c(0)) * xf;
                let bottom = (c(2) << 8) + (c(3) - c(2)) * xf;
                let v = ((top << 8) + (bottom - top) * yf + (1 << 15)) >> 16;
                out |= (v as u32 & 255) << shift;
            }
            dst.px[at] = over(dst.px[at], out, true);
        }
    }
}

/// `drawImage(img, x, y, w, h, null)`: the whole picture into a rectangle.
fn draw_whole(dst: &mut Pic, src: &Pic, x: i32, y: i32, w: i32, h: i32, bilinear: bool) {
    draw_image(dst, src, (x, y, x + w, y + h), (0, 0, src.w, src.h), bilinear);
}

// ---- the editor's framing -------------------------------------------------------------------------

/// The cloak editor's window, and the cape's own shape: 10 wide by 16 tall.
pub const STAGE_W: i32 = 250;
pub const STAGE_H: i32 = 400;
/// The face plus its two side walls: 12 by 16.
pub const WALL_STAGE_W: i32 = STAGE_W * 12 / 10;

/// The art's average colour (0xRRGGBB), sampled on a 64-step grid; a transparent pixel is not a colour.
pub fn average_colour(art: &Pic) -> u32 {
    let (step_x, step_y) = ((art.w / 64).max(1), (art.h / 64).max(1));
    let (mut r, mut g, mut b, mut n) = (0u64, 0u64, 0u64, 0u64);
    let mut y = 0;
    while y < art.h {
        let mut x = 0;
        while x < art.w {
            let p = art.get(x, y);
            if p >> 24 >= 128 {
                r += ((p >> 16) & 255) as u64;
                g += ((p >> 8) & 255) as u64;
                b += (p & 255) as u64;
                n += 1;
            }
            x += step_x;
        }
        y += step_y;
    }
    if n == 0 { 0 } else { ((r / n) << 16 | (g / n) << 8 | (b / n)) as u32 }
}

/// Frame a cloak picture the way the editor frames it: cover-fit to 10:16, then the stored zoom and offset,
/// over `matte` where the art no longer covers. `stage_w` = [`STAGE_W`] for the face, [`WALL_STAGE_W`] for
/// the face with its walls (the scale stays the 10:16 cover either way: the window just grows sideways).
pub fn frame_for_cape(art: &Pic, zoom_percent: i32, offset_x: i32, offset_y: i32, matte_rgb: u32, stage_w: i32) -> Pic {
    let scale = (zoom_percent as f64 / 100.0).max(0.01);
    let cover = (STAGE_W as f64 / art.w as f64).max(STAGE_H as f64 / art.h as f64);
    let per_stage_pixel = 1.0 / (scale * cover);
    let src_x = art.w as f64 / 2.0 + (-(stage_w as f64) / 2.0 - offset_x as f64) * per_stage_pixel;
    let src_y = art.h as f64 / 2.0 + (-(STAGE_H as f64) / 2.0 - offset_y as f64) * per_stage_pixel;
    let (src_w, src_h) = (stage_w as f64 * per_stage_pixel, STAGE_H as f64 * per_stage_pixel);
    let round = |v: f64| crate::jjson::java_round(v) as i32;
    let mut out = Pic::new(stage_w, STAGE_H);
    out.fill(0xFF00_0000 | (matte_rgb & 0xFF_FFFF));
    draw_image(&mut out, art, (0, 0, stage_w, STAGE_H), (round(src_x), round(src_y), round(src_x + src_w), round(src_y + src_h)), true);
    out
}

// ---- the cape atlas -------------------------------------------------------------------------------

/// Lay a cloak picture out as a vanilla 64x32 cape atlas at `scale`x (1..=16): the 10x16 face, the picture
/// continued round the 1-wide walls, top and hem, and mirrored onto the inner face.
pub fn cape_atlas(src: &Pic, scale: i32) -> Pic {
    let s = scale.clamp(1, 16);
    // A 64x32 source is ALREADY an atlas: only enlarged, with nearest so its texels stay crisp.
    if src.w == 64 && src.h == 32 {
        return upscale_nearest(src, s);
    }
    // A source that is already the 12:16 walled frame is resized, never re-covered (that could only crop it).
    let wide = if src.w * 16 == src.h * 12 { resize_bilinear(src, 12 * s, 16 * s) } else { cover_into(src, 12 * s, 16 * s) };
    let front = wide.sub(s, 0, 10 * s, 16 * s);
    let mut atlas = Pic::new(64 * s, 32 * s);
    draw_image(&mut atlas, &front, (s, s, s + front.w, s + front.h), (0, 0, front.w, front.h), false);
    wrap_edges(&mut atlas, src, &wide, &front, s);
    // The inner face: destination x runs 22s -> 12s while the source runs left to right - the flip.
    draw_image(&mut atlas, &front, (22 * s, s, 12 * s, 17 * s), (0, 0, front.w, front.h), false);
    patch_hem_gaps(&mut atlas, s);
    atlas
}

/// The side walls (columns 0 and 11 of the 12-wide crop), then the top and the hem: the source just outside
/// the crop where there is any, else the face's own outermost row.
fn wrap_edges(atlas: &mut Pic, src: &Pic, wide: &Pic, front: &Pic, s: i32) {
    draw_image(atlas, wide, (0, s, s, 17 * s), (0, 0, s, 16 * s), false);
    draw_image(atlas, wide, (11 * s, s, 12 * s, 17 * s), (11 * s, 0, 12 * s, 16 * s), false);

    let (src_w, src_h) = (src.w.max(1), src.h.max(1));
    let target = 12.0f64 / 16.0;
    let (mut crop_w, mut crop_h) = (src_w, src_h);
    let ratio = src_w as f64 / src_h as f64;
    let round = |v: f64| crate::jjson::java_round(v) as i32;
    if ratio > target {
        crop_w = round(src_h as f64 * target).max(1);
    } else if ratio < target {
        crop_h = round(src_w as f64 / target).max(1);
    }
    let (src_x, src_y) = (((src_w - crop_w) / 2).max(0), ((src_h - crop_h) / 2).max(0));
    let strip_h = (crop_h / 16).max(1);
    // Math.round(float): the middle ten twelfths of the crop, which is where the face was cut from.
    let round_f = |v: f32| (v as f64 + 0.5).floor() as i32;
    let face_x = src_x + round_f(crop_w as f32 / 12.0f32);
    let face_w = round_f(crop_w as f32 * 10.0f32 / 12.0f32).max(1);

    let top = strip_h.min(src_y);
    if top > 0 {
        draw_image(atlas, src, (s, 0, 11 * s, s), (face_x, src_y - top, face_x + face_w, src_y), false);
    } else {
        draw_image(atlas, front, (s, 0, 11 * s, s), (0, 0, 10 * s, s), false);
    }
    let bottom = strip_h.min(src_h - (src_y + crop_h));
    if bottom > 0 {
        draw_image(atlas, src, (s, 17 * s, 11 * s, 18 * s), (face_x, src_y + crop_h, face_x + face_w, src_y + crop_h + bottom), false);
    } else {
        draw_image(atlas, front, (s, 17 * s, 11 * s, 18 * s), (0, 15 * s, 10 * s, 16 * s), false);
    }
}

/// Fill any still-transparent hem texel from the row above the hem.
fn patch_hem_gaps(atlas: &mut Pic, s: i32) {
    let (hem_top, above) = (17 * s, 17 * s - 1);
    if above < 0 || hem_top >= atlas.h {
        return;
    }
    for y in hem_top..atlas.h.min(18 * s) {
        for x in 0..atlas.w.min(22 * s) {
            if atlas.get(x, y) >> 24 == 0 {
                let v = atlas.get(x, above);
                atlas.set(x, y, v);
            }
        }
    }
}

pub fn upscale_nearest(src: &Pic, factor: i32) -> Pic {
    if factor <= 1 {
        return src.clone();
    }
    let mut out = Pic::new(src.w * factor, src.h * factor);
    let (w, h) = (out.w, out.h);
    draw_whole(&mut out, src, 0, 0, w, h, false);
    out
}

/// A plain resize with no crop, for a source whose aspect already matches.
pub fn resize_bilinear(src: &Pic, w: i32, h: i32) -> Pic {
    let mut out = Pic::new(w, h);
    draw_whole(&mut out, src, 0, 0, w, h, true);
    out
}

/// Scale-to-fill and centre-crop into `w` x `h`.
pub fn cover_into(src: &Pic, w: i32, h: i32) -> Pic {
    let mut out = Pic::new(w, h);
    let scale = (w as f64 / src.w as f64).max(h as f64 / src.h as f64);
    let (dw, dh) = ((src.w as f64 * scale).ceil() as i32, (src.h as f64 * scale).ceil() as i32);
    draw_whole(&mut out, src, (w - dw) / 2, (h - dh) / 2, dw, dh, true);
    out
}

// ---- reading a cloak source ---------------------------------------------------------------------------

/// The longest side a cloak source is kept at: a 2:1 cape atlas tops out at 1024x512, so nothing past this
/// is ever shown, and a phone photo four times this size is 190 MB decoded.
pub const MAX_SIDE: i32 = 2048;

/// `ExifOrientation.readBounded`: decoded, then (past twice the cap) every `step`th pixel, then halved while
/// it is still twice the cap, then one bilinear step down to the cap.
pub fn read_bounded(bytes: &[u8], max_side: i32) -> Option<Pic> {
    let mut pic = Pic::from_image(&crate::exports::decode_like_imageio(bytes)?);
    let longest = pic.w.max(pic.h);
    let mut step = 1;
    while longest / step > max_side * 2 {
        step *= 2;
    }
    if step > 1 {
        let (w, h) = ((pic.w + step - 1) / step, (pic.h + step - 1) / step);
        let mut small = Pic::new(w, h);
        for y in 0..h {
            for x in 0..w {
                small.set(x, y, pic.get(x * step, y * step));
            }
        }
        pic = small;
    }
    if pic.w.max(pic.h) <= max_side {
        return Some(pic);
    }
    while pic.w.max(pic.h) >= max_side * 2 {
        pic = resize_bilinear(&pic, (pic.w / 2).max(1), (pic.h / 2).max(1));
    }
    let f = max_side as f64 / pic.w.max(pic.h) as f64;
    let round = |v: f64| (crate::jjson::java_round(v) as i32).max(1);
    Some(resize_bilinear(&pic, round(pic.w as f64 * f), round(pic.h as f64 * f)))
}

/// A cloak source the right way up: a phone photo carries its rotation in EXIF, and everything built from
/// the picture must agree with the crop box beside it (a browser image, which honours the tag).
pub fn read_upright(bytes: &[u8]) -> Option<Pic> {
    Some(upright(read_bounded(bytes, MAX_SIDE)?, exif_orientation(bytes)))
}

/// The EXIF orientation (1..=8) of a JPEG; 1 for anything else or anything unreadable.
pub fn exif_orientation(d: &[u8]) -> u32 {
    if d.len() < 4 || d[0] != 0xFF || d[1] != 0xD8 {
        return 1;
    }
    let u16_at = |at: usize, little: bool| -> Option<u32> {
        let (a, b) = (*d.get(at)? as u32, *d.get(at + 1)? as u32);
        Some(if little { b << 8 | a } else { a << 8 | b })
    };
    let mut p = 2;
    while p + 4 <= d.len() {
        if d[p] != 0xFF {
            return 1;
        }
        let marker = d[p + 1];
        if marker == 0xFF {
            p += 1;
            continue;
        }
        if marker == 0xD8 || marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            p += 2;
            continue;
        }
        if marker == 0xDA || marker == 0xD9 {
            return 1;
        }
        let len = (d[p + 2] as usize) << 8 | d[p + 3] as usize;
        let end = p + 2 + len;
        if len < 2 || end > d.len() {
            return 1;
        }
        if marker == 0xE1 && len >= 16 && d[p + 4..p + 10] == *b"Exif\0\0" {
            let tiff = p + 10;
            let little = d[tiff..tiff + 2] == *b"II";
            if !little && d[tiff..tiff + 2] != *b"MM" {
                return 1;
            }
            let read = || -> Option<u32> {
                let o = [*d.get(tiff + 4)?, *d.get(tiff + 5)?, *d.get(tiff + 6)?, *d.get(tiff + 7)?];
                let ifd = tiff + if little { u32::from_le_bytes(o) } else { u32::from_be_bytes(o) } as usize;
                if ifd + 2 > end {
                    return None;
                }
                for i in 0..u16_at(ifd, little)? as usize {
                    let entry = ifd + 2 + i * 12;
                    if entry + 12 > end {
                        return None;
                    }
                    if u16_at(entry, little)? == 0x0112 {
                        return u16_at(entry + 8, little).filter(|v| (1..=8).contains(v));
                    }
                }
                None
            };
            return read().unwrap_or(1);
        }
        p = end;
    }
    1
}

/// Turn a picture the way its EXIF orientation says (2 mirror, 3 half turn, 4 flip, 5 transpose, 6 quarter
/// turn clockwise, 7 transverse, 8 quarter turn anticlockwise). 5..8 swap width and height.
pub fn upright(src: Pic, o: u32) -> Pic {
    if !(2..=8).contains(&o) {
        return src;
    }
    let (w, h) = (src.w, src.h);
    let mut out = if o >= 5 { Pic::new(h, w) } else { Pic::new(w, h) };
    for y in 0..out.h {
        for x in 0..out.w {
            let (sx, sy) = match o {
                2 => (w - 1 - x, y),
                3 => (w - 1 - x, h - 1 - y),
                4 => (x, h - 1 - y),
                5 => (y, x),
                6 => (y, h - 1 - x),
                7 => (w - 1 - y, h - 1 - x),
                _ => (w - 1 - y, x),
            };
            out.set(x, y, src.get(sx, sy));
        }
    }
    out
}

// ---- finished sheets and animated capes -------------------------------------------------------------

/// Half size, each pixel the average of the 2x2 it replaces (alpha-weighted colour).
fn halve(src: &Pic) -> Pic {
    let (w, h) = (src.w / 2, src.h / 2);
    let mut out = Pic::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let (mut a, mut r, mut g, mut b) = (0u32, 0u32, 0u32, 0u32);
            for p in [src.get(x * 2, y * 2), src.get(x * 2 + 1, y * 2), src.get(x * 2, y * 2 + 1), src.get(x * 2 + 1, y * 2 + 1)] {
                let pa = p >> 24;
                a += pa;
                r += ((p >> 16) & 255) * pa;
                g += ((p >> 8) & 255) * pa;
                b += (p & 255) * pa;
            }
            out.set(x, y, if a == 0 { 0 } else { (a / 4) << 24 | (r / a) << 16 | (g / a) << 8 | (b / a) });
        }
    }
    out
}

/// A finished cape sheet (any 2:1 size, vanilla layout) at `64s x 32s`. `smooth` steps it down by halving
/// (painted art: the atlas regions sit on whole texels at every power of two, so averaging never mixes two)
/// and finishes bilinear; otherwise nearest, which keeps a Gold sheet's trim texel-exact.
pub fn finished_atlas(sheet: &Pic, scale: i32, smooth: bool) -> Pic {
    let (w, h) = (64 * scale, 32 * scale);
    let mut cur = sheet.clone();
    if smooth {
        while cur.w >= w * 2 && cur.h >= h * 2 {
            cur = halve(&cur);
        }
    }
    if cur.w == w && cur.h == h {
        return cur;
    }
    let mut out = Pic::new(w, h);
    draw_whole(&mut out, &cur, 0, 0, w, h, smooth);
    out
}

/// A GIF reduced to the fixed-rate frames a sheet can hold: which source frames, the square grid, one delay.
#[derive(Debug, PartialEq)]
pub struct GifSample {
    pub frames: Vec<usize>,
    pub cols: i32,
    pub delay_ms: i32,
}

/// Hard frame ceiling of a published sheet (an 8x8 grid).
pub const SHEET_MAX_FRAMES: usize = 64;

/// Total loop length, a missing delay being the GIF default of 50 ms and none shorter than 1 ms.
pub fn gif_loop_ms(delays: &[Option<i32>]) -> i64 {
    delays.iter().map(|d| d.unwrap_or(50).max(1) as i64).sum()
}

/// Sample at EVEN TIME INTERVALS across the loop (never one-for-one: a 40-frame GIF keeps its real speed).
pub fn sample_gif(frame_count: usize, delays: &[Option<i32>], total_ms: i64, max_frames: usize) -> GifSample {
    let count = frame_count.min(max_frames.clamp(2, SHEET_MAX_FRAMES));
    let cols = ((count as f64).sqrt().ceil() as i32).max(2);
    let delay_ms = crate::jjson::java_round(total_ms as f64 / count as f64).clamp(20, 2000) as i32;
    let at = |time_ms: f64| {
        let mut acc = 0i64;
        for i in 0..frame_count {
            acc += delays.get(i).copied().flatten().unwrap_or(50).max(1) as i64;
            if time_ms < acc as f64 {
                return i;
            }
        }
        frame_count.saturating_sub(1)
    };
    GifSample { frames: (0..count).map(|i| at((total_ms * i as i64) as f64 / count as f64)).collect(), cols, delay_ms }
}

/// Frames laid out row-major as a square grid of cape ATLASES; tiles past the frame count stay blank.
pub fn compose_atlas_sheet(sources: &[Pic], scale: i32, cols: i32) -> Pic {
    compose(sources, scale, cols, &|p| cape_atlas(p, scale))
}

/// The same for frames that are ALREADY cape atlases (a store cloak): only stepped down to the tile size.
pub fn compose_finished_sheet(atlases: &[Pic], scale: i32, cols: i32) -> Pic {
    compose(atlases, scale, cols, &|p| finished_atlas(p, scale, true))
}

fn compose(sources: &[Pic], scale: i32, cols: i32, tile: &dyn Fn(&Pic) -> Pic) -> Pic {
    let (tile_w, tile_h) = (64 * scale, 32 * scale);
    let mut sheet = Pic::new(tile_w * cols, tile_h * cols);
    for (i, source) in sources.iter().enumerate().take((cols * cols) as usize) {
        let t = tile(source);
        let (x, y) = ((i as i32 % cols) * tile_w, (i as i32 / cols) * tile_h);
        draw_image(&mut sheet, &t, (x, y, x + t.w, y + t.h), (0, 0, t.w, t.h), false);
    }
    sheet
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_source_is_read_capped_and_upright() {
        let mut p = Pic::new(3, 2);
        p.px = vec![1, 2, 3, 4, 5, 6];
        assert_eq!(upright(p.clone(), 1), p);
        assert_eq!(upright(p.clone(), 2).px, [3, 2, 1, 6, 5, 4]);
        assert_eq!(upright(p.clone(), 3).px, [6, 5, 4, 3, 2, 1]);
        assert_eq!(upright(p.clone(), 4).px, [4, 5, 6, 1, 2, 3]);
        let turned = upright(p.clone(), 6);
        assert_eq!((turned.w, turned.h, turned.px.clone()), (2, 3, vec![4, 1, 5, 2, 6, 3]), "a quarter turn clockwise");
        assert_eq!(upright(p.clone(), 8).px, [3, 6, 2, 5, 1, 4]);
        assert_eq!(upright(p.clone(), 5).px, [1, 4, 2, 5, 3, 6]);
        assert_eq!(upright(p.clone(), 7).px, [6, 3, 5, 2, 4, 1]);
        // A JPEG whose EXIF says "rotate 90" (big-endian TIFF, one IFD entry), and files with no such tag.
        let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE1, 0, 34];
        jpeg.extend_from_slice(b"Exif\0\0MM\0\x2A\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0");
        jpeg.extend_from_slice(&[0xFF, 0xDA]);
        assert_eq!(exif_orientation(&jpeg), 6);
        assert_eq!(exif_orientation(&[0xFF, 0xD8, 0xFF, 0xDA, 0, 2]), 1);
        assert_eq!(exif_orientation(b"\x89PNG"), 1);
        // A picture over the cap comes down to it; one under it is untouched.
        let big = art(2600, 1300, false);
        let read = read_bounded(&big.png(), 1000).unwrap();
        assert_eq!((read.w, read.h), (1000, 500));
        assert_eq!(read_bounded(&art(40, 30, true).png(), 1000).unwrap(), art(40, 30, true));
        assert!(read_bounded(b"not a picture", 1000).is_none());
    }

    #[test]
    fn a_gif_is_sampled_by_time() {
        // 4 frames of 100 ms: reproduced exactly.
        assert_eq!(sample_gif(4, &[Some(100); 4], 400, 64), GifSample { frames: vec![0, 1, 2, 3], cols: 2, delay_ms: 100 });
        // 200 frames of 10 ms into 64: every ~3rd frame, same loop length.
        let many = vec![Some(10); 200];
        let s = sample_gif(200, &many, gif_loop_ms(&many), 64);
        assert_eq!((s.frames.len(), s.cols, s.delay_ms, s.frames[1], s.frames[63]), (64, 8, 31, 3, 196));
        // The server's 4x4 grid: 16 frames; a missing delay is 50 ms, a zero one 1 ms.
        assert_eq!(gif_loop_ms(&[None, Some(0), Some(30)]), 81);
        assert_eq!(sample_gif(200, &many, 2000, 16).frames.len(), 16);
        assert_eq!(sample_gif(3, &[Some(500), None, Some(450)], 1000, 64), GifSample { frames: vec![0, 0, 2], cols: 2, delay_ms: 333 });
    }

    #[test]
    fn a_finished_sheet_steps_down_by_halving() {
        let sheet = art(256, 128, true);
        let half = finished_atlas(&sheet, 2, true);
        assert_eq!((half.w, half.h), (128, 64));
        let p = [sheet.get(0, 0), sheet.get(1, 0), sheet.get(0, 1), sheet.get(1, 1)];
        let a: u32 = p.iter().map(|v| v >> 24).sum();
        assert_eq!(half.get(0, 0) >> 24, a / 4);
        assert_eq!(finished_atlas(&sheet, 4, true), sheet, "already the size: untouched");
        let nearest = finished_atlas(&sheet, 1, false);
        assert_eq!(nearest.get(3, 5), sheet.get(14, 22), "nearest takes the texel under each centre");
        let grid = compose_finished_sheet(&[sheet.clone(), sheet.clone(), sheet.clone()], 1, 2);
        assert_eq!((grid.w, grid.h), (128, 64));
        assert_eq!(grid.sub(64, 0, 64, 32), grid.sub(0, 32, 64, 32));
        assert!(grid.sub(64, 32, 64, 32).px.iter().all(|p| *p == 0), "the unused tile stays blank");
    }

    fn art(w: i32, h: i32, alpha: bool) -> Pic {
        let mut p = Pic::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let a = if alpha && (x / 7 + y / 5) % 4 == 0 { 96 + ((x * 3 + y) % 120) as u32 } else { 255 };
                p.set(x, y, a << 24 | ((x * 255 / w.max(1)) as u32) << 16 | ((y * 255 / h.max(1)) as u32) << 8 | ((x * y) % 256) as u32);
            }
        }
        p
    }

    #[test]
    fn the_tables_are_javas() {
        // AlphaMath.c, spot values worked by hand from its loops.
        assert_eq!((mul8(255, 255), mul8(128, 255), mul8(128, 128), mul8(1, 127), mul8(1, 128), mul8(0, 9)), (255, 128, 64, 0, 1, 0));
        assert_eq!((div8(255, 128), div8(128, 64), div8(128, 128), div8(3, 1), div8(200, 199)), (128, 128, 255, 85, 254));
        assert_eq!(over(0xFF10_2030, 0xFFAA_BBCC, false), 0xFFAA_BBCC);
        assert_eq!(over(0xFF10_2030, 0x00AA_BBCC, false), 0xFF10_2030);
        assert_eq!(over(0, 0x80FF_FFFF, false) >> 24, 0x80, "onto nothing the alpha is the sample's");
    }

    #[test]
    fn a_whole_number_enlargement_is_exact_and_a_flip_mirrors() {
        let src = art(8, 4, false);
        let big = upscale_nearest(&src, 3);
        assert_eq!((big.w, big.h), (24, 12));
        for y in 0..12 {
            for x in 0..24 {
                assert_eq!(big.get(x, y), src.get(x / 3, y / 3));
            }
        }
        let mut flipped = Pic::new(8, 4);
        draw_image(&mut flipped, &src, (8, 0, 0, 4), (0, 0, 8, 4), false);
        for x in 0..8 {
            assert_eq!(flipped.get(x, 2), src.get(7 - x, 2));
        }
        // A same-size bilinear draw lands exactly on the pixel centres: nothing is blended.
        assert_eq!(resize_bilinear(&src, 8, 4), src);
    }

    #[test]
    fn the_frame_shows_the_matte_where_the_art_ends() {
        let a = art(500, 400, false);
        let full = frame_for_cape(&a, 100, 0, 0, 0x112233, STAGE_W);
        assert_eq!((full.w, full.h), (250, 400));
        assert!(full.px.iter().all(|p| *p >> 24 == 255));
        assert!(full.px.iter().all(|p| *p != 0xFF11_2233), "at 100% the cover fit covers");
        let small = frame_for_cape(&a, 50, 0, 0, 0x112233, STAGE_W);
        assert_eq!(small.get(0, 0), 0xFF11_2233, "zoomed out: the corner is matte");
        assert_ne!(small.get(125, 200), 0xFF11_2233);
        let walled = frame_for_cape(&a, 100, 0, 0, 0x112233, WALL_STAGE_W);
        assert_eq!((walled.w, walled.h), (300, 400));
        // The centre ten columns of the walled frame are the editor's view.
        assert_eq!(walled.sub(25, 0, 250, 400), full);
    }

    #[test]
    fn the_atlas_has_the_face_the_walls_and_the_mirrored_back() {
        let a = art(300, 400, false);
        let atlas = cape_atlas(&a, 4);
        assert_eq!((atlas.w, atlas.h), (256, 128));
        let s = 4;
        assert_eq!(atlas.get(40 * s, 20 * s), 0, "outside the cape's regions stays transparent");
        for y in s..17 * s {
            for x in 0..10 * s {
                // inner face = the front, mirrored
                assert_eq!(atlas.get(22 * s - 1 - x, y), atlas.get(s + x, y));
            }
        }
        assert!((0..22 * s).all(|x| atlas.get(x, 17 * s) >> 24 != 0 || x < s || x >= 11 * s), "no hole in the hem");
        // A ready-made 64x32 atlas is only enlarged.
        let ready = art(64, 32, true);
        assert_eq!(cape_atlas(&ready, 2), upscale_nearest(&ready, 2));
        assert_eq!(average_colour(&Pic::new(10, 10)), 0);
    }

    /// Reference pictures for the same inputs; skipped when absent.
    #[test]
    fn parity_cloak() {
        let Ok(dir) = std::env::var("SOUR_CLOAK_PARITY") else { return };
        let dir = std::path::Path::new(&dir);
        let read = |name: &str| Pic::from_image(&crate::exports::decode_png(&std::fs::read(dir.join(name)).unwrap_or_else(|_| panic!("missing {name}"))).unwrap());
        let mut report = Vec::new();
        let mut check = |name: &str, ours: Pic| {
            let java = read(name);
            assert_eq!((ours.w, ours.h), (java.w, java.h), "{name}: size");
            let (mut differ, mut worst) = (0usize, 0i32);
            for (a, b) in ours.px.iter().zip(&java.px) {
                if a != b {
                    differ += 1;
                    for shift in [24, 16, 8, 0] {
                        worst = worst.max((((a >> shift) & 255) as i32 - ((b >> shift) & 255) as i32).abs());
                    }
                }
            }
            report.push(format!("{name}: {differ} of {} pixels differ, worst channel step {worst}", ours.px.len()));
        };
        for case in ["wide", "tall", "alpha", "small"] {
            let a = read(&format!("{case}-art.png"));
            let matte = average_colour(&a);
            for (zoom, x, y) in [(100, 0, 0), (60, 0, 0), (180, 40, -25), (100, -90, 120)] {
                let tag = format!("{case}-z{zoom}x{x}y{y}");
                check(&format!("{tag}-frame.png"), frame_for_cape(&a, zoom, x, y, matte, STAGE_W));
                let walled = frame_for_cape(&a, zoom, x, y, matte, WALL_STAGE_W);
                check(&format!("{tag}-walled.png"), walled.clone());
                check(&format!("{tag}-atlas16.png"), cape_atlas(&walled, 16));
                check(&format!("{tag}-atlas8.png"), cape_atlas(&walled, 8));
            }
            check(&format!("{case}-raw-atlas4.png"), cape_atlas(&a, 4));
        }
        // A finished 1024x512 sheet down the ladder, smooth (a store cloak) and nearest (a Gold sheet).
        let sheet = read("sheet-art.png");
        for scale in [8, 4, 1] {
            check(&format!("sheet-smooth{scale}.png"), finished_atlas(&sheet, scale, true));
            check(&format!("sheet-nearest{scale}.png"), finished_atlas(&sheet, scale, false));
        }
        let frames = [read("wide-art.png"), read("tall-art.png"), read("small-art.png")];
        check("sheet-of-atlases.png", compose_atlas_sheet(&frames, 4, 2));
        check("sheet-of-finished.png", compose_finished_sheet(&[sheet.clone(), sheet.clone()], 2, 2));
        let text = report.join("\n");
        std::fs::write(dir.join("rust-report.txt"), &text).unwrap();
        assert!(report.iter().all(|l| l.contains(": 0 of")), "\n{text}");
    }
}
