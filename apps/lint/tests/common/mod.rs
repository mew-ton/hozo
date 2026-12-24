//! リンターのテストが、共に使う補助: 仕様の文字列から作る IR、位置、誤りと診断の値。

#![allow(dead_code)]

use hozo_analyzer::generated::ProjectFiles;
use hozo_common::generated::{Diagnostic, Position, Range, Severity, SourceFile};
use hozo_ir::generated::{Pos, Program, Span};
use hozo_lint::generated::{Emitting, LintError, Target};

/// 渡すファイルのパス。
pub const PATH: &str = "spec/a.hozo";

/// 語彙のファイルの、渡すパス。
pub const VOCABULARY: &str = "hozo:plugin/note/spec/note.hozo";

/// 仕様 `content` と、語彙 `vocabulary` の IR。IR 生成の診断のコードが、`codes`（返った順）であることも、確かめる。
pub fn program_with(content: &str, vocabulary: Option<&str>, codes: &[&str]) -> Program {
    let files = vec![SourceFile {
        path: PATH.to_string(),
        content: content.to_string(),
    }];
    let vocabulary: Vec<SourceFile> = vocabulary
        .iter()
        .map(|content| SourceFile {
            path: VOCABULARY.to_string(),
            content: content.to_string(),
        })
        .collect();
    let analysis = hozo_analyzer::ops()
        .analyze(&files, &vocabulary, &Vec::new())
        .unwrap_or_else(|err| panic!("analyze: want no error, got {err}"));
    let got: Vec<&str> = analysis
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.code.as_str())
        .collect();
    assert_eq!(got, codes, "analyzer diagnostics of {content}");
    analysis.program
}

/// 別のプロジェクトの、渡すディレクトリ。
pub const OTHER: &str = "other";

/// 仕様 `content` と、設定の `projects` に書いた、別のプロジェクトの仕様 `other` の IR。IR 生成が、診断を返さず、その
/// プロジェクトを、読めることも、確かめる。
pub fn program_across(content: &str, other: &str) -> Program {
    let files = vec![SourceFile {
        path: PATH.to_string(),
        content: content.to_string(),
    }];
    let projects = vec![ProjectFiles {
        dir: OTHER.to_string(),
        direct: true,
        files: vec![SourceFile {
            path: format!("{OTHER}/b.hozo"),
            content: other.to_string(),
        }],
    }];
    let analysis = hozo_analyzer::ops()
        .analyze(&files, &Vec::new(), &projects)
        .unwrap_or_else(|err| panic!("analyze: want no error, got {err}"));
    assert_eq!(analysis.diagnostics, vec![], "analyzer diagnostics");
    assert_eq!(analysis.unreadable, Vec::<String>::new(), "unreadable");
    analysis.program
}

/// `content` の中の、ちょうど一度だけ現れる `needle` の頭の位置。行と列は 1 始まりで、列は、コードポイントで数える。
pub fn head(content: &str, needle: &str) -> Pos {
    let mut found = content.match_indices(needle);
    let (at, _) = found
        .next()
        .unwrap_or_else(|| panic!("{needle:?}: not in the content"));
    assert!(found.next().is_none(), "{needle:?}: more than once");
    let before = &content[..at];
    let line = before.matches('\n').count() + 1;
    let col = before.rsplit('\n').next().unwrap().chars().count() + 1;
    Pos {
        line: i64::try_from(line).unwrap(),
        col: i64::try_from(col).unwrap(),
    }
}

/// 誤り `errors` が、`wants`（コードと、`content` の中の、位置の頭の綴り）であることを確かめる。
pub fn assert_errors(errors: Vec<LintError>, content: &str, wants: &[(&str, &str)]) {
    let got: Vec<(String, String, Pos)> = errors
        .into_iter()
        .map(|error| (error.code, error.at.file, error.at.start))
        .collect();
    let want: Vec<(String, String, Pos)> = wants
        .iter()
        .map(|(code, needle)| (code.to_string(), PATH.to_string(), head(content, needle)))
        .collect();
    assert_eq!(got, want, "errors of {content}");
}

/// 出力の単位: 名前空間 `namespace`、対象のファイルは `PATH`、対応しないデコレータが `unsupported`。
pub fn target(namespace: &str, unsupported: &[&str]) -> Target {
    Target {
        namespace: namespace.to_string(),
        files: vec![PATH.to_string()],
        unsupported: unsupported.iter().map(|name| name.to_string()).collect(),
    }
}

/// 出力の単位 `targets` と、設定が解釈するデコレータ `interpreted`。どの単位にも共通のファイルは、ない。
pub fn emitting(targets: Vec<Target>, interpreted: &[&str]) -> Emitting {
    Emitting {
        targets,
        shared: vec![],
        interpreted: interpreted.iter().map(|name| name.to_string()).collect(),
    }
}

/// 位置 `1:2`〜`3:4` の、コード `code` の誤り。
pub fn error_of(code: &str) -> LintError {
    LintError {
        code: code.to_string(),
        at: Span {
            file: PATH.to_string(),
            start: Pos { line: 1, col: 2 },
            end: Pos { line: 3, col: 4 },
        },
        message: format!("{code} の文"),
    }
}

/// 誤り `error_of(code)` の診断。
pub fn diagnostic_of(code: &str, severity: Severity) -> Diagnostic {
    Diagnostic {
        severity,
        code: code.to_string(),
        message: format!("{code} の文"),
        file: Some(PATH.to_string()),
        range: Some(Range {
            start: Position { line: 1, col: 2 },
            end: Position { line: 3, col: 4 },
        }),
    }
}
