// Port of KiCad 10.0.8 common/string_utils.cpp (EscapeString, UnescapeString, PrintableCharCount, EscapeHTML) and common/common.cpp (ExpandTextVars, ResolveTextVars).
const MAX_RESOLVE_DEPTH: i32 = 6;
pub(crate) const ESCAPED_DOLLAR: &str = "<<<ESC_DOLLAR:";
const ESCAPED_AT: &str = "<<<ESC_AT:";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EscapeContext {
    NetName,
    LibId,
    LegacyLibId,
    Ipc,
    QuotedStr,
    JsStr,
    Line,
    Filename,
    NoSpace,
    Csv,
}

fn push_hex_upper(out: &mut String, value: u32, min_digits: usize) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut buf = [0u8; 8];
    let mut at = buf.len();
    let mut v = value;
    loop {
        at -= 1;
        buf[at] = HEX[(v & 0xF) as usize];
        v >>= 4;
        if v == 0 && buf.len() - at >= min_digits {
            break;
        }
    }
    out.push_str(unsafe { std::str::from_utf8_unchecked(&buf[at..]) });
}

pub fn escape_string_into(out: &mut String, source: &str, context: EscapeContext) {
    use EscapeContext::*;
    if matches!(context, JsStr) && source.bytes().all(|b| b < 0x7F && !matches!(b, b'\'' | b'"' | b'\\' | b'(' | b')')) {
        out.push_str(source);
        return;
    }
    for c in source.chars() {
        match (context, c) {
            (NetName, '/') => out.push_str("{slash}"),
            (NetName, '\n' | '\r') => {}
            (LegacyLibId, '/') => out.push_str("{slash}"),
            (LibId | LegacyLibId, '\\') => out.push_str("{backslash}"),
            (LibId | LegacyLibId, '<') => out.push_str("{lt}"),
            (LibId | LegacyLibId, '>') => out.push_str("{gt}"),
            (LibId | LegacyLibId, ':') => out.push_str("{colon}"),
            (LibId | LegacyLibId, '"') => out.push_str("{dblquote}"),
            (LibId | LegacyLibId, '\n' | '\r') => {}
            (Ipc, '/') => out.push_str("{slash}"),
            (Ipc, ',') => out.push_str("{comma}"),
            (Ipc, '"') => out.push_str("{dblquote}"),
            (QuotedStr, '"') => out.push_str("{dblquote}"),
            (JsStr, c) if c as u32 >= 0x7F || matches!(c, '\'' | '"' | '\\' | '(' | ')') => {
                out.push_str("\\u");
                push_hex_upper(out, c as u32, 4);
            }
            (Line, '\n' | '\r') => out.push_str("{return}"),
            (Filename, '/') => out.push_str("{slash}"),
            (Filename, '\\') => out.push_str("{backslash}"),
            (Filename, '"') => out.push_str("{dblquote}"),
            (Filename, '<') => out.push_str("{lt}"),
            (Filename, '>') => out.push_str("{gt}"),
            (Filename, '|') => out.push_str("{bar}"),
            (Filename, ':') => out.push_str("{colon}"),
            (Filename, '\t') => out.push_str("{tab}"),
            (Filename, '\n' | '\r') => out.push_str("{return}"),
            (NoSpace, ' ') => out.push_str("{space}"),
            (Csv, ',') => out.push_str("{comma}"),
            (Csv, '\n' | '\r') => out.push_str("{return}"),
            (_, c) => out.push(c),
        }
    }
}

pub fn escape_string(source: &str, context: EscapeContext) -> String {
    let mut converted = String::with_capacity(source.len());
    escape_string_into(&mut converted, source, context);
    converted
}

fn push_unescaped(out: &mut String, token: &str) {
    if token.contains('{') {
        out.push_str(&unescape_string(token));
    } else {
        out.push_str(token);
    }
}

