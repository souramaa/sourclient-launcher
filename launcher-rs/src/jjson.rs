//! A lenient JSON parser for other clients' files, and the few `java.lang` string rules the importers
//! lean on. serde_json cannot stand in: Badlion writes `NaN` into its profiles, integers (`Long`) stay
//! apart from decimals (`Double`), a duplicate key keeps its FIRST position with the LAST value, and
//! trailing text after the value is never looked at.
//!
//! Not modelled (all would need a file nobody writes): non-ASCII digits (`Character.isDigit`), and a
//! `\u` escape that leaves a lone surrogate (Rust strings cannot hold one; it becomes U+FFFD).

#[derive(Clone, Debug, PartialEq)]
pub enum J {
    Null,
    Bool(bool),
    Long(i64),
    Double(f64),
    Str(String),
    List(Vec<J>),
    Map(Vec<(String, J)>),
}

impl J {
    /// `Map.get`: absent and JSON null both read as None.
    pub fn get(&self, key: &str) -> Option<&J> {
        match self {
            J::Map(m) => m.iter().find(|(k, _)| k == key).map(|(_, v)| v).filter(|v| !matches!(v, J::Null)),
            _ => None,
        }
    }
    pub fn contains_key(&self, key: &str) -> bool {
        matches!(self, J::Map(m) if m.iter().any(|(k, _)| k == key))
    }
    pub fn entries(&self) -> Option<&Vec<(String, J)>> {
        match self {
            J::Map(m) => Some(m),
            _ => None,
        }
    }
    pub fn is_map(&self) -> bool {
        matches!(self, J::Map(_))
    }
    pub fn str(&self) -> Option<&str> {
        match self {
            J::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn bool(&self) -> Option<bool> {
        match self {
            J::Bool(b) => Some(*b),
            _ => None,
        }
    }
    /// `instanceof Number` then `doubleValue()`.
    pub fn num(&self) -> Option<f64> {
        match self {
            J::Long(l) => Some(*l as f64),
            J::Double(d) => Some(*d),
            _ => None,
        }
    }
    /// `Number.intValue()`: a Long wraps, a Double saturates (NaN is 0) - Rust's `as` does exactly that.
    pub fn int_value(&self) -> Option<i32> {
        match self {
            J::Long(l) => Some(*l as i32),
            J::Double(d) => Some(*d as i32),
            _ => None,
        }
    }
}

impl J {
    /// `LinkedHashMap.put`: an existing key keeps its position and takes the value; a new one goes last.
    pub fn put(&mut self, key: &str, value: J) {
        if let J::Map(m) = self {
            match m.iter_mut().find(|(k, _)| k == key) {
                Some(slot) => slot.1 = value,
                None => m.push((key.to_string(), value)),
            }
        }
    }
}

/// Compact JSON text: no whitespace; only `"`, `\` and the controls are escaped (the
/// others as lowercase `\u00xx`); non-finite numbers are null; a Double is written as `Double.toString` does.
pub fn stringify(v: &J) -> String {
    let mut out = String::new();
    write_json(v, &mut out);
    out
}

fn write_json(v: &J, out: &mut String) {
    match v {
        J::Null => out.push_str("null"),
        J::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        J::Long(l) => out.push_str(&l.to_string()),
        J::Double(d) if !d.is_finite() => out.push_str("null"),
        J::Double(d) => out.push_str(&java_double(*d)),
        J::Str(s) => write_str(s, out),
        J::List(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_json(item, out);
            }
            out.push(']');
        }
        J::Map(entries) => {
            out.push('{');
            for (i, (k, item)) in entries.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_str(k, out);
                out.push(':');
                write_json(item, out);
            }
            out.push('}');
        }
    }
}

fn write_str(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0C}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 32 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// `Double.toString` (JDK 19+, shortest digits): plain from 10^-3 up to 10^7 with at least one decimal,
/// else `d.dddE[-]n`.
pub fn java_double(d: f64) -> String {
    if d == 0.0 {
        return if d.is_sign_negative() { "-0.0".into() } else { "0.0".into() };
    }
    if (1e-3..1e7).contains(&d.abs()) {
        let s = format!("{d}");
        return if s.contains('.') { s } else { format!("{s}.0") };
    }
    let s = format!("{d:e}");
    let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
    let m = if m.contains('.') { m.to_string() } else { format!("{m}.0") };
    format!("{m}E{e}")
}

