use crate::properties::{self, Entry};
use serde::Deserialize;
use std::collections::BTreeSet;
use std::fmt::Write;
use yaml_serde::{Deserializer, Mapping, Value};

pub struct Options {
    pub indent: usize,
    pub indices: bool,
    pub infer: bool,
}

const MAX_DEPTH: usize = 64;
const MAX_NODES: usize = 50_000;
const MAX_OUTPUT: usize = 8 * 1024 * 1024;

pub fn convert(input: &str, from_yaml: bool, opts: &Options) -> Result<String, String> {
    let input = input.strip_prefix('\u{feff}').unwrap_or(input);
    if input.len() > 1024 * 1024 {
        return Err("仅支持不超过 1 MiB 的配置文件".into());
    }
    if input.trim().is_empty() {
        return Err("配置文件为空".into());
    }
    let mut out = String::new();
    if from_yaml {
        let (yaml, marker) = crate::maven::prepare(input)?;
        for doc in Deserializer::from_str(&yaml) {
            let mut value = Value::deserialize(doc).map_err(|e| format!("YAML 解析失败，{e}"))?;
            if value.is_null() {
                continue;
            }
            if !value.is_mapping() {
                return Err("每份 YAML 文档的顶层都需要是键值映射".into());
            }
            resolve_merges(&mut value, 0)?;
            if !out.is_empty() {
                out.push_str("#---\n")
            }
            flatten(
                &value,
                String::new(),
                0,
                marker,
                &mut BTreeSet::new(),
                &mut out,
            )?;
        }
    } else {
        let mut root = Value::Mapping(Mapping::new());
        let mut budget = MAX_NODES;
        properties::parse(input, |entry| match entry {
            Entry::Document => {
                render_document(&root, opts, &mut out)?;
                root = Value::Mapping(Mapping::new());
                Ok(())
            }
            Entry::Pair(k, v) => insert(&mut root, &k, v, opts.indices, &mut budget),
        })?;
        render_document(&root, opts, &mut out)?;
    }
    if out.is_empty() {
        return Err("没有可以转换的配置项".into());
    }
    check_size(out.len())?;
    Ok(out)
}

fn check_size(size: usize) -> Result<(), String> {
    if size > MAX_OUTPUT {
        Err("转换结果超过 8 MiB".into())
    } else {
        Ok(())
    }
}

fn scalar(v: &Value, marker: Option<char>) -> Result<String, String> {
    match v {
        Value::String(s) => Ok(match marker {
            Some(ch) => s.replace(ch, "@"),
            None => s.clone(),
        }),
        Value::Number(n) => Ok(n.to_string()),
        Value::Bool(b) => Ok(b.to_string()),
        Value::Null => Ok("null".into()),
        _ => Err("不支持复杂键或自定义 YAML 标签".into()),
    }
}

