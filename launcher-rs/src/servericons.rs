//! Quick join's server icons: the picture each server sent, as the game's own Multiplayer list
//! shows it. Minecraft keeps that picture in `servers.dat` (uncompressed NBT: root compound -> `servers` list of
//! compounds with `ip` and `icon`, the icon a base64 PNG). We read every instance's list plus `.minecraft`'s and
//! answer `{ icons: { "<base host>": "data:image/png;base64,..." } }`, keyed the way app.js `baseHost` keys a
//! server (`mc.hypixel.net` -> `hypixel.net`), so any address of that server finds its icon.

use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

/// Bigger than any real server-list file; refuse anything past it rather than read a stray huge file.
const MAX_FILE: u64 = 8 * 1024 * 1024;
/// A 64x64 PNG as base64 is a few KB; anything far past that is not a server icon.
const MAX_ICON: usize = 64 * 1024;

pub fn icons(data_dir: &Path) -> Value {
    let mut files: Vec<PathBuf> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(data_dir.join("instances")) {
        for e in rd.flatten() {
            files.push(e.path().join("servers.dat"));
        }
    }
    files.push(crate::install::vanilla_minecraft_dir().join("servers.dat"));
    let mut out = Map::new();
    for f in files {
        let Ok(meta) = std::fs::metadata(&f) else { continue };
        if !meta.is_file() || meta.len() > MAX_FILE {
            continue;
        }
        let Ok(bytes) = std::fs::read(&f) else { continue };
        for (ip, icon) in servers(&bytes) {
            let host = base_host(&ip);
            if host.is_empty() || icon.is_empty() || icon.len() > MAX_ICON || out.contains_key(&host) {
                continue;
            }
            out.insert(host, json!(format!("data:image/png;base64,{icon}")));
        }
    }
    json!({ "icons": out })
}

/// app.js `baseHost`: lower case, no port, last two labels.
pub fn base_host(addr: &str) -> String {
    let a = addr.trim().to_ascii_lowercase();
    let a = match a.rsplit_once(':') {
        Some((h, p)) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) => h.to_string(),
        _ => a,
    };
    let parts: Vec<&str> = a.split('.').filter(|s| !s.is_empty()).collect();
    parts[parts.len().saturating_sub(2)..].join(".")
}

/// `(ip, icon)` for each server in an uncompressed servers.dat; an unreadable file gives none.
pub fn servers(bytes: &[u8]) -> Vec<(String, String)> {
    let mut r = Reader { b: bytes, i: 0 };
    let mut out = Vec::new();
    // root: TAG_Compound with a name
    if r.u8() != Some(10) || r.string().is_none() {
        return out;
    }
    loop {
        let Some(tag) = r.u8() else { return out };
        if tag == 0 {
            return out;
        }
        let Some(name) = r.string() else { return out };
        if tag == 9 && name == "servers" {
            let (Some(kind), Some(len)) = (r.u8(), r.i32()) else { return out };
            for _ in 0..len.max(0) {
                if kind != 10 {
                    if r.skip(kind).is_none() {
                        return out;
                    }
                    continue;
                }
                let (mut ip, mut icon) = (String::new(), String::new());
                loop {
                    let Some(t) = r.u8() else { return out };
                    if t == 0 {
                        break;
                    }
                    let Some(n) = r.string() else { return out };
                    if t == 8 && (n == "ip" || n == "icon") {
                        let Some(s) = r.string() else { return out };
                        if n == "ip" {
                            ip = s
                        } else {
                            icon = s
                        }
                    } else if r.skip(t).is_none() {
                        return out;
                    }
                }
                if !ip.is_empty() {
                    out.push((ip, icon));
                }
            }
        } else if r.skip(tag).is_none() {
            return out;
        }
    }
}

struct Reader<'a> {
    b: &'a [u8],
    i: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let end = self.i.checked_add(n)?;
        let s = self.b.get(self.i..end)?;
        self.i = end;
        Some(s)
    }
    fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|s| s[0])
    }
    fn u16(&mut self) -> Option<u16> {
        self.take(2).map(|s| u16::from_be_bytes([s[0], s[1]]))
    }
    fn i32(&mut self) -> Option<i32> {
        self.take(4).map(|s| i32::from_be_bytes([s[0], s[1], s[2], s[3]]))
    }
    fn string(&mut self) -> Option<String> {
        let n = self.u16()? as usize;
        self.take(n).map(|s| String::from_utf8_lossy(s).into_owned())
    }
    fn count(&mut self) -> Option<usize> {
        let n = self.i32()?;
        usize::try_from(n).ok()
    }
    /// Step over one payload of tag type `t`.
    fn skip(&mut self, t: u8) -> Option<()> {
        match t {
            1 => self.take(1).map(|_| ()),
            2 => self.take(2).map(|_| ()),
            3 | 5 => self.take(4).map(|_| ()),
            4 | 6 => self.take(8).map(|_| ()),
            7 => {
                let n = self.count()?;
                self.take(n).map(|_| ())
            }
            8 => self.string().map(|_| ()),
            9 => {
                let k = self.u8()?;
                let n = self.count()?;
                for _ in 0..n {
                    self.skip(k)?;
                }
                Some(())
            }
            10 => loop {
                let k = self.u8()?;
                if k == 0 {
                    return Some(());
                }
                self.string()?;
                self.skip(k)?;
            },
            11 => {
                let n = self.count()?;
                self.take(n.checked_mul(4)?).map(|_| ())
            }
            12 => {
                let n = self.count()?;
                self.take(n.checked_mul(8)?).map(|_| ())
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &mut Vec<u8>, x: &str) {
        v.extend_from_slice(&(x.len() as u16).to_be_bytes());
        v.extend_from_slice(x.as_bytes());
    }

    #[test]
    fn reads_ip_and_icon_and_skips_the_rest() {
        let mut v = vec![10];
        s(&mut v, "");
        v.push(9);
        s(&mut v, "servers");
        v.push(10);
        v.extend_from_slice(&2i32.to_be_bytes());
        // server 1: name, ip, a byte flag, icon
        v.push(8);
        s(&mut v, "name");
        s(&mut v, "Hypixel");
        v.push(8);
        s(&mut v, "ip");
        s(&mut v, "mc.hypixel.net:25565");
        v.push(1);
        s(&mut v, "acceptTextures");
        v.push(1);
        v.push(8);
        s(&mut v, "icon");
        s(&mut v, "iVBORw0K");
        v.push(0);
        // server 2: no icon
        v.push(8);
        s(&mut v, "ip");
        s(&mut v, "as.minemen.club");
        v.push(0);
        v.push(0);
        let got = servers(&v);
        assert_eq!(got, vec![("mc.hypixel.net:25565".into(), "iVBORw0K".into()), ("as.minemen.club".into(), String::new())]);
        assert_eq!(base_host("mc.hypixel.net:25565"), "hypixel.net");
        assert_eq!(base_host("AS.Minemen.Club"), "minemen.club");
        assert!(servers(&[10, 0]).is_empty());
        assert!(servers(&[]).is_empty());
    }
}
