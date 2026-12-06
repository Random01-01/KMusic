use std::borrow::Cow;

use serde::Serialize;
use tauri::Url;

pub const MAX_REPORTED_FINDINGS: usize = 32;
const MAX_TARGET_CHARS: usize = 96;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CssFindingSeverity {
    Blocked,
    Warning,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CssFindingKind {
    InsecureImport,
    RemoteImport,
    RemoteFont,
    InsecureUrl,
    DangerousScheme,
    LegacyActiveConstruct,
    ExternalUrl,
    NullByte,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CssFinding {
    pub severity: CssFindingSeverity,
    pub kind: CssFindingKind,
    pub line: usize,
    pub message: String,
    pub target: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct CssValidationReport {
    pub blocked_count: usize,
    pub warning_count: usize,
    pub findings: Vec<CssFinding>,
    pub truncated: bool,
}

impl CssValidationReport {
    fn record(
        &mut self,
        severity: CssFindingSeverity,
        kind: CssFindingKind,
        line: usize,
        message: impl Into<String>,
        target: Option<String>,
    ) {
        match severity {
            CssFindingSeverity::Blocked => self.blocked_count += 1,
            CssFindingSeverity::Warning => self.warning_count += 1,
        }

        if self.findings.len() < MAX_REPORTED_FINDINGS {
            self.findings.push(CssFinding {
                severity,
                kind,
                line,
                message: message.into(),
                target: target.and_then(|t| sanitize_target(&t)),
            });
        } else {
            self.truncated = true;
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SanitizedCss {
    pub css: String,
    pub report: CssValidationReport,
}

pub fn analyze_css(input: &str) -> CssValidationReport {
    sanitize_css(input).report
}

pub fn sanitize_css(input: &str) -> SanitizedCss {
    let mut report = CssValidationReport::default();
    let cleaned = strip_null_bytes(input, &mut report);
    let src = cleaned.as_ref();
    let bytes = src.as_bytes();
    let len = bytes.len();

    let mut out = String::with_capacity(len);
    let mut i = 0usize;
    let mut line = 1usize;
    let mut prev_cr = false;

    let mut brace_depth = 0usize;
    let mut font_face_depth: Option<usize> = None;
    let mut pending_font_face = false;
    let mut expecting_decl_name = false;
    let mut paren_depth = 0usize;
    let mut image_set_depths: Vec<usize> = Vec::new();

    while i < len {
        let b = bytes[i];

        if is_css_whitespace_byte(b) {
            let start = i;
            i += 1;
            while i < len && is_css_whitespace_byte(bytes[i]) {
                i += 1;
            }
            let slice = &src[start..i];
            update_line_tracking(&mut line, &mut prev_cr, slice);
            out.push_str(slice);
            continue;
        }

        if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            let end = scan_comment_end(bytes, i);
            let slice = &src[i..end];
            update_line_tracking(&mut line, &mut prev_cr, slice);
            out.push_str(slice);
            i = end;
            continue;
        }

        if b == b'"' || b == b'\'' {
            let token_line = line;
            let (end, decoded, _closed) = scan_string(src, i);
            let slice = &src[i..end];
            let in_image_set = image_set_depths.last().copied() == Some(paren_depth);

            if in_image_set {
                match classify_url(&decoded, font_face_depth.is_some()) {
                    UrlVerdict::Allow => out.push_str(slice),
                    UrlVerdict::Warn(kind, msg, target) => {
                        report.record(CssFindingSeverity::Warning, kind, token_line, msg, target);
                        out.push_str(slice);
                    }
                    UrlVerdict::Block(kind, msg, target) => {
                        report.record(CssFindingSeverity::Blocked, kind, token_line, msg, target);
                        out.push_str("\"about:invalid\"");
                    }
                }
            } else {
                out.push_str(slice);
            }

            update_line_tracking(&mut line, &mut prev_cr, slice);
            expecting_decl_name = false;
            i = end;
            continue;
        }

        if b == b'@' {
            let token_line = line;
            if let Some((ident_end, ident)) = scan_ident(src, i + 1) {
                if ident.eq_ignore_ascii_case("import") {
                    let rule_end = scan_at_import_end(bytes, ident_end);
                    let rule_slice = &src[i..rule_end];
                    let args_slice = &src[ident_end..rule_end];
                    let (kind, msg, target, replacement) = classify_at_import(args_slice);
                    report.record(CssFindingSeverity::Blocked, kind, token_line, msg, target);
                    out.push_str(replacement);
                    update_line_tracking(&mut line, &mut prev_cr, rule_slice);
                    expecting_decl_name = brace_depth > 0;
                    i = rule_end;
                    continue;
                }

                if ident.eq_ignore_ascii_case("font-face") {
                    pending_font_face = true;
                }

                let slice = &src[i..ident_end];
                update_line_tracking(&mut line, &mut prev_cr, slice);
                out.push_str(slice);
                expecting_decl_name = false;
                i = ident_end;
                continue;
            }

            update_line_tracking(&mut line, &mut prev_cr, "@");
            out.push('@');
            expecting_decl_name = false;
            i += 1;
            continue;
        }

        if b == b'{' {
            brace_depth += 1;
            if pending_font_face {
                font_face_depth = Some(brace_depth);
                pending_font_face = false;
            }
            expecting_decl_name = true;
            paren_depth = 0;
            image_set_depths.clear();
            update_line_tracking(&mut line, &mut prev_cr, "{");
            out.push('{');
            i += 1;
            continue;
        }

        if b == b'}' {
            brace_depth = brace_depth.saturating_sub(1);
            pending_font_face = false;
            if let Some(fd) = font_face_depth {
                if brace_depth < fd {
                    font_face_depth = None;
                }
            }
            expecting_decl_name = brace_depth > 0;
            paren_depth = 0;
            image_set_depths.clear();
            update_line_tracking(&mut line, &mut prev_cr, "}");
            out.push('}');
            i += 1;
            continue;
        }

        if b == b';' {
            pending_font_face = false;
            expecting_decl_name = brace_depth > 0;
            paren_depth = 0;
            image_set_depths.clear();
            update_line_tracking(&mut line, &mut prev_cr, ";");
            out.push(';');
            i += 1;
            continue;
        }

        if b == b':' {
            expecting_decl_name = false;
            update_line_tracking(&mut line, &mut prev_cr, ":");
            out.push(':');
            i += 1;
            continue;
        }

        if b == b'(' {
            paren_depth += 1;
            expecting_decl_name = false;
            update_line_tracking(&mut line, &mut prev_cr, "(");
            out.push('(');
            i += 1;
            continue;
        }

        if b == b')' {
            if image_set_depths.last().copied() == Some(paren_depth) {
                image_set_depths.pop();
            }
            paren_depth = paren_depth.saturating_sub(1);
            expecting_decl_name = false;
            update_line_tracking(&mut line, &mut prev_cr, ")");
            out.push(')');
            i += 1;
            continue;
        }

        if b.is_ascii_digit() || (b == b'.' && i + 1 < len && bytes[i + 1].is_ascii_digit()) {
            let end = scan_number_or_dimension(src, i);
            let slice = &src[i..end];
            update_line_tracking(&mut line, &mut prev_cr, slice);
            out.push_str(slice);
            expecting_decl_name = false;
            i = end;
            continue;
        }

        if let Some((ident_end, ident)) = scan_ident(src, i) {
            let token_line = line;
            let followed_by_paren = ident_end < len && bytes[ident_end] == b'(';

            if followed_by_paren
                && (ident.eq_ignore_ascii_case("url") || ident.eq_ignore_ascii_case("src"))
            {
                let (fn_end, raw_url) = scan_url_function_arg(src, ident_end + 1);
                let slice = &src[i..fn_end];
                match classify_url(&raw_url, font_face_depth.is_some()) {
                    UrlVerdict::Allow => out.push_str(slice),
                    UrlVerdict::Warn(kind, msg, target) => {
                        report.record(CssFindingSeverity::Warning, kind, token_line, msg, target);
                        out.push_str(slice);
                    }
                    UrlVerdict::Block(kind, msg, target) => {
                        report.record(CssFindingSeverity::Blocked, kind, token_line, msg, target);
                        out.push_str("url(\"about:invalid\")");
                    }
                }
                update_line_tracking(&mut line, &mut prev_cr, slice);
                expecting_decl_name = false;
                i = fn_end;
                continue;
            }

            if followed_by_paren && ident.eq_ignore_ascii_case("expression") {
                let fn_end = scan_balanced_parens_end(bytes, ident_end + 1);
                let slice = &src[i..fn_end];
                report.record(
                    CssFindingSeverity::Blocked,
                    CssFindingKind::LegacyActiveConstruct,
                    token_line,
                    "Legacy CSS expression() is blocked",
                    None,
                );
                out.push_str("/* [kmusic blocked: expression()] */");
                update_line_tracking(&mut line, &mut prev_cr, slice);
                expecting_decl_name = false;
                i = fn_end;
                continue;
            }

            if followed_by_paren
                && (ident.eq_ignore_ascii_case("image-set")
                    || ident.eq_ignore_ascii_case("-webkit-image-set"))
            {
                let slice = &src[i..ident_end + 1];
                update_line_tracking(&mut line, &mut prev_cr, slice);
                out.push_str(slice);
                paren_depth += 1;
                image_set_depths.push(paren_depth);
                expecting_decl_name = false;
                i = ident_end + 1;
                continue;
            }

            if expecting_decl_name && brace_depth > 0 {
                let lower = ident.to_ascii_lowercase();
                if (lower == "behavior" || lower == "-moz-binding")
                    && is_followed_by_colon(bytes, ident_end)
                {
                    let decl_end = scan_declaration_end(bytes, ident_end);
                    let slice = &src[i..decl_end];
                    report.record(
                        CssFindingSeverity::Blocked,
                        CssFindingKind::LegacyActiveConstruct,
                        token_line,
                        format!("Legacy active CSS property '{lower}' is blocked"),
                        Some(lower.clone()),
                    );
                    out.push_str(&format!("/* [kmusic blocked: {lower}] */"));
                    update_line_tracking(&mut line, &mut prev_cr, slice);
                    expecting_decl_name = true;
                    i = decl_end;
                    continue;
                }
            }

            let slice = &src[i..ident_end];
            update_line_tracking(&mut line, &mut prev_cr, slice);
            out.push_str(slice);
            expecting_decl_name = false;
            i = ident_end;
            continue;
        }

        let ch_len = src[i..].chars().next().map_or(1, char::len_utf8);
        let slice = &src[i..i + ch_len];
        update_line_tracking(&mut line, &mut prev_cr, slice);
        out.push_str(slice);
        expecting_decl_name = false;
        i += ch_len;
    }

    SanitizedCss { css: out, report }
}

fn strip_null_bytes<'a>(input: &'a str, report: &mut CssValidationReport) -> Cow<'a, str> {
    if !input.contains('\0') {
        return Cow::Borrowed(input);
    }

    let mut out = String::with_capacity(input.len());
    let mut line = 1usize;
    let mut prev_cr = false;

    for ch in input.chars() {
        if ch == '\0' {
            report.record(
                CssFindingSeverity::Blocked,
                CssFindingKind::NullByte,
                line,
                "Removed invalid NUL byte from CSS",
                None,
            );
            prev_cr = false;
            continue;
        }

        if ch == '\r' {
            line += 1;
            prev_cr = true;
        } else if ch == '\n' {
            if !prev_cr {
                line += 1;
            }
            prev_cr = false;
        } else {
            prev_cr = false;
        }

        out.push(ch);
    }

    Cow::Owned(out)
}

fn update_line_tracking(line: &mut usize, prev_cr: &mut bool, slice: &str) {
    for b in slice.bytes() {
        if b == b'\r' {
            *line += 1;
            *prev_cr = true;
        } else if b == b'\n' {
            if !*prev_cr {
                *line += 1;
            }
            *prev_cr = false;
        } else {
            *prev_cr = false;
        }
    }
}

fn is_css_whitespace_byte(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0c)
}

fn is_css_newline_byte(b: u8) -> bool {
    matches!(b, b'\n' | b'\r' | 0x0c)
}

fn is_ident_start_char(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ch == '_' || !ch.is_ascii()
}

fn is_ident_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' || !ch.is_ascii()
}

fn starts_valid_escape(src: &str, idx: usize) -> bool {
    let bytes = src.as_bytes();
    if idx >= bytes.len() || bytes[idx] != b'\\' {
        return false;
    }
    if idx + 1 >= bytes.len() {
        return false;
    }
    !is_css_newline_byte(bytes[idx + 1])
}

fn decode_css_escape(src: &str, backslash_idx: usize) -> (usize, Option<char>) {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let pos = backslash_idx + 1;
    if pos >= len {
        return (len, Some('\u{FFFD}'));
    }

    if bytes[pos] == b'\r' && pos + 1 < len && bytes[pos + 1] == b'\n' {
        return (pos + 2, None);
    }
    if is_css_newline_byte(bytes[pos]) {
        return (pos + 1, None);
    }

    if bytes[pos].is_ascii_hexdigit() {
        let mut hex_end = pos;
        while hex_end < len && hex_end - pos < 6 && bytes[hex_end].is_ascii_hexdigit() {
            hex_end += 1;
        }
        let val = u32::from_str_radix(&src[pos..hex_end], 16).unwrap_or(0);
        let mut next = hex_end;
        if next < len && is_css_whitespace_byte(bytes[next]) {
            if bytes[next] == b'\r' && next + 1 < len && bytes[next + 1] == b'\n' {
                next += 2;
            } else {
                next += 1;
            }
        }
        let decoded = if val == 0 || val > 0x10_FFFF || (0xD800..=0xDFFF).contains(&val) {
            '\u{FFFD}'
        } else {
            char::from_u32(val).unwrap_or('\u{FFFD}')
        };
        return (next, Some(decoded));
    }

    let ch = src[pos..].chars().next().unwrap_or('\u{FFFD}');
    (pos + ch.len_utf8(), Some(ch))
}

fn scan_ident(src: &str, start: usize) -> Option<(usize, String)> {
    let len = src.len();
    if start >= len {
        return None;
    }

    let mut i = start;
    let mut out = String::new();
    let bytes = src.as_bytes();

    if bytes[i] == b'-' {
        if i + 1 >= len {
            return None;
        }
        let next_ch = src[i + 1..].chars().next()?;
        if next_ch == '-' || is_ident_start_char(next_ch) || starts_valid_escape(src, i + 1) {
            out.push('-');
            i += 1;
            if next_ch == '-' {
                out.push('-');
                i += 1;
            } else if starts_valid_escape(src, i) {
                let (next, decoded) = decode_css_escape(src, i);
                if let Some(ch) = decoded {
                    out.push(ch);
                }
                i = next;
            } else {
                out.push(next_ch);
                i += next_ch.len_utf8();
            }
        } else {
            return None;
        }
    } else if starts_valid_escape(src, i) {
        let (next, decoded) = decode_css_escape(src, i);
        if let Some(ch) = decoded {
            out.push(ch);
        }
        i = next;
    } else {
        let ch = src[i..].chars().next()?;
        if !is_ident_start_char(ch) {
            return None;
        }
        out.push(ch);
        i += ch.len_utf8();
    }

    while i < len {
        if starts_valid_escape(src, i) {
            let (next, decoded) = decode_css_escape(src, i);
            if let Some(ch) = decoded {
                out.push(ch);
            }
            i = next;
            continue;
        }
        let ch = match src[i..].chars().next() {
            Some(c) => c,
            None => break,
        };
        if is_ident_char(ch) {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    Some((i, out))
}

fn scan_comment_end(bytes: &[u8], start: usize) -> usize {
    let len = bytes.len();
    let mut i = start + 2;
    while i + 1 < len {
        if bytes[i] == b'*' && bytes[i + 1] == b'/' {
            return i + 2;
        }
        i += 1;
    }
    len
}

fn scan_string(src: &str, start: usize) -> (usize, String, bool) {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let quote = bytes[start];
    let mut i = start + 1;
    let mut decoded = String::new();

    while i < len {
        let b = bytes[i];
        if b == quote {
            return (i + 1, decoded, true);
        }
        if b == b'\\' {
            let (next, ch) = decode_css_escape(src, i);
            if let Some(c) = ch {
                decoded.push(c);
            }
            i = next;
            continue;
        }
        if is_css_newline_byte(b) {
            return (i, decoded, false);
        }
        let ch = src[i..].chars().next().unwrap_or('\u{FFFD}');
        decoded.push(ch);
        i += ch.len_utf8();
    }

    (len, decoded, false)
}

fn scan_number_or_dimension(src: &str, start: usize) -> usize {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut i = start;

    while i < len && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i < len && bytes[i] == b'.' && i + 1 < len && bytes[i + 1].is_ascii_digit() {
        i += 1;
        while i < len && bytes[i].is_ascii_digit() {
            i += 1;
        }
    }
    if i < len && bytes[i] == b'%' {
        return i + 1;
    }
    if let Some((unit_end, _)) = scan_ident(src, i) {
        return unit_end;
    }
    i
}

fn skip_ws_and_comments(bytes: &[u8], mut i: usize) -> usize {
    let len = bytes.len();
    while i < len {
        if is_css_whitespace_byte(bytes[i]) {
            i += 1;
        } else if bytes[i] == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            i = scan_comment_end(bytes, i);
        } else {
            break;
        }
    }
    i
}

fn is_followed_by_colon(bytes: &[u8], idx: usize) -> bool {
    let next = skip_ws_and_comments(bytes, idx);
    next < bytes.len() && bytes[next] == b':'
}

fn scan_balanced_parens_end(bytes: &[u8], start: usize) -> usize {
    let len = bytes.len();
    let mut i = start;
    let mut depth = 1usize;

    while i < len && depth > 0 {
        let b = bytes[i];
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            i = scan_comment_end(bytes, i);
        } else if b == b'"' || b == b'\'' {
            i = skip_string_raw(bytes, i);
        } else if b == b'\\' && i + 1 < len {
            i += 2;
        } else if b == b'(' {
            depth += 1;
            i += 1;
        } else if b == b')' {
            depth -= 1;
            i += 1;
        } else {
            i += 1;
        }
    }

    i
}

fn skip_string_raw(bytes: &[u8], start: usize) -> usize {
    let len = bytes.len();
    let quote = bytes[start];
    let mut i = start + 1;
    while i < len {
        let b = bytes[i];
        if b == quote {
            return i + 1;
        }
        if b == b'\\' {
            if i + 2 < len && bytes[i + 1] == b'\r' && bytes[i + 2] == b'\n' {
                i += 3;
            } else {
                i = (i + 2).min(len);
            }
            continue;
        }
        if is_css_newline_byte(b) {
            return i;
        }
        i += 1;
    }
    len
}

fn scan_at_import_end(bytes: &[u8], start: usize) -> usize {
    let len = bytes.len();
    let mut i = start;
    let mut paren_depth = 0usize;

    while i < len {
        let b = bytes[i];
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            i = scan_comment_end(bytes, i);
            continue;
        }
        if b == b'"' || b == b'\'' {
            i = skip_string_raw(bytes, i);
            continue;
        }
        if b == b'\\' && i + 1 < len {
            i += 2;
            continue;
        }
        if b == b'(' {
            paren_depth += 1;
            i += 1;
            continue;
        }
        if b == b')' {
            paren_depth = paren_depth.saturating_sub(1);
            i += 1;
            continue;
        }
        if paren_depth == 0 {
            if b == b';' {
                return i + 1;
            }
            if b == b'{' || b == b'}' {
                return i;
            }
        }
        i += 1;
    }

    len
}

