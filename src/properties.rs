//! Java Properties physical/logical lines, UTF-16 escapes and key separators.
use std::fmt::Write;

fn space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\x0c')
}

fn decode(s: &str) -> Result<String, String> {
    if !s.contains('\\') {
        return Ok(s.to_owned());
    }
    let mut chars = s.encode_utf16();
    let mut out = Vec::new();
    while let Some(ch) = chars.next() {
        if ch != 92 {
            out.push(ch);
            continue;
        }
        let Some(next) = chars.next() else { break };
        out.push(match next {
            116 => 9,
            110 => 10,
            114 => 13,
            102 => 12,
            117 => {
                let mut code = 0;
                for _ in 0..4 {
                    let digit = chars
                        .next()
                        .and_then(|n| char::from_u32(n.into()))
                        .and_then(|c| c.to_digit(16))
                        .ok_or("无效的 Unicode 转义，应为 \\uXXXX")?;
                    code = code * 16 + digit as u16;
                }
                code
            }
            _ => next,
        });
    }
    String::from_utf16(&out).map_err(|_| "Unicode 代理对不完整".into())
}

fn pair(line: &str) -> Result<(String, String), String> {
    let mut escaped = false;
    for (i, c) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
            continue;
        }
        if space(c) || matches!(c, '=' | ':') {
            let rest = line[i..].trim_start_matches(space);
            let val = rest
                .strip_prefix(['=', ':'])
                .unwrap_or(rest)
                .trim_start_matches(space);
            return Ok((decode(&line[..i])?, decode(val)?));
        }
    }
    Ok((decode(line)?, String::new()))
}

pub enum Entry {
    Document,
    Pair(String, String),
}

pub fn parse(
    text: &str,
    mut consume: impl FnMut(Entry) -> Result<(), String>,
) -> Result<(), String> {
    let mut logical = String::new();
    let mut continued = false;
    let mut start = 1;
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines = normalized.split('\n').enumerate().peekable();
    while let Some((number, raw)) = lines.next() {
        let line = raw.trim_start_matches(space);
        if !continued {
            start = number + 1;
            if matches!(raw, "#---" | "!---") {
                consume(Entry::Document)?;
                continue;
            }
            if line.is_empty() || line.starts_with(['#', '!']) {
                continue;
            }
        }
        logical.push_str(line);
        continued = line.bytes().rev().take_while(|b| *b == b'\\').count() % 2 == 1;
        if continued {
            logical.pop();
            if lines.peek().is_some() {
                continue;
            }
        }
        if !logical.is_empty() {
            pair(&logical)
                .and_then(|(k, v)| consume(Entry::Pair(k, v)))
                .map_err(|e| format!("Properties 第 {start} 行，{e}"))?;
            logical.clear();
        }
    }
    Ok(())
}

pub fn encode(out: &mut String, s: &str, key: bool) {
    for (i, c) in s.char_indices() {
        match c {
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\x0c' => out.push_str("\\f"),
            '\\' => out.push_str("\\\\"),
            ' ' if key || i == 0 => out.push_str("\\ "),
            '=' | ':' | '#' | '!' if key => {
                out.push('\\');
                out.push(c)
            }
            c if c.is_control() => write!(out, "\\u{:04X}", c as u32).unwrap(),
            c => out.push(c),
        }
    }
}