/// Parse one JSON value. The error reads like a `Throwable.toString()`.
pub fn parse(text: &str) -> Result<J, String> {
    let chars: Vec<char> = java_trim(text).chars().collect();
    let mut p = Parser { s: chars, i: 0 };
    p.ws();
    let v = p.value()?;
    Ok(v)
}

struct Parser {
    s: Vec<char>,
    i: usize,
}

fn ise(msg: String) -> String {
    format!("java.lang.IllegalStateException: {msg}")
}

impl Parser {
    fn starts(&self, token: &str) -> bool {
        let t: Vec<char> = token.chars().collect();
        self.s.len() >= self.i + t.len() && self.s[self.i..self.i + t.len()] == t[..]
    }
    fn peek(&self, c: char) -> bool {
        self.s.get(self.i) == Some(&c)
    }
    fn ws(&mut self) {
        while self.i < self.s.len() && java_whitespace(self.s[self.i]) {
            self.i += 1;
        }
    }
    fn expect(&mut self, c: char) -> Result<(), String> {
        self.ws();
        if self.s.get(self.i) != Some(&c) {
            return Err(ise(format!("Expected '{c}' at position {}", self.i)));
        }
        self.i += 1;
        Ok(())
    }
    fn value(&mut self) -> Result<J, String> {
        self.ws();
        let Some(&c) = self.s.get(self.i) else {
            return Err(ise("Unexpected end of JSON input.".into()));
        };
        match c {
            '{' => self.object(),
            '[' => self.array(),
            '"' => self.string().map(J::Str),
            't' | 'f' => {
                if self.starts("true") {
                    self.i += 4;
                    Ok(J::Bool(true))
                } else if self.starts("false") {
                    self.i += 5;
                    Ok(J::Bool(false))
                } else {
                    Err(ise(format!("Invalid boolean at {}", self.i)))
                }
            }
            'n' => {
                if !self.starts("null") {
                    return Err(ise(format!("Invalid null at {}", self.i)));
                }
                self.i += 4;
                Ok(J::Null)
            }
            'N' => self.constant("NaN", f64::NAN),
            'I' => self.constant("Infinity", f64::INFINITY),
            _ => {
                if c == '-' && self.starts("-Infinity") {
                    self.i += 9;
                    return Ok(J::Double(f64::NEG_INFINITY));
                }
                if c == '-' || c.is_ascii_digit() {
                    return self.number();
                }
                Err(ise(format!("Unexpected character at {}: {c}", self.i)))
            }
        }
    }
    fn constant(&mut self, token: &str, v: f64) -> Result<J, String> {
        if !self.starts(token) {
            return Err(ise(format!("Invalid token at {}", self.i)));
        }
        self.i += token.chars().count();
        Ok(J::Double(v))
    }
    fn object(&mut self) -> Result<J, String> {
        self.expect('{')?;
        let mut map: Vec<(String, J)> = Vec::new();
        self.ws();
        if self.peek('}') {
            self.expect('}')?;
            return Ok(J::Map(map));
        }
        loop {
            self.ws();
            let key = self.string()?;
            self.ws();
            self.expect(':')?;
            self.ws();
            let v = self.value()?;
            match map.iter_mut().find(|(k, _)| *k == key) {
                Some(slot) => slot.1 = v,
                None => map.push((key, v)),
            }
            self.ws();
            if self.peek(',') {
                self.expect(',')?;
                continue;
            }
            self.expect('}')?;
            return Ok(J::Map(map));
        }
    }
    fn array(&mut self) -> Result<J, String> {
        self.expect('[')?;
        let mut out = Vec::new();
        self.ws();
        if self.peek(']') {
            self.expect(']')?;
            return Ok(J::List(out));
        }
        loop {
            self.ws();
            out.push(self.value()?);
            self.ws();
            if self.peek(',') {
                self.expect(',')?;
                continue;
            }
            self.expect(']')?;
            return Ok(J::List(out));
        }
    }
    fn string(&mut self) -> Result<String, String> {
        self.expect('"')?;
        let mut units: Vec<u16> = Vec::new();
        while self.i < self.s.len() {
            let c = self.s[self.i];
            self.i += 1;
            if c == '"' {
                return Ok(String::from_utf16_lossy(&units));
            }
            if c == '\\' {
                let Some(&next) = self.s.get(self.i) else {
                    return Err(ise("Invalid escape sequence.".into()));
                };
                self.i += 1;
                let mut buf = [0u16; 2];
                match next {
                    '"' | '\\' | '/' => units.extend_from_slice(next.encode_utf16(&mut buf)),
                    'b' => units.push(8),
                    'f' => units.push(12),
                    'n' => units.push(10),
                    'r' => units.push(13),
                    't' => units.push(9),
                    'u' => {
                        if self.i + 4 > self.s.len() {
                            return Err(ise("Invalid unicode escape.".into()));
                        }
                        let hex: String = self.s[self.i..self.i + 4].iter().collect();
                        // Integer.parseInt(hex, 16): an optional sign is legal there too.
                        let Ok(v) = i32::from_str_radix(&hex, 16) else {
                            return Err(format!(
                                "java.lang.NumberFormatException: For input string: \"{hex}\" under radix 16"
                            ));
                        };
                        units.push(v as u16);
                        self.i += 4;
                    }
                    other => return Err(ise(format!("Unsupported escape sequence: \\{other}"))),
                }
            } else {
                let mut buf = [0u16; 2];
                units.extend_from_slice(c.encode_utf16(&mut buf));
            }
        }
        Err(ise("Unterminated string.".into()))
    }
    fn number(&mut self) -> Result<J, String> {
        let start = self.i;
        if self.s[self.i] == '-' {
            self.i += 1;
        }
        let digits = |p: &mut Parser| {
            while p.i < p.s.len() && p.s[p.i].is_ascii_digit() {
                p.i += 1;
            }
        };
        digits(self);
        let mut decimal = false;
        if self.peek('.') {
            decimal = true;
            self.i += 1;
            digits(self);
        }
        if self.peek('e') || self.peek('E') {
            decimal = true;
            self.i += 1;
            if self.peek('+') || self.peek('-') {
                self.i += 1;
            }
            digits(self);
        }
        let text: String = self.s[start..self.i].iter().collect();
        let bad = || ise(format!("Invalid number at {start}: {text}"));
        if decimal {
            // Double.parseDouble: only the shapes this scanner can produce reach here.
            crate::appearance::parse_java_double(&text).map(J::Double).ok_or_else(bad)
        } else {
            text.parse::<i64>().map(J::Long).map_err(|_| bad())
        }
    }
}