fn scan_declaration_end(bytes: &[u8], start: usize) -> usize {
    let len = bytes.len();
    let mut i = start;
    let mut paren_depth = 0usize;

    while i < len {
        let b = bytes[i];
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            i = scan_comment_end(bytes, i);
            continue;
        }
        if b == b'"' || b == b'\'' {
            i = skip_string_raw(bytes, i);
            continue;
        }
        if b == b'\\' && i + 1 < len {
            i += 2;
            continue;
        }
        if b == b'(' {
            paren_depth += 1;
            i += 1;
            continue;
        }
        if b == b')' {
            paren_depth = paren_depth.saturating_sub(1);
            i += 1;
            continue;
        }
        if paren_depth == 0 {
            if b == b';' {
                return i + 1;
            }
            if b == b'}' {
                return i;
            }
        }
        i += 1;
    }

    len
}

fn scan_unclosed_url_end(bytes: &[u8], start: usize) -> usize {
    let len = bytes.len();
    let mut i = start;
    while i < len {
        let b = bytes[i];
        if b == b')' {
            return i + 1;
        }
        if b == b';' || b == b'}' {
            return i;
        }
        i += 1;
    }
    len
}

fn scan_url_function_arg(src: &str, arg_start: usize) -> (usize, String) {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let pos = skip_ws_and_comments(bytes, arg_start);
    if pos >= len {
        return (len, String::new());
    }

    if bytes[pos] == b'"' || bytes[pos] == b'\'' {
        let (str_end, decoded, closed) = scan_string(src, pos);
        let close_end = if closed {
            scan_balanced_parens_end(bytes, str_end)
        } else {
            scan_unclosed_url_end(bytes, str_end)
        };
        return (close_end, decoded);
    }

    let mut i = pos;
    let mut paren_depth = 1usize;
    let mut decoded = String::new();
    while i < len {
        let b = bytes[i];
        if b == b'(' {
            paren_depth += 1;
            decoded.push('(');
            i += 1;
            continue;
        }
        if b == b')' {
            paren_depth -= 1;
            if paren_depth == 0 {
                return (i + 1, decoded);
            }
            decoded.push(')');
            i += 1;
            continue;
        }
        if paren_depth == 1 && is_css_whitespace_byte(b) {
            let after_ws = skip_ws_and_comments(bytes, i);
            if after_ws < len && bytes[after_ws] == b')' {
                return (after_ws + 1, decoded);
            }
            let close_end = scan_unclosed_url_end(bytes, i);
            return (close_end, decoded);
        }
        if b == b'\\' {
            let (next, ch) = decode_css_escape(src, i);
            if let Some(c) = ch {
                decoded.push(c);
            }
            i = next;
            continue;
        }
        let ch = src[i..].chars().next().unwrap_or('\u{FFFD}');
        decoded.push(ch);
        i += ch.len_utf8();
    }

    (len, decoded)
}

