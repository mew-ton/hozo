//! 文字列リテラルの値（ANALYZER_REQ28）。字句として読めた並び（閉じていて、エスケープが正しいもの）だけを受ける。

fn is_blank(line: &str) -> bool {
    line.trim_matches([' ', '\t']).is_empty()
}

fn unescaped(body: &str) -> String {
    let mut found = String::new();
    let mut rest = body.chars();
    while let Some(c) = rest.next() {
        if c != '\\' {
            found.push(c);
            continue;
        }
        match rest.next() {
            Some('n') => found.push('\n'),
            Some('t') => found.push('\t'),
            Some('r') => found.push('\r'),
            Some('u') => {
                let hex: String = rest.by_ref().skip(1).take_while(|c| *c != '}').collect();
                let point = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32);
                found.push(point.unwrap_or(char::REPLACEMENT_CHARACTER));
            }
            Some(other) => found.push(other),
            None => {}
        }
    }
    found
}

/// `TextBlock` の中身: 閉じの `"""` の字下げを各行から除き、空白だけの行は空行にする。
fn text_block(body: &str) -> String {
    let body = body.replace("\r\n", "\n");
    let lines: Vec<&str> = body.split('\n').skip(1).collect();
    let Some((indent, content)) = lines.split_last() else {
        return String::new();
    };
    let content: Vec<&str> = content
        .iter()
        .map(|line| {
            if is_blank(line) {
                ""
            } else {
                line.strip_prefix(indent).unwrap_or(line)
            }
        })
        .collect();
    unescaped(&content.join("\n"))
}

pub(crate) fn unquoted(text: &str) -> String {
    match text.strip_prefix("\"\"\"") {
        Some(rest) => text_block(rest.strip_suffix("\"\"\"").unwrap_or(rest)),
        None => {
            let inner = text
                .strip_prefix('"')
                .and_then(|rest| rest.strip_suffix('"'));
            unescaped(inner.unwrap_or(text))
        }
    }
}
