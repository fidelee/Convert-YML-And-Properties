//! Accommodate Maven resource filtering without expanding project properties.
use std::borrow::Cow;

// Use one Unicode character to preserve scanner columns. Exclude literal and
// escaped private-use characters so restoring '@' cannot corrupt user data.
fn unused_marker(input: &str) -> Result<char, String> {
    const FIRST: u32 = 0xe000;
    let mut used = vec![false; 0xf900 - FIRST as usize];
    let escapes = input.split('\\').skip(1).filter_map(|tail| {
        let digits = match tail.as_bytes().first()? {
            b'u' => tail.get(1..5)?,
            b'U' => tail.get(1..9)?,
            _ => return None,
        };
        char::from_u32(u32::from_str_radix(digits, 16).ok()?)
    });
    for c in input.chars().chain(escapes) {
        if let Some(slot) = used.get_mut((c as u32).wrapping_sub(FIRST) as usize) {
            *slot = true;
        }
    }
    used.iter()
        .position(|&b| !b)
        .and_then(|i| char::from_u32(FIRST + i as u32))
        .ok_or_else(|| "无法安全处理 Maven 占位符，未生成文件".to_owned())
}

// Only an initial '@' is forbidden by YAML. Mask it for a complete Maven
// token, leaving suffixes, comments, quotes and flow delimiters to the parser.
pub fn prepare(input: &str) -> Result<(Cow<'_, str>, Option<char>), String> {
    let mut marker = None;
    let mut out = String::new();
    let mut start = 0;
    for (i, _) in input.match_indices('@') {
        if i > 0
            && !matches!(
                input.as_bytes()[i - 1],
                b' ' | b'\t' | b'\n' | b'\r' | b'[' | b'{' | b',' | b':'
            )
        {
            continue;
        }
        let tail = &input[i + 1..];
        let len = tail
            .bytes()
            .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
            .count();
        if len == 0 || tail.as_bytes().get(len) != Some(&b'@') {
            continue;
        }
        let replacement = match marker {
            Some(c) => c,
            None => {
                let c = unused_marker(input)?;
                marker = Some(c);
                c
            }
        };
        out.push_str(&input[start..i]);
        out.push(replacement);
        start = i + 1;
    }
    if marker.is_none() {
        return Ok((Cow::Borrowed(input), None));
    }
    out.push_str(&input[start..]);
    Ok((Cow::Owned(out), marker))
}