fn classify_at_import(args_slice: &str) -> (CssFindingKind, String, Option<String>, &'static str) {
    let bytes = args_slice.as_bytes();
    let pos = skip_ws_and_comments(bytes, 0);
    let raw_target = if pos < bytes.len() && (bytes[pos] == b'"' || bytes[pos] == b'\'') {
        let (_, decoded, _) = scan_string(args_slice, pos);
        Some(decoded)
    } else if let Some((ident_end, ident)) = scan_ident(args_slice, pos) {
        if ident.eq_ignore_ascii_case("url") && ident_end < bytes.len() && bytes[ident_end] == b'('
        {
            let (_, decoded) = scan_url_function_arg(args_slice, ident_end + 1);
            Some(decoded)
        } else {
            None
        }
    } else {
        None
    };

    let Some(raw) = raw_target else {
        return (
            CssFindingKind::InsecureImport,
            "Blocked @import rule".into(),
            None,
            "/* [kmusic blocked: insecure @import] */",
        );
    };

    let preprocessed = preprocess_url(&raw);
    if !preprocessed.is_empty() && !preprocessed.starts_with("//") {
        if let Ok(parsed) = Url::parse(&preprocessed) {
            if parsed.scheme() == "https" && parsed.host_str().is_some() {
                return (
                    CssFindingKind::RemoteImport,
                    "Blocked remote @import stylesheet".into(),
                    Some(preprocessed),
                    "/* [kmusic blocked: remote @import] */",
                );
            }
        }
    }

    let target = if preprocessed.is_empty() { None } else { Some(preprocessed) };
    (
        CssFindingKind::InsecureImport,
        "Blocked insecure or disallowed @import rule".into(),
        target,
        "/* [kmusic blocked: insecure @import] */",
    )
}