// Resolve merge sources first. A top-down merge can copy an unresolved
// "<<" into its parent and give a later source priority over inherited keys.
fn resolve_merges(value: &mut Value, depth: usize) -> Result<(), String> {
    if depth > MAX_DEPTH {
        return Err("配置层级超过 64 层".into());
    }
    match value {
        Value::Mapping(map) => {
            for child in map.values_mut() {
                resolve_merges(child, depth + 1)?;
            }
            if map.contains_key("<<") {
                value
                    .apply_merge()
                    .map_err(|e| format!("YAML 合并失败，{e}"))?;
            }
        }
        Value::Sequence(items) => {
            for child in items {
                resolve_merges(child, depth + 1)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn flatten(
    value: &Value,
    path: String,
    depth: usize,
    marker: Option<char>,
    seen: &mut BTreeSet<String>,
    out: &mut String,
) -> Result<(), String> {
    if depth > MAX_DEPTH {
        return Err("配置层级超过 64 层".into());
    }
    match value {
        Value::Mapping(map) => {
            if map.is_empty() {
                return Err(format!("空映射无法表示为 Properties（{path}）"));
            }
            for (k, v) in map {
                let name = scalar(k, marker)?;
                if name.is_empty() {
                    return Err("不支持空键名".into());
                }
                let key = if depth == 0 {
                    name
                } else {
                    format!("{path}.{name}")
                };
                flatten(v, key, depth + 1, marker, seen, out)?;
            }
        }
        Value::Sequence(seq) => {
            if seq.is_empty() {
                return Err(format!("空数组无法表示为 Properties（{path}）"));
            }
            for (i, v) in seq.iter().enumerate() {
                flatten(v, format!("{path}[{i}]"), depth + 1, marker, seen, out)?
            }
        }
        _ => {
            if seen.len() >= MAX_NODES {
                return Err("配置项过多".into());
            }
            if !seen.insert(path.clone()) {
                return Err(format!("展开后存在重复键 {path}"));
            }
            properties::encode(out, &path, true);
            out.push('=');
            properties::encode(out, &scalar(value, marker)?, false);
            out.push('\n');
            check_size(out.len())?;
        }
    }
    Ok(())
}

enum Part<'a> {
    Key(&'a str),
    Index(usize),
}

fn index(s: &str) -> Result<Part<'_>, String> {
    match s.parse::<usize>() {
        Ok(i) if i < 10_000 => Ok(Part::Index(i)),
        _ => Err("数组下标应在 0 到 9999 之间".into()),
    }
}

fn path_parts(key: &str, indices: bool) -> Result<Vec<Part<'_>>, String> {
    let mut parts = Vec::new();
    // Bracketed Spring map keys may themselves contain dots.
    let mut bracket = false;
    for segment in key.split(|c| {
        match c {
            '[' => bracket = true,
            ']' => bracket = false,
            _ => {}
        }
        c == '.' && !bracket
    }) {
        if segment.is_empty() {
            return Err("键名包含空路径段".into());
        }
        let mut name = segment;
        let mut suffix = Vec::new();
        while let Some((prefix, num)) = name.strip_suffix(']').and_then(|s| s.rsplit_once('[')) {
            if num.is_empty() || !num.bytes().all(|b| b.is_ascii_digit()) || prefix.is_empty() {
                break;
            }
            suffix.push(index(num)?);
            if suffix.len() >= MAX_DEPTH {
                return Err("配置层级超过 64 层".into());
            }
            name = prefix;
        }
        if indices && !parts.is_empty() && name.bytes().all(|b| b.is_ascii_digit()) {
            parts.push(index(name)?);
        } else {
            parts.push(Part::Key(name))
        }
        parts.extend(suffix.into_iter().rev());
        if parts.len() > MAX_DEPTH {
            return Err("配置层级超过 64 层".into());
        }
    }
    Ok(parts)
}

fn charge(budget: &mut usize, n: usize) -> Result<(), String> {
    *budget = budget.checked_sub(n).ok_or("配置节点过多或数组过于稀疏")?;
    Ok(())
}

fn insert(
    mut node: &mut Value,
    key: &str,
    value: String,
    indices: bool,
    budget: &mut usize,
) -> Result<(), String> {
    for part in path_parts(key, indices)? {
        node = match part {
            Part::Key(k) => {
                if node.is_null() {
                    *node = Value::Mapping(Mapping::new())
                }
                let map = node
                    .as_mapping_mut()
                    .ok_or_else(|| format!("{key} 的父级不是映射"))?;
                if !map.contains_key(k) {
                    charge(budget, 1)?
                }
                map.entry(Value::String(k.into())).or_insert(Value::Null)
            }
            Part::Index(i) => {
                if node.is_null() {
                    *node = Value::Sequence(Vec::new())
                }
                let list = node
                    .as_sequence_mut()
                    .ok_or_else(|| format!("{key} 的父级不是数组"))?;
                if i >= list.len() {
                    charge(budget, i + 1 - list.len())?;
                    list.resize(i + 1, Value::Null)
                }
                &mut list[i]
            }
        }
    }
    if !node.is_null() {
        return Err(format!("键 {key} 重复或与子项冲突"));
    }
    *node = Value::String(value);
    Ok(())
}

// Only infer decimal numbers whose spelling survives parsing.
fn number(s: &str) -> bool {
    s.parse::<i64>().is_ok_and(|n| n.to_string() == s)
        || s.parse::<u64>().is_ok_and(|n| n.to_string() == s)
        || (s.contains('.')
            && s.parse::<f64>()
                .is_ok_and(|n| n.is_finite() && n.to_string() == s))
}

fn yaml_text(s: &str, infer: bool) -> String {
    if infer && (matches!(s, "true" | "false") || number(s)) {
        return s.to_owned();
    }
    let ambiguous = matches!(
        s.to_ascii_lowercase().as_str(),
        "null" | "true" | "false" | "on" | "off" | "yes" | "no" | "y" | "n" | "~" | ".nan" | ".inf"
    );
    if s.is_empty()
        || ambiguous
        || s.trim() != s
        || s.starts_with(|c: char| !c.is_alphabetic() && !matches!(c, '_' | '/' | '$'))
        || s.contains(": ")
        || s.ends_with(':')
        || s.contains(" #")
        || s.chars()
            .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}' | '\u{feff}'))
    {
        // JSON leaves DEL, C1 and Unicode line separators unescaped.
        let quoted = serde_json::to_string(s).unwrap();
        let mut escaped = String::with_capacity(quoted.len());
        for ch in quoted.chars() {
            match ch {
                '\u{007F}'..='\u{009F}' | '\u{2028}' | '\u{2029}' => {
                    write!(escaped, "\\u{:04X}", ch as u32).unwrap();
                }
                _ => escaped.push(ch),
            }
        }
        escaped
    } else {
        s.into()
    }
}

fn render_document(root: &Value, opts: &Options, out: &mut String) -> Result<(), String> {
    if matches!(root, Value::Mapping(map) if map.is_empty()) {
        return Ok(());
    }
    if !out.is_empty() {
        out.push_str("---\n");
    }
    render(root, 0, opts, out)
}

fn render(v: &Value, depth: usize, opts: &Options, out: &mut String) -> Result<(), String> {
    let pad = " ".repeat(depth * opts.indent);
    let mut emit = |label: &str, child: &Value| -> Result<(), String> {
        out.push_str(&pad);
        out.push_str(label);
        match child {
            Value::String(s) => {
                out.push(' ');
                out.push_str(&yaml_text(s, opts.infer));
                out.push('\n')
            }
            Value::Null => return Err("数组下标不连续，请从 0 开始逐项填写".into()),
            _ => {
                out.push('\n');
                render(child, depth + 1, opts, out)?
            }
        }
        check_size(out.len())
    };
    match v {
        Value::Mapping(m) if !m.is_empty() => {
            for (k, val) in m {
                let name = yaml_text(k.as_str().unwrap(), false);
                if name.chars().count() > 1024 {
                    return Err("YAML 键名超过 1024 个字符".into());
                }
                emit(&format!("{name}:"), val)?;
            }
        }
        Value::Sequence(a) => {
            for val in a {
                emit("-", val)?
            }
        }
        _ => return Err("Properties 文档没有配置项".into()),
    }
    Ok(())
}
