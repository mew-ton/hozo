//! URI とパスの写し合い。

/// `file:` で始まる URI の、`//<権限>` の後ろの、`/` で始まる部分を、パーセントの符号を戻したもの。その部分がない URI と、
/// 戻したバイトの並びが UTF-8 でない URI は、ない。戻したものが `/`、英字一つ、`:` で始まり、その後ろが `/` か終わりなら
/// （Windows のドライブ。例: `file:///c%3A/w/a.hozo`）、先頭の `/` を除き、英字を大文字にする（`C:/w/a.hozo`）。
pub(crate) fn file_path(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix("file:")?;
    let path = match rest.strip_prefix("//") {
        Some(after) => &after[after.find('/')?..],
        None => rest,
    };
    if !path.starts_with('/') {
        return None;
    }
    let mut bytes = Vec::with_capacity(path.len());
    let mut rest = path.as_bytes();
    while let Some((&first, tail)) = rest.split_first() {
        let hex = |digits: &[u8]| {
            let text = std::str::from_utf8(digits).ok()?;
            u8::from_str_radix(text, 16).ok()
        };
        match (first, tail.get(..2).and_then(hex)) {
            (b'%', Some(byte)) => {
                bytes.push(byte);
                rest = &tail[2..];
            }
            _ => {
                bytes.push(first);
                rest = tail;
            }
        }
    }
    let path = String::from_utf8(bytes).ok()?;
    Some(match path.as_bytes() {
        [b'/', letter, b':', rest @ ..]
            if letter.is_ascii_alphabetic() && rest.first().is_none_or(|c| *c == b'/') =>
        {
            format!("{}{}", letter.to_ascii_uppercase() as char, &path[2..])
        }
        _ => path,
    })
}

/// Windows のドライブ（英字一つと `:/`）で始まるパスか。
fn on_drive(path: &str) -> bool {
    matches!(path.as_bytes(), [letter, b':', b'/', ..] if letter.is_ascii_alphabetic())
}

/// 文書のパス: `hozo:` で始まる URI は、そのまま。スキームが `file` の URI は、[`file_path`] のパスが `root` の下なら、
/// `root` からの相対パス（区切りは `/`）、下でなければ、そのパス。ほかの URI は、ない。
pub(crate) fn path_of(root: &str, uri: &str) -> Option<String> {
    if uri.starts_with("hozo:") {
        return Some(uri.to_string());
    }
    let path = file_path(uri)?;
    let under = path.strip_prefix(root.trim_end_matches('/'));
    let relative = under.and_then(|rest| rest.strip_prefix('/'));
    Some(relative.map(ToString::to_string).unwrap_or(path))
}

/// パスの URI: `hozo:` で始まるパスは、そのまま。`/` で始まるパスは、そのパスの、スキームが `file` の URI。ドライブで
/// 始まるパスは、前に `/` を足したパスの、同じ URI。ほかは、`root` と `/` でつないだパスを、同じにしたもの。URI のパスは、
/// 英数字と `-`、`.`、`_`、`~`、`/` のほかを、UTF-8 のバイトごとに、パーセントの符号にする。
pub(crate) fn uri_of(root: &str, path: &str) -> String {
    if path.starts_with("hozo:") {
        return path.to_string();
    }
    let mut absolute = if path.starts_with('/') || on_drive(path) {
        path.to_string()
    } else {
        format!("{}/{path}", root.trim_end_matches('/'))
    };
    if on_drive(&absolute) {
        absolute.insert(0, '/');
    }
    let mut uri = String::from("file://");
    for byte in absolute.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
            uri.push(byte as char);
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    uri
}