enum UrlVerdict {
    Allow,
    Warn(CssFindingKind, String, Option<String>),
    Block(CssFindingKind, String, Option<String>),
}

fn preprocess_url(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if matches!(ch, '\t' | '\r' | '\n') {
            continue;
        }
        out.push(ch);
    }
    out.trim().to_string()
}

fn extract_scheme(url: &str) -> Option<String> {
    let colon = url.find(':')?;
    let prefix = &url[..colon];
    let mut chars = prefix.chars();
    let first = chars.next()?;
    if !first.is_ascii_alphabetic() {
        return None;
    }
    if chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-')) {
        Some(prefix.to_ascii_lowercase())
    } else {
        None
    }
}

fn is_allowed_data_image_mime(mime: &str) -> bool {
    matches!(
        mime,
        "image/png" | "image/jpeg" | "image/jpg" | "image/webp" | "image/gif" | "image/avif"
    )
}

fn is_allowed_data_font_mime(mime: &str) -> bool {
    matches!(
        mime,
        "font/woff2"
            | "font/woff"
            | "font/ttf"
            | "font/otf"
            | "application/font-woff"
            | "application/font-woff2"
            | "application/x-font-woff"
            | "application/x-font-ttf"
            | "application/vnd.ms-fontobject"
    )
}