pub fn unescape_string(source: &str) -> String {
    if !source.contains('{') {
        return source.to_string();
    }
    let mut newbuf = String::with_capacity(source.len());
    let mut prev = '\0';
    let mut i = 0;
    while i < source.len() {
        if let Some(rel) = source[i..].find('{') {
            let brace = i + rel;
            if brace > i {
                let plain = &source[i..brace];
                newbuf.push_str(plain);
                prev = plain.chars().last().unwrap_or(prev);
                i = brace;
            }
        } else {
            newbuf.push_str(&source[i..]);
            break;
        }
        let token_start = i + 1;
        let mut depth = 1;
        let mut j = token_start;
        let mut terminated = false;
        while j < source.len() {
            match source.as_bytes()[j] {
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth <= 0 {
                        terminated = true;
                        break;
                    }
                }
                _ => {}
            }
            j += 1;
        }
        if !terminated {
            newbuf.push('{');
            push_unescaped(&mut newbuf, &source[token_start..]);
            break;
        }
        let token = &source[token_start..j];
        if matches!(prev, '$' | '~' | '^' | '_') {
            newbuf.push('{');
            push_unescaped(&mut newbuf, token);
            newbuf.push('}');
        } else {
            match token {
                "dblquote" => newbuf.push('"'),
                "quote" => newbuf.push('\''),
                "lt" => newbuf.push('<'),
                "gt" => newbuf.push('>'),
                "backslash" => newbuf.push('\\'),
                "slash" => newbuf.push('/'),
                "bar" => newbuf.push('|'),
                "comma" => newbuf.push(','),
                "colon" => newbuf.push(':'),
                "space" => newbuf.push(' '),
                "dollar" => newbuf.push('$'),
                "tab" => newbuf.push('\t'),
                "return" => newbuf.push('\n'),
                "brace" => newbuf.push('{'),
                _ => {
                    newbuf.push('{');
                    push_unescaped(&mut newbuf, token);
                    newbuf.push('}');
                }
            }
        }
        prev = '}';
        i = j + 1;
    }
    newbuf
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ExpandFlags {
    pub for_uri: bool,
    pub for_erc_drc: bool,
}

pub type Resolver<'a> = &'a dyn Fn(&mut String) -> bool;

fn starts_at(chars: &[char], position: usize, marker: &str) -> bool {
    let length = marker.chars().count();
    position + length <= chars.len() && chars[position..position + length].iter().copied().eq(marker.chars())
}

fn copy_marker_body(chars: &[char], i: &mut usize, target: &mut String) {
    let mut brace_count = 1;
    while *i < chars.len() && brace_count > 0 {
        if chars[*i] == '{' {
            brace_count += 1;
        } else if chars[*i] == '}' {
            brace_count -= 1;
        }
        target.push(chars[*i]);
        *i += 1;
    }
}

pub fn expand_text_vars(source: &str, resolver: Option<Resolver>, flags: ExpandFlags, depth: i32) -> String {
    let chars: Vec<char> = source.chars().collect();
    let source_len = chars.len();
    let mut newbuf = String::with_capacity(source.len());
    let mut i = 0;
    while i < source_len {
        let marker = [ESCAPED_DOLLAR, ESCAPED_AT].into_iter().find(|marker| starts_at(&chars, i, marker));
        if let Some(marker) = marker {
            newbuf.push_str(marker);
            i += marker.chars().count();
            copy_marker_body(&chars, &mut i, &mut newbuf);
            continue;
        }
        if chars[i] == '\\' && i + 1 < source_len && !flags.for_uri && matches!(chars[i + 1], '$' | '@') && i + 2 < source_len && chars[i + 2] == '{' {
            newbuf.push_str(if chars[i + 1] == '$' { ESCAPED_DOLLAR } else { ESCAPED_AT });
            i += 3;
            copy_marker_body(&chars, &mut i, &mut newbuf);
            continue;
        }
        if matches!(chars[i], '$' | '@') && i + 1 < source_len && chars[i + 1] == '{' {
            let is_math_expr = chars[i] == '@';
            let mut token = String::new();
            let mut brace_depth = 1;
            i += 2;
            while i < source_len {
                let marker = [ESCAPED_DOLLAR, ESCAPED_AT].into_iter().find(|marker| starts_at(&chars, i, marker));
                if let Some(marker) = marker {
                    token.push_str(marker);
                    i += marker.chars().count();
                    copy_marker_body(&chars, &mut i, &mut token);
                    continue;
                }
                if chars[i] == '{' {
                    brace_depth += 1;
                    token.push('{');
                } else if chars[i] == '}' {
                    brace_depth -= 1;
                    if brace_depth == 0 {
                        break;
                    }
                    token.push('}');
                } else {
                    token.push(chars[i]);
                }
                i += 1;
            }
            if token.is_empty() {
                i += 1;
                continue;
            }
            let has_nested = token.contains("${") || token.contains("@{");
            if is_math_expr {
                if has_nested && depth < MAX_RESOLVE_DEPTH {
                    token = expand_text_vars(&token, resolver, flags, depth + 1);
                }
                newbuf.push_str(&format!("@{{{token}}}"));
            } else {
                if has_nested && depth < MAX_RESOLVE_DEPTH {
                    token = expand_text_vars(&token, resolver, flags, depth + 1);
                }
                let diagnostic = ["ERC_WARNING", "ERC_ERROR", "DRC_WARNING", "DRC_ERROR"].iter().any(|prefix| token.starts_with(prefix));
                if !flags.for_erc_drc && diagnostic {
                } else if resolver.is_some_and(|resolve| resolve(&mut token)) {
                    newbuf.push_str(&token);
                } else {
                    newbuf.push_str(&format!("${{{token}}}"));
                }
            }
        } else {
            newbuf.push(chars[i]);
        }
        i += 1;
    }
    newbuf
}

