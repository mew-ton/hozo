//! 説明のコメントの IR（ANALYZER_REQ61）。

use hozo_ir::generated::{Doc, DocParam, DocThrows};

use crate::ambient::hozo::analyzer::Modifiers;
use crate::built::{fqn, target};
use crate::generated::Token;
use crate::headed::{Entry, Sort};
use crate::names::Names;
use crate::resolve::Place;
use crate::tags::{is_decorator_tag, lines, mistake, Line};
use crate::unions::MISSING_EXCEPTION;

pub(crate) const MISSING_DECL: &str = "$missing:decl";

/// 行の並びを改行でつなぎ、頭と終わりの空の行を除く。
fn joined(lines: &[&str]) -> String {
    let filled = |line: &&str| !line.is_empty();
    let start = lines.iter().position(filled).unwrap_or(lines.len());
    let end = lines.iter().rposition(filled).map_or(start, |at| at + 1);
    lines[start..end].join("\n")
}

/// 語 `first` と、その後ろの文章（続きの行を含む）。
fn worded<'a>(rest: &'a str, more: &[&'a str]) -> (&'a str, String) {
    let rest = rest.trim_start();
    let (first, tail) = rest.split_at(rest.find(char::is_whitespace).unwrap_or(rest.len()));
    let mut lines = vec![tail];
    lines.extend(more);
    (first, lines.join("\n").trim().to_string())
}

/// 名前 `name` が、名前空間 `namespace` から指す宣言。
fn pointed<'a>(
    names: &'a Names,
    namespace: &str,
    comment: &Token,
    name: &str,
) -> Option<&'a Entry> {
    // 位置は、探し方に関わらない
    let token = Token {
        text: name.to_string(),
        range: comment.range.clone(),
    };
    target(names, &token, namespace, Place::Unjudged)
}

fn named(entry: &Entry) -> String {
    fqn(&entry.namespace, &entry.name.text)
}

/// 先頭から続く、タグでない行。
fn texts<'a>(lines: &[Line<'a>]) -> Vec<&'a str> {
    lines
        .iter()
        .map_while(|line| match line {
            Line::Text(text) => Some(*text),
            Line::Tag(_) => None,
        })
        .collect()
}

pub(crate) fn doc_of(names: &Names, namespace: &str, comment: &Token) -> Doc {
    let lines = lines(&comment.text);
    let prose = texts(&lines);
    let start = prose
        .iter()
        .position(|line| !line.is_empty())
        .unwrap_or(prose.len());
    let paragraph: Vec<&str> = prose[start..]
        .iter()
        .copied()
        .take_while(|line| !line.is_empty())
        .collect();
    let mut found = Doc {
        summary: paragraph.join("\n"),
        body: joined(&prose),
        params: Vec::new(),
        throws: Vec::new(),
        see: Vec::new(),
    };
    for (at, line) in lines.iter().enumerate() {
        let Line::Tag(tag) = line else { continue };
        if is_decorator_tag(tag.word) || mistake(tag, false).is_some() {
            continue;
        }
        let (name, text) = worded(tag.rest, &texts(&lines[at + 1..]));
        match tag.word {
            "@param" => found.params.push(DocParam {
                name: name.to_string(),
                text,
            }),
            "@throws" => found.throws.push(DocThrows {
                exception: pointed(names, namespace, comment, name)
                    .filter(|entry| entry.sort == Some(Sort::Exception))
                    .map_or(MISSING_EXCEPTION.to_string(), named),
                text,
            }),
            _ => found.see.push(
                pointed(names, namespace, comment, name).map_or(MISSING_DECL.to_string(), named),
            ),
        }
    }
    found
}

/// 修飾に書いた説明のコメントの IR。
pub(crate) fn described(names: &Names, namespace: &str, modifiers: &Modifiers) -> Option<Doc> {
    modifiers
        .doc
        .as_ref()
        .map(|comment| doc_of(names, namespace, comment))
}
