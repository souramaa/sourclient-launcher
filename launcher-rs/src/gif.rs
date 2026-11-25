// Used by the cloak pipeline, whose page actions come next.
#![allow(dead_code)]

//! Animated GIFs, decoded the way Java's ImageIO GIF reader does: every frame composited onto the logical
//! screen with its disposal applied, at most 256 frames, one delay per frame. Written here rather than pulled
//! in as a crate (same choice as http.rs and exports.rs), and because the compositing rules ARE the contract:
//! these frames become the cape other players download, and must match capes made by earlier versions.
//!
//! The rules that are easy to get wrong:
//! - a frame that says 0, or has no graphic-control block at all, lasts 1 ms (`max(1, round(cs * 10))`);
//! - disposal is applied BEFORE the next frame is drawn: 2 clears the frame's rectangle to transparent,
//!   3 puts back what was there before the frame, 0/1 (and the undefined 4..7) leave it;
//! - a transparent index is simply not drawn (SrcOver), so the frame below shows through;
//! - `first` is frame 0 as it is stored (its own rectangle, not composited): the still the game is given.

use crate::cloakimg::Pic;

pub struct Gif {
    pub frames: Vec<Pic>,
    pub delays_ms: Vec<i32>,
    pub first: Pic,
}

struct Frame {
    left: i32,
    top: i32,
    patch: Pic,
    delay_ms: i32,
    disposal: u8,
}