fn parse_data_mime(preprocessed: &str) -> Option<String> {
    let colon = preprocessed.find(':')?;
    let after_colon = &preprocessed[colon + 1..];
    let comma = after_colon.find(',')?;
    let meta = &after_colon[..comma];
    let media_type = meta.split(';').next().unwrap_or("");
    let normalized: String = media_type
        .chars()
        .filter(|c| !c.is_ascii_whitespace())
        .collect::<String>()
        .to_ascii_lowercase();
    Some(normalized)
}

fn classify_url(raw: &str, in_font_face: bool) -> UrlVerdict {
    let preprocessed = preprocess_url(raw);
    if preprocessed.is_empty() || preprocessed.starts_with('#') {
        return UrlVerdict::Allow;
    }

    if preprocessed.starts_with("//") {
        return UrlVerdict::Block(
            CssFindingKind::InsecureUrl,
            "Blocked protocol-relative URL (//)".into(),
            Some(preprocessed),
        );
    }

    let Some(scheme) = extract_scheme(&preprocessed) else {
        return UrlVerdict::Allow;
    };

    match scheme.as_str() {
        "https" => {
            let Ok(parsed) = Url::parse(&preprocessed) else {
                return UrlVerdict::Block(
                    CssFindingKind::InsecureUrl,
                    "Blocked malformed HTTPS URL".into(),
                    Some(preprocessed),
                );
            };
            let Some(host) = parsed.host_str() else {
                return UrlVerdict::Block(
                    CssFindingKind::InsecureUrl,
                    "Blocked HTTPS URL without host".into(),
                    Some(preprocessed),
                );
            };
            if in_font_face {
                return UrlVerdict::Block(
                    CssFindingKind::RemoteFont,
                    "Blocked remote @font-face font URL".into(),
                    Some(host.to_string()),
                );
            }
            if host.eq_ignore_ascii_case("music.youtube.com") {
                UrlVerdict::Allow
            } else {
                UrlVerdict::Warn(
                    CssFindingKind::ExternalUrl,
                    "External HTTPS resource referenced by CSS".into(),
                    Some(host.to_string()),
                )
            }
        }
        "http" => {
            let target = Url::parse(&preprocessed)
                .ok()
                .and_then(|u| u.host_str().map(str::to_string))
                .unwrap_or(preprocessed);
            UrlVerdict::Block(
                CssFindingKind::InsecureUrl,
                "Blocked insecure HTTP URL".into(),
                Some(target),
            )
        }
        "data" => {
            let Some(mime) = parse_data_mime(&preprocessed) else {
                return UrlVerdict::Block(
                    CssFindingKind::DangerousScheme,
                    "Blocked malformed data: URI".into(),
                    Some("data:".into()),
                );
            };
            let allowed = if in_font_face {
                is_allowed_data_font_mime(&mime)
            } else {
                is_allowed_data_image_mime(&mime)
            };
            if allowed {
                UrlVerdict::Allow
            } else {
                let shown = if mime.is_empty() {
                    "data:text/plain".to_string()
                } else {
                    format!("data:{mime}")
                };
                UrlVerdict::Block(
                    CssFindingKind::DangerousScheme,
                    format!("Blocked disallowed data: URI MIME type ({shown})"),
                    Some(shown),
                )
            }
        }
        other => UrlVerdict::Block(
            CssFindingKind::DangerousScheme,
            format!("Blocked disallowed URL scheme '{other}:'"),
            Some(format!("{other}:")),
        ),
    }
}