/// `Character.isWhitespace`: the space separators except the no-break ones, plus the ASCII
/// controls it counts.
pub fn java_whitespace(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | '\u{1C}'..='\u{1F}' | ' ' | '\u{1680}'
        | '\u{2000}'..='\u{2006}' | '\u{2008}'..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{205F}' | '\u{3000}')
}

/// `String.trim`: every char up to U+0020 off both ends.
pub fn java_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c <= ' ')
}

/// `String.isBlank`.
pub fn java_blank(s: &str) -> bool {
    s.chars().all(java_whitespace)
}

/// `Character.toUpperCase` / `toLowerCase`: one char to one char (a multi-char mapping keeps it).
fn upper1(c: char) -> char {
    let mut it = c.to_uppercase();
    match (it.next(), it.next()) {
        (Some(u), None) => u,
        _ => c,
    }
}
fn lower1(c: char) -> char {
    let mut it = c.to_lowercase();
    match (it.next(), it.next()) {
        (Some(u), None) => u,
        _ => c,
    }
}

/// `String.equalsIgnoreCase`.
pub fn java_eq_ignore_case(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    a.len() == b.len()
        && a.iter().zip(&b).all(|(&x, &y)| {
            x == y || upper1(x) == upper1(y) || lower1(upper1(x)) == lower1(upper1(y))
        })
}