pub fn resolve_text_vars(source: &str, resolver: Option<Resolver>, depth: &mut i32) -> String {
    let mut text = source.to_string();
    while (text.contains("${") || text.contains("@{")) && {
        *depth += 1;
        *depth <= MAX_RESOLVE_DEPTH
    } {
        text = expand_text_vars(&text, resolver, ExpandFlags::default(), 0);
        if text.contains("@{") {
            text = crate::text_eval::evaluate(&text);
        }
    }
    text
}

pub fn restore_escaped_markers_owned(text: String) -> String {
    if !text.contains("<<<ESC_") {
        return text;
    }
    let text = text.replace(ESCAPED_DOLLAR, "${");
    if text.contains(ESCAPED_AT) { text.replace(ESCAPED_AT, "@{") } else { text }
}

pub fn restore_escaped_markers(text: &str) -> String {
    if !text.contains("<<<ESC_") {
        return text.to_string();
    }
    restore_escaped_markers_owned(text.to_string())
}

pub fn printable_char_count(text: &str) -> i32 {
    let chars: Vec<char> = text.chars().collect();
    let mut char_count = 0;
    let mut overbar_depth = -1;
    let mut super_sub_depth = -1;
    let mut brace_nesting = 0;
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        let opens_brace = chars.get(i + 1) == Some(&'{');
        if ch == '\t' {
            i += 1;
            continue;
        } else if (ch == '^' || ch == '_') && super_sub_depth == -1 {
            if opens_brace {
                i += 2;
                super_sub_depth = brace_nesting;
                brace_nesting += 1;
                continue;
            }
        } else if ch == '~' && overbar_depth == -1 {
            if opens_brace {
                i += 2;
                overbar_depth = brace_nesting;
                brace_nesting += 1;
                continue;
            }
        } else if ch == '{' {
            brace_nesting += 1;
        } else if ch == '}' {
            if brace_nesting > 0 {
                brace_nesting -= 1;
            }
            if brace_nesting == super_sub_depth {
                super_sub_depth = -1;
                i += 1;
                continue;
            }
            if brace_nesting == overbar_depth {
                overbar_depth = -1;
                i += 1;
                continue;
            }
        }
        char_count += 1;
        i += 1;
    }
    char_count
}

pub fn escape_html(text: &str) -> String {
    let mut converted = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '"' => converted.push_str("&quot;"),
            '\'' => converted.push_str("&apos;"),
            '&' => converted.push_str("&amp;"),
            '<' => converted.push_str("&lt;"),
            '>' => converted.push_str("&gt;"),
            _ => converted.push(c),
        }
    }
    converted
}