pub fn read(bytes: &[u8]) -> Result<Gif, String> {
    let (lw, lh, raw) = parse(bytes, 256)?;
    if raw.is_empty() {
        return Err("No decodable GIF frames".into());
    }
    let mut master = Pic::new(lw, lh);
    let mut frames = Vec::with_capacity(raw.len());
    let mut delays = Vec::with_capacity(raw.len());
    let mut snap: Option<Pic> = None;
    let mut prev: Option<(u8, i32, i32, i32, i32)> = None;
    for frame in &raw {
        if let Some((disposal, x, y, w, h)) = prev {
            match disposal {
                2 => {
                    for yy in y.max(0)..(y + h).min(lh) {
                        for xx in x.max(0)..(x + w).min(lw) {
                            master.px[(yy * lw + xx) as usize] = 0;
                        }
                    }
                }
                3 => {
                    if let Some(before) = &snap {
                        let (w, h) = (w.min(lw - x), h.min(lh - y));
                        if w > 0 && h > 0 && x >= 0 && y >= 0 {
                            for yy in y..y + h {
                                let row = (yy * lw + x) as usize;
                                master.px[row..row + w as usize].copy_from_slice(&before.px[row..row + w as usize]);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        snap = Some(master.clone());
        for yy in 0..frame.patch.h {
            let ty = frame.top + yy;
            if ty < 0 || ty >= lh {
                continue;
            }
            for xx in 0..frame.patch.w {
                let tx = frame.left + xx;
                let p = frame.patch.px[(yy * frame.patch.w + xx) as usize];
                if tx >= 0 && tx < lw && p >> 24 != 0 {
                    master.px[(ty * lw + tx) as usize] = p;
                }
            }
        }
        frames.push(master.clone());
        delays.push(frame.delay_ms.max(1));
        prev = Some((frame.disposal, frame.left, frame.top, frame.patch.w, frame.patch.h));
    }
    let first = raw.into_iter().next().map(|f| f.patch).unwrap();
    Ok(Gif { frames, delays_ms: delays, first })
}

/// Frame 0 alone, as stored (`ImageReader.read(0)`): what `current-cloak.png` is made from.
pub fn first_frame(bytes: &[u8]) -> Result<Pic, String> {
    parse(bytes, 1)?.2.into_iter().next().map(|f| f.patch).ok_or_else(|| "No decodable GIF frames".into())
}

/// (logical width, logical height, frames as stored).
fn parse(b: &[u8], max_frames: usize) -> Result<(i32, i32, Vec<Frame>), String> {
    if b.len() < 13 || !(b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a")) {
        return Err("No GIF reader".into());
    }
    let u16_at = |at: usize| -> Result<i32, String> { b.get(at..at + 2).map(|s| s[0] as i32 | (s[1] as i32) << 8).ok_or_else(|| "GIF cut short".to_string()) };
    let (lw, lh) = (u16_at(6)?.max(1), u16_at(8)?.max(1));
    let flags = b[10];
    let mut at = 13;
    let table = |at: &mut usize, flags: u8| -> Result<Vec<u32>, String> {
        let n = 1usize << ((flags & 7) + 1);
        let raw = b.get(*at..*at + n * 3).ok_or("GIF cut short")?;
        *at += n * 3;
        Ok(raw.chunks_exact(3).map(|c| 0xFF00_0000 | (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32).collect())
    };
    let global = if flags & 0x80 != 0 { Some(table(&mut at, flags)?) } else { None };
    let mut frames = Vec::new();
    // The graphic control block waiting for its picture: (disposal, delay, transparent index).
    let mut control: Option<(u8, i32, Option<u8>)> = None;
    while at < b.len() && frames.len() < max_frames {
        match b[at] {
            0x3B => break,
            0x21 => {
                let label = *b.get(at + 1).ok_or("GIF cut short")?;
                at += 2;
                if label == 0xF9 && b.get(at) == Some(&4) && at + 5 < b.len() {
                    let packed = b[at + 1];
                    let cs = b[at + 2] as i32 | (b[at + 3] as i32) << 8;
                    // Math.max(1, Math.round(cs * 10f))
                    control = Some(((packed >> 2) & 7, (cs * 10).max(1), (packed & 1 != 0).then_some(b[at + 4])));
                }
                skip_blocks(b, &mut at)?;
            }
            0x2C => {
                let (left, top, w, h) = (u16_at(at + 1)?, u16_at(at + 3)?, u16_at(at + 5)?, u16_at(at + 7)?);
                let image_flags = *b.get(at + 9).ok_or("GIF cut short")?;
                at += 10;
                let local = if image_flags & 0x80 != 0 { Some(table(&mut at, image_flags)?) } else { None };
                let min_code = *b.get(at).ok_or("GIF cut short")?;
                at += 1;
                let mut data = Vec::new();
                loop {
                    let n = *b.get(at).ok_or("GIF cut short")? as usize;
                    at += 1;
                    if n == 0 {
                        break;
                    }
                    data.extend_from_slice(b.get(at..at + n).ok_or("GIF cut short")?);
                    at += n;
                }
                if w <= 0 || h <= 0 {
                    return Err("GIF frame with no size".into());
                }
                let indices = lzw(&data, min_code, (w * h) as usize)?;
                let palette = local.as_ref().or(global.as_ref()).ok_or("GIF frame with no colours")?;
                // No control block: ImageIO's metadata still reports one, with a delay of 0 - which is 1 ms here.
                let (disposal, delay_ms, transparent) = control.take().unwrap_or((0, 1, None));
                // ImageIO's colour model, quirks included: the table is padded to 2, 4, 16 or 256 entries, a
                // transparent index past its end is moved to its LAST entry, and a pixel past its end wraps
                // (index & (size - 1)). Files like that exist (PIL's optimiser writes them), other decoders
                // read them differently, and the capes already made from them were made ImageIO's way.
                let lut_len = match palette.len() {
                    2 => 2,
                    4 => 4,
                    8 | 16 => 16,
                    _ => 256,
                };
                let transparent = transparent.map(|t| (t as usize).min(lut_len - 1));
                let mut patch = Pic::new(w, h);
                let rows: Vec<i32> = if image_flags & 0x40 != 0 {
                    // Interlaced: every 8th row from 0, every 8th from 4, every 4th from 2, every 2nd from 1.
                    [(0, 8), (4, 8), (2, 4), (1, 2)].iter().flat_map(|&(from, step)| (from..h).step_by(step)).collect()
                } else {
                    (0..h).collect()
                };
                for (stored, &y) in rows.iter().enumerate() {
                    for x in 0..w {
                        let i = indices[stored * w as usize + x as usize] as usize & (lut_len - 1);
                        let colour = if Some(i) == transparent { 0 } else { palette.get(i).copied().unwrap_or(0xFF00_0000) };
                        patch.px[(y * w + x) as usize] = colour;
                    }
                }
                frames.push(Frame { left, top, patch, delay_ms, disposal });
            }
            _ => break, // junk after the last block: what was read stands
        }
    }
    Ok((lw, lh, frames))
}

fn skip_blocks(b: &[u8], at: &mut usize) -> Result<(), String> {
    loop {
        let n = *b.get(*at).ok_or("GIF cut short")? as usize;
        *at += 1 + n;
        if n == 0 {
            return Ok(());
        }
    }
}

/// GIF's LZW: codes packed low bit first, growing from `min_code + 1` bits to 12; a full table keeps decoding
/// until the encoder sends a clear. Pixels the stream never reaches stay index 0.
fn lzw(data: &[u8], min_code: u8, pixels: usize) -> Result<Vec<u8>, String> {
    if !(1..=11).contains(&min_code) {
        return Err("GIF with a bad code size".into());
    }
    let clear = 1usize << min_code;
    let end = clear + 1;
    let mut out = Vec::with_capacity(pixels);
    // Each entry: (the code it extends, its last byte, its first byte, its length).
    let mut table: Vec<(u16, u8, u8, u16)> = Vec::with_capacity(4096);
    let reset = |table: &mut Vec<(u16, u8, u8, u16)>| {
        table.clear();
        for i in 0..clear + 2 {
            table.push((0, i as u8, i as u8, 1));
        }
    };
    reset(&mut table);
    let mut size = min_code as u32 + 1;
    let (mut bits, mut have) = (0u32, 0u32);
    let mut prev: Option<usize> = None;
    let mut scratch = Vec::new();
    for &byte in data {
        bits |= (byte as u32) << have;
        have += 8;
        while have >= size {
            let code = (bits & ((1 << size) - 1)) as usize;
            bits >>= size;
            have -= size;
            if code == clear {
                reset(&mut table);
                size = min_code as u32 + 1;
                prev = None;
                continue;
            }
            if code == end || out.len() >= pixels {
                out.resize(pixels, 0);
                return Ok(out);
            }
            let entry = match prev {
                None if code < clear => code,
                None => return Err("GIF data starts with a code it has not defined".into()),
                Some(p) => {
                    let first = if code < table.len() {
                        table[code].2
                    } else if code == table.len() {
                        table[p].2
                    } else {
                        return Err("GIF data uses a code it has not defined".into());
                    };
                    if table.len() < 4096 {
                        table.push((p as u16, first, table[p].2, table[p].3 + 1));
                        if table.len() == (1 << size) && size < 12 {
                            size += 1;
                        }
                    }
                    code
                }
            };
            // Unwind the chain (it is stored last byte first).
            scratch.clear();
            let mut c = entry;
            let mut left = table[c].3;
            while left > 0 {
                scratch.push(table[c].1);
                c = table[c].0 as usize;
                left -= 1;
            }
            out.extend(scratch.iter().rev());
            prev = Some(entry);
        }
    }
    out.resize(pixels, 0);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tiny GIF writer for the tests: uncompressed LZW (a clear before every pixel run keeps codes literal).
    pub fn gif(lw: u16, lh: u16, palette: &[[u8; 3]], frames: &[(u16, u16, u16, u16, Option<(u8, u16, Option<u8>)>, Vec<u8>)]) -> Vec<u8> {
        let mut out = b"GIF89a".to_vec();
        out.extend_from_slice(&lw.to_le_bytes());
        out.extend_from_slice(&lh.to_le_bytes());
        out.extend_from_slice(&[0x80 | 1, 0, 0]); // global table of 4
        for i in 0..4 {
            out.extend_from_slice(palette.get(i).unwrap_or(&[0, 0, 0]));
        }
        for (left, top, w, h, control, pixels) in frames {
            if let Some((disposal, cs, transparent)) = control {
                out.extend_from_slice(&[0x21, 0xF9, 4, disposal << 2 | u8::from(transparent.is_some())]);
                out.extend_from_slice(&cs.to_le_bytes());
                out.extend_from_slice(&[transparent.unwrap_or(0), 0]);
            }
            out.push(0x2C);
            for v in [left, top, w, h] {
                out.extend_from_slice(&v.to_le_bytes());
            }
            out.push(0);
            // min code size 2: 3-bit codes; clear (4) before each pixel so the table never grows past 3 bits.
            out.push(2);
            let (mut bits, mut have, mut packed) = (0u32, 0u32, Vec::new());
            let mut put = |code: u32| {
                bits |= code << have;
                have += 3;
                while have >= 8 {
                    packed.push(bits as u8);
                    bits >>= 8;
                    have -= 8;
                }
            };
            for p in pixels {
                put(4);
                put(*p as u32);
            }
            put(5);
            put(0);
            put(0);
            put(0);
            for chunk in packed.chunks(255) {
                out.push(chunk.len() as u8);
                out.extend_from_slice(chunk);
            }
            out.push(0);
        }
        out.push(0x3B);
        out
    }

    const RED: u32 = 0xFFFF_0000;
    const GREEN: u32 = 0xFF00_FF00;
    const BLUE: u32 = 0xFF00_00FF;

    #[test]
    fn frames_are_composited_with_their_disposal() {
        let palette = [[255, 0, 0], [0, 255, 0], [0, 0, 255], [9, 9, 9]];
        let bytes = gif(
            3,
            2,
            &palette,
            &[
                (0, 0, 3, 2, Some((1, 10, None)), vec![0; 6]),            // all red, kept
                (1, 0, 1, 1, Some((2, 0, None)), vec![1]),                // one green pixel, then cleared
                (0, 1, 2, 1, Some((3, 7, Some(3))), vec![2, 3]),          // blue + a see-through one, then undone
                (2, 1, 1, 1, None, vec![1]),                              // no control block: 1 ms
            ],
        );
        let g = read(&bytes).unwrap();
        assert_eq!(g.delays_ms, [100, 1, 70, 1]);
        assert_eq!(g.frames[0].px, [RED; 6]);
        assert_eq!(g.frames[1].px, [RED, GREEN, RED, RED, RED, RED]);
        // Frame 1 was "restore to background": its pixel is transparent under frame 2.
        assert_eq!(g.frames[2].px, [RED, 0, RED, BLUE, RED, RED]);
        // Frame 2 was "restore to previous": the blue is gone again.
        assert_eq!(g.frames[3].px, [RED, 0, RED, RED, RED, GREEN]);
        assert_eq!((g.first.w, g.first.h), (3, 2));
        assert_eq!(first_frame(&bytes).unwrap().px, [RED; 6]);
    }

    #[test]
    fn broken_files_are_errors_and_real_lzw_decodes() {
        assert!(read(b"not a gif at all").is_err());
        assert!(read(b"GIF89a\x01\x00\x01\x00\x00\x00\x00;").is_err(), "no frames");
        // "A B A B A B A B": the classic growing-table run, with min code size 2 (clear 4, end 5).
        // codes: 4 (clear), 0, 1, 6 (=0 1), 8 (=6 + 0 = 0 1 0 - the code defined by this very step), 1, 5
        let codes = [(4u32, 3u32), (0, 3), (1, 3), (6, 3), (8, 4), (1, 4), (5, 4)];
        let (mut bits, mut have, mut packed) = (0u32, 0u32, Vec::new());
        for (code, size) in codes {
            bits |= code << have;
            have += size;
            while have >= 8 {
                packed.push(bits as u8);
                bits >>= 8;
                have -= 8;
            }
        }
        packed.push(bits as u8);
        assert_eq!(lzw(&packed, 2, 8).unwrap(), [0, 1, 0, 1, 0, 1, 0, 1]);
        assert_eq!(lzw(&[], 2, 3).unwrap(), [0, 0, 0], "a missing stream is index 0");
    }

    /// Reference frames for real GIFs; skipped when the fixtures are absent.
    #[test]
    fn parity_gif() {
        let Ok(dir) = std::env::var("SOUR_CLOAK_PARITY") else { return };
        let dir = std::path::Path::new(&dir);
        let mut checked = 0;
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let Some(stem) = name.strip_suffix(".gif") else { continue };
            let g = read(&std::fs::read(entry.path()).unwrap()).unwrap_or_else(|e| panic!("{name}: {e}"));
            let delays = std::fs::read_to_string(dir.join(format!("{stem}-delays.txt"))).unwrap();
            assert_eq!(g.delays_ms.iter().map(|d| d.to_string()).collect::<Vec<_>>().join(","), delays.trim(), "{name}: delays");
            for (i, frame) in g.frames.iter().enumerate() {
                let java = std::fs::read(dir.join(format!("{stem}-frame{i}.png"))).unwrap_or_else(|_| panic!("{name}: no Java frame {i}"));
                let java = Pic::from_image(&crate::exports::decode_png(&java).unwrap());
                // A fully transparent pixel has no colour worth comparing.
                let same = (frame.w, frame.h) == (java.w, java.h) && frame.px.iter().zip(&java.px).all(|(a, b)| a == b || (a >> 24 == 0 && b >> 24 == 0));
                let first_bad = frame.px.iter().zip(&java.px).position(|(a, b)| a != b && !(a >> 24 == 0 && b >> 24 == 0));
                let detail = first_bad.map(|at| format!("{} px differ, first at ({}, {}): ours {:08x} java {:08x}", frame.px.iter().zip(&java.px).filter(|(a, b)| a != b).count(), at as i32 % frame.w, at as i32 / frame.w, frame.px[at], java.px[at]));
                assert!(same, "{name}: frame {i} differs: {detail:?} (sizes {}x{} vs {}x{})", frame.w, frame.h, java.w, java.h);
            }
            let first = Pic::from_image(&crate::exports::decode_png(&std::fs::read(dir.join(format!("{stem}-first.png"))).unwrap()).unwrap());
            assert!(g.first.px.iter().zip(&first.px).all(|(a, b)| a == b || (a >> 24 == 0 && b >> 24 == 0)), "{name}: first frame");
            checked += 1;
        }
        assert!(checked > 0, "no .gif fixtures in {}", dir.display());
    }
}