/// `WindowsPath.compareTo`: char by char, upper-cased only where they differ, then by length.
pub fn win_path_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let (a, b): (Vec<u16>, Vec<u16>) = (a.encode_utf16().collect(), b.encode_utf16().collect());
    for (&x, &y) in a.iter().zip(&b) {
        if x != y {
            let up = |u: u16| char::from_u32(u as u32).map(upper1).map(|c| c as u32).unwrap_or(u as u32);
            let (ux, uy) = (up(x), up(y));
            if ux != uy {
                return ux.cmp(&uy);
            }
        }
    }
    a.len().cmp(&b.len())
}

/// `Math.round(double)`: floor(x + 0.5) computed exactly, saturating, NaN is 0.
pub fn java_round(x: f64) -> i64 {
    let f = x.floor();
    (if x - f >= 0.5 { f + 1.0 } else { f }) as i64
}

/// `Math.min` / `Math.max`: NaN wins, and -0.0 is below 0.0.
pub fn jmin(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { a } else { b }
    } else if a < b {
        a
    } else {
        b
    }
}
pub fn jmax(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_positive() { a } else { b }
    } else if a > b {
        a
    } else {
        b
    }
}

/// UTF-8 with bad bytes replaced, BOM dropped.
pub fn decode(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    text.strip_prefix('\u{FEFF}').unwrap_or(&text).to_string()
}

#[cfg(test)]
mod tests {

    #[test]
    fn stringify_is_java_simplejson() {
        let v = parse(r#"{"b":1,"a":[1.5,2.0,1e10,0.0001,-3,true,null,"q\"\\/\n\u0001é"],"b":2}"#).unwrap();
        // Duplicate key: first position, last value. 2.0 stays a Double; 1e10 and 1e-4 are written scientific.
        assert_eq!(stringify(&v), r#"{"b":2,"a":[1.5,2.0,1.0E10,1.0E-4,-3,true,null,"q\"\\/\n\u0001é"]}"#);
        assert_eq!(java_double(1234567.0), "1234567.0");
        assert_eq!(java_double(12345678.0), "1.2345678E7");
        assert_eq!(java_double(0.001), "0.001");
        assert_eq!(java_double(-0.0), "-0.0");
        let mut m = parse(r#"{"x":1,"y":2}"#).unwrap();
        m.put("x", J::Str("n".into()));
        m.put("z", J::Null);
        assert_eq!(stringify(&m), r#"{"x":"n","y":2,"z":null}"#);
    }
    use super::*;

    #[test]
    fn parses_like_simple_json() {
        let v = parse(" {\"a\": 1, \"b\": 1.5, \"a\": NaN, \"c\": [true, null, -Infinity], \"d\": \"\\u0041\\n\"} trailing").unwrap();
        let m = v.entries().unwrap();
        assert_eq!(m[0].0, "a");
        assert!(matches!(m[0].1, J::Double(d) if d.is_nan()));
        assert_eq!(m[1].1, J::Double(1.5));
        assert_eq!(v.get("d").and_then(J::str), Some("A\n"));
        assert_eq!(parse("12").unwrap(), J::Long(12));
        assert_eq!(parse("1e2").unwrap(), J::Double(100.0));
        assert_eq!(parse("{\"a\" 1}").unwrap_err(), "java.lang.IllegalStateException: Expected ':' at position 5");
        assert_eq!(parse("-").unwrap_err(), "java.lang.IllegalStateException: Invalid number at 0: -");
        assert_eq!(J::Long(4_294_967_297).int_value(), Some(1));
        assert_eq!(J::Double(1e20).int_value(), Some(i32::MAX));
    }

    #[test]
    fn java_helpers() {
        assert_eq!(java_round(0.49999999999999994), 0);
        assert_eq!(java_round(-2.5), -2);
        assert_eq!(java_round(2.5), 3);
        assert_eq!(java_round(f64::NAN), 0);
        assert!(jmin(f64::NAN, 1.0).is_nan());
        assert!(java_eq_ignore_case("1.8.9 PVP ", "1.8.9 pvp "));
        assert_eq!(win_path_cmp("a.zip", "B.zip"), std::cmp::Ordering::Less);
        assert!(java_blank(" \t"));
        assert!(!java_blank("\u{00A0}"));
    }
}