fn sanitize_target(raw: &str) -> Option<String> {
    let mut cleaned = String::new();
    let mut prev_space = true;
    let mut count = 0usize;
    let mut truncated = false;

    for ch in raw.chars() {
        if ch.is_control() || ch.is_whitespace() {
            if !prev_space {
                if count >= MAX_TARGET_CHARS {
                    truncated = true;
                    break;
                }
                cleaned.push(' ');
                count += 1;
                prev_space = true;
            }
        } else {
            if count >= MAX_TARGET_CHARS {
                truncated = true;
                break;
            }
            cleaned.push(ch);
            count += 1;
            prev_space = false;
        }
    }

    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        return None;
    }
    if truncated {
        Some(format!("{trimmed}..."))
    } else {
        Some(trimmed.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_themes_and_presets_are_clean_and_unchanged() {
        let clean = include_str!("../themes/kmusic-clean.css");
        let daylight = include_str!("../themes/kmusic-daylight.css");
        let limusic = include_str!("../themes/kmusic-limusic.css");
        let amoled = include_str!("../themes/midnight-amoled.css");

        for css in [clean, daylight, limusic, amoled] {
            let res = sanitize_css(css);
            assert_eq!(res.report.blocked_count, 0);
            assert_eq!(res.report.warning_count, 0);
            assert!(res.report.findings.is_empty());
            assert_eq!(res.css, css);
        }

        for preset in crate::presets::PRESETS {
            let res = sanitize_css(preset.css);
            assert_eq!(res.report.blocked_count, 0, "preset {}", preset.id);
            assert_eq!(res.report.warning_count, 0, "preset {}", preset.id);
            assert_eq!(res.css, preset.css, "preset {}", preset.id);
        }
    }

    #[test]
    fn blocks_all_import_variants_and_escapes() {
        let css = concat!(
            "@import url(\"http://evil.com/a.css\");\n",
            "@import \"//evil.com/b.css\";\n",
            "@import url(https://fonts.googleapis.com/css2?family=Inter);\n",
            "@import \"data:text/css,body{}\";\n",
            "@import url(file:///C:/Windows/win.ini);\n",
            "@import /* comment */ url( 'https://cdn.example.com/c.css' ) screen;\n",
            "@\\69mport \"https://escaped.example.com/d.css\";\n",
            "body { color: #fff; }\n",
            "@import \"http://no-semicolon.example/e.css\"",
        );
        let res = sanitize_css(css);
        assert_eq!(res.report.blocked_count, 8);
        assert_eq!(res.report.warning_count, 0);
        assert!(res.css.contains("/* [kmusic blocked: insecure @import] */"));
        assert!(res.css.contains("/* [kmusic blocked: remote @import] */"));
        assert!(!res.css.contains("@\\69mport"));
        assert!(!res.css.contains("evil.com"));
        assert!(!res.css.contains("fonts.googleapis.com"));
        assert!(!res.css.contains("data:text/css"));
        assert!(!res.css.contains("win.ini"));
        assert!(!res.css.contains("cdn.example.com"));
        assert!(!res.css.contains("escaped.example.com"));
        assert!(!res.css.contains("no-semicolon.example"));
        assert!(res.css.contains("body { color: #fff; }"));
        assert_eq!(res.report.findings[0].kind, CssFindingKind::InsecureImport);
        assert_eq!(res.report.findings[0].line, 1);
        assert_eq!(res.report.findings[2].kind, CssFindingKind::RemoteImport);
        assert_eq!(res.report.findings[2].line, 3);
        assert_eq!(res.report.findings[6].kind, CssFindingKind::RemoteImport);
        assert_eq!(res.report.findings[6].line, 7);
    }

    #[test]
    fn blocks_remote_and_insecure_fonts_but_allows_local_and_font_data_uris() {
        let css = concat!(
            "@font-face { font-family: A; src: url('https://fonts.gstatic.com/a.woff2'); }\n",
            "@font-face { font-family: B; src: url('http://evil.com/b.woff2'); }\n",
            "@font-face { font-family: C; src: local('Segoe UI'), url(data:font/woff2;base64,AAAA); }\n",
            "@font-face { font-family: D; src: url('data:text/html,<script>'); }\n",
            "@media screen { @\\66ont-face { src: src('https://cdn.test/e.woff2'); } }\n",
            "body { background: url('https://cdn.example.com/bg.png'); }\n",
        );
        let res = sanitize_css(css);
        assert_eq!(res.report.blocked_count, 4);
        assert_eq!(res.report.warning_count, 1);
        assert_eq!(res.report.findings[0].kind, CssFindingKind::RemoteFont);
        assert_eq!(res.report.findings[1].kind, CssFindingKind::InsecureUrl);
        assert_eq!(res.report.findings[2].kind, CssFindingKind::DangerousScheme);
        assert_eq!(res.report.findings[3].kind, CssFindingKind::RemoteFont);
        assert_eq!(res.report.findings[4].kind, CssFindingKind::ExternalUrl);
        assert!(res.css.contains("local('Segoe UI')"));
        assert!(res.css.contains("url(data:font/woff2;base64,AAAA)"));
        assert!(!res.css.contains("fonts.gstatic.com"));
        assert!(!res.css.contains("cdn.test"));
        assert!(res.css.contains("https://cdn.example.com/bg.png"));
    }

    #[test]
    fn blocks_dangerous_schemes_and_allows_safe_urls_in_url_and_src() {
        let css = concat!(
            "a { background: url(http://insecure.test/a.png); }\n",
            "b { background: url(//proto-rel.test/b.png); }\n",
            "c { background: url(javascript:alert(1)); }\n",
            "d { background: url(\"java\\\nscript:alert(1)\"); }\n",
            "d2 { background: url(\"java\\0ascript:alert(1)\"); }\n",
            "e { background: u\\72l(\"\\6a avascript:alert(1)\"); }\n",
            "f { background: url(file:///etc/passwd); }\n",
            "g { background: url(tauri://localhost/secret); }\n",
            "h { background: url(\"data:image/svg+xml,<svg onload=alert(1)>\"); }\n",
            "i { background: url(\"data:text/html,<script>\"); }\n",
            "j { clip-path: url(#clip-shape); }\n",
            "k { background: url(https://music.youtube.com/img/logo.png); }\n",
            "l { background: url(data:image/png;base64,iVBORw0KGgo=); }\n",
            "m { background: src(\"https://lh3.googleusercontent.com/cover.jpg\"); }\n",
            "n { background: url(images/local-bg.png); }\n",
            "o { background: url(\"broken\nline\"); color: #123; }\n",
        );
        let res = sanitize_css(css);
        assert_eq!(res.report.blocked_count, 10);
        assert_eq!(res.report.warning_count, 1);
        assert!(res.css.contains("url(#clip-shape)"));
        assert!(res.css.contains("url(https://music.youtube.com/img/logo.png)"));
        assert!(res.css.contains("url(data:image/png;base64,iVBORw0KGgo=)"));
        assert!(res.css.contains("url(images/local-bg.png)"));
        assert!(res.css.contains("src(\"https://lh3.googleusercontent.com/cover.jpg\")"));
        assert!(res.css.contains("color: #123;"));
        assert!(!res.css.contains("insecure.test"));
        assert!(!res.css.contains("proto-rel.test"));
        assert!(!res.css.contains("alert(1)"));
        assert!(!res.css.contains("etc/passwd"));
        assert!(!res.css.contains("tauri://"));
        assert!(!res.css.contains("svg+xml"));
    }

    #[test]
    fn sanitizes_image_set_direct_strings_without_breaking_type_hint() {
        let css = concat!(
            "body {\n",
            "  background-image: image-set(\n",
            "    \"http://evil.com/1x.png\" 1x,\n",
            "    url(\"https://cdn.example.com/2x.webp\") type(\"image/webp\") 2x,\n",
            "    \"data:image/svg+xml,<svg/>\" 3x,\n",
            "    \"data:image/png;base64,AAAA\" 4x\n",
            "  );\n",
            "  cursor: -webkit-image-set(\"javascript:alert(1)\" 1x);\n",
            "}\n",
        );
        let res = sanitize_css(css);
        assert_eq!(res.report.blocked_count, 3);
        assert_eq!(res.report.warning_count, 1);
        assert!(res.css.contains("type(\"image/webp\")"));
        assert!(res.css.contains("\"data:image/png;base64,AAAA\""));
        assert!(res.css.contains("\"about:invalid\" 1x"));
        assert!(res.css.contains("\"about:invalid\" 3x"));
        assert!(!res.css.contains("http://evil.com"));
        assert!(!res.css.contains("javascript:alert(1)"));
    }

    #[test]
    fn blocks_legacy_active_constructs_without_false_positives() {
        let css = concat!(
            "div {\n",
            "  width: exp\\72 ession(alert(1));\n",
            "  scroll-behavior: smooth;\n",
            "  --behavior: 10;\n",
            "  be\\68 avior: url(evil.htc);\n",
            "  -moz-binding: url(\"http://evil.com/xbl.xml#x\");\n",
            "}\n",
            ".behavior:hover { color: red; }\n",
        );
        let res = sanitize_css(css);
        assert_eq!(res.report.blocked_count, 3);
        assert_eq!(res.report.warning_count, 0);
        assert!(res.css.contains("scroll-behavior: smooth;"));
        assert!(res.css.contains("--behavior: 10;"));
        assert!(res.css.contains(".behavior:hover { color: red; }"));
        assert!(!res.css.contains("evil.htc"));
        assert!(!res.css.contains("xbl.xml"));
        assert!(!res.css.contains("alert(1)"));
    }

    #[test]
    fn ignores_comments_and_regular_strings_and_strips_nulls() {
        let css = concat!(
            "/* @import \"http://commented.invalid/a.css\"; url(javascript:1) */\n",
            "a[href*=\"http://example.com\"]::after { content: \"http://text.only\"; }\n",
            "body {\0 color: #fff; }\n",
        );
        let res = sanitize_css(css);
        assert_eq!(res.report.blocked_count, 1);
        assert_eq!(res.report.warning_count, 0);
        assert_eq!(res.report.findings[0].kind, CssFindingKind::NullByte);
        assert_eq!(res.report.findings[0].line, 3);
        assert!(!res.css.contains('\0'));
        assert!(res.css.contains("content: \"http://text.only\";"));
    }

    #[test]
    fn caps_findings_at_max_and_tracks_line_numbers() {
        let mut css = String::new();
        for idx in 0..40 {
            css.push_str(&format!(
                "/* line {} */\n@import \"http://bad{idx}.test/x.css\";\n",
                idx * 2 + 1
            ));
        }
        let report = analyze_css(&css);
        assert_eq!(report.blocked_count, 40);
        assert_eq!(report.findings.len(), MAX_REPORTED_FINDINGS);
        assert!(report.truncated);
        assert_eq!(report.findings[0].line, 2);
        assert_eq!(report.findings[1].line, 4);
    }
}
