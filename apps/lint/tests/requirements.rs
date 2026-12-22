//! リンターの、要求ごとのテスト（`spec/lint.hozo` の `hozo.lint.Requirement`）。
//!
//! 相乗り `rust-design` が出す口 `Requirements` を実装し、`run_requirements` で走らせる。
//!
//! - 規則ごとの例（`tests/rules/`）が確かめる場合は、`tests/rules.rs` が持つ。ここが持つのは、例にない場合。
//! - IR は、仕様の文字列を、op `hozo.analyzer.analyze` に渡して作る。IR 生成が返す診断のコードも、ケースごとに書く。
//! - 誤りは、書いてある段の葉（`Lint::declared`）を、じかに呼んで得る。期待は、コードと、位置の始まり（仕様の文字列の中の、
//!   一度だけ現れる綴りの頭）。メッセージの文面は、仕様が決めていないので、比べない。

use hozo_common::generated::{Diagnostic, Position, Range, Severity, SourceFile};
use hozo_ir::generated::{Pos, Program, Span};
use hozo_lint::generated::rust_design::{run_requirements, Requirements};
use hozo_lint::generated::{Leaves, Level, LintError, Setting};
use hozo_lint::Lint;
use hozo_runtime::testing::Suite;

/// 渡すファイルのパス。
const PATH: &str = "spec/a.hozo";

/// 語彙のファイルの、渡すパス。
const VOCABULARY: &str = "hozo:plugin/note/spec/note.hozo";

struct Cases;

/// 仕様 `content` と、語彙 `vocabulary` の IR。IR 生成の診断のコードが、`codes`（返った順）であることも、確かめる。
fn program_with(content: &str, vocabulary: Option<&str>, codes: &[&str]) -> Program {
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
        .analyze(&files, &vocabulary)
        .unwrap_or_else(|err| panic!("analyze: want no error, got {err}"));
    let got: Vec<&str> = analysis
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.code.as_str())
        .collect();
    assert_eq!(got, codes, "analyzer diagnostics of {content}");
    analysis.program
}

/// 段 `declared` の誤り。
fn declared(program: &Program) -> Vec<LintError> {
    Lint.declared(&hozo_lint::ops(), program)
        .unwrap_or_else(|err| panic!("declared: want no error, got {err}"))
}

/// 段 `classified` の誤り。
fn classified(program: &Program) -> Vec<LintError> {
    Lint.classified(&hozo_lint::ops(), program)
        .unwrap_or_else(|err| panic!("classified: want no error, got {err}"))
}

/// 段 `decorated` の誤り。
fn decorated(program: &Program) -> Vec<LintError> {
    Lint.decorated(&hozo_lint::ops(), program)
        .unwrap_or_else(|err| panic!("decorated: want no error, got {err}"))
}

/// 段 `stated` の誤り。
fn stated(program: &Program) -> Vec<LintError> {
    Lint.stated(&hozo_lint::ops(), program)
        .unwrap_or_else(|err| panic!("stated: want no error, got {err}"))
}

/// `content` の中の、ちょうど一度だけ現れる `needle` の頭の位置。行と列は 1 始まりで、列は、コードポイントで数える。
fn head(content: &str, needle: &str) -> Pos {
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

/// 仕様 `content`（IR 生成の診断は、ない）の、段 `declared` の誤りが、`wants`（コードと、位置の頭の綴り）であることを確かめる。
fn assert_declared(content: &str, wants: &[(&str, &str)]) {
    assert_declared_with(content, None, &[], wants);
}

fn assert_declared_with(
    content: &str,
    vocabulary: Option<&str>,
    codes: &[&str],
    wants: &[(&str, &str)],
) {
    assert_stage(
        declared,
        program_with(content, vocabulary, codes),
        content,
        wants,
    );
}

/// 仕様 `content` の、IR 生成の診断のコードが `codes` で、段 `classified` の誤りが、`wants` であることを確かめる。
fn assert_classified(content: &str, codes: &[&str], wants: &[(&str, &str)]) {
    assert_stage(
        classified,
        program_with(content, None, codes),
        content,
        wants,
    );
}

/// 仕様 `content` の、IR 生成の診断のコードが `codes` で、段 `decorated` の誤りが、`wants` であることを確かめる。
fn assert_decorated(content: &str, codes: &[&str], wants: &[(&str, &str)]) {
    assert_stage(
        decorated,
        program_with(content, None, codes),
        content,
        wants,
    );
}

/// 仕様 `content` の、IR 生成の診断のコードが `codes` で、段 `stated` の誤りが、`wants` であることを確かめる。
fn assert_stated(content: &str, codes: &[&str], wants: &[(&str, &str)]) {
    assert_stage(stated, program_with(content, None, codes), content, wants);
}

/// 段 `stage` が、`content` の IR `program` から返す誤りが、`wants`（コードと、位置の頭の綴り）であることを確かめる。
fn assert_stage(
    stage: fn(&Program) -> Vec<LintError>,
    program: Program,
    content: &str,
    wants: &[(&str, &str)],
) {
    let got: Vec<(String, String, Pos)> = stage(&program)
        .into_iter()
        .map(|error| (error.code, error.at.file, error.at.start))
        .collect();
    let want: Vec<(String, String, Pos)> = wants
        .iter()
        .map(|(code, needle)| (code.to_string(), PATH.to_string(), head(content, needle)))
        .collect();
    assert_eq!(got, want, "errors of {content}");
}

/// 仕様 `lint.hozo` の分類 `Rule` のケースと、`@configurable` の鍵と既定の重さ（ケースの順）。
fn rules() -> Vec<(String, Option<(String, String)>)> {
    let spec = include_str!("../spec/lint.hozo");
    let (_, rest) = spec
        .split_once("classify Rule of LintError {")
        .expect("the classify Rule");
    let (body, _) = rest.split_once("\n  }").expect("the end of the classify");
    let mut rules = Vec::new();
    let mut configurable = None;
    for line in body.lines().map(str::trim) {
        if let Some(args) = line.strip_prefix("@configurable(") {
            let args = args.strip_suffix(')').expect("a closing parenthesis");
            let mut parts = args.split(',').map(|part| part.trim().trim_matches('"'));
            let key = parts.next().expect("a key").to_string();
            let level = parts.next().expect("a level").to_string();
            configurable = Some((key, level));
        } else if let Some(name) = line.strip_suffix(';') {
            rules.push((name.to_string(), configurable.take()));
        }
    }
    rules
}

/// 位置 `1:2`〜`3:4` の、コード `code` の誤り。
fn error_of(code: &str) -> LintError {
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
fn diagnostic_of(code: &str, severity: Severity) -> Diagnostic {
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

fn reported(errors: &[LintError], settings: &[(&str, Level)]) -> Vec<Diagnostic> {
    let settings: Vec<Setting> = settings
        .iter()
        .map(|(key, level)| Setting {
            key: key.to_string(),
            level: level.clone(),
        })
        .collect();
    Lint.reported(&errors.to_vec(), &settings)
        .unwrap_or_else(|err| panic!("reported: want no error, got {err}"))
}

fn severity(level: &str) -> Severity {
    match level {
        "warning" => Severity::Warning,
        "error" => Severity::Error,
        other => panic!("{other}: not a default level"),
    }
}

impl Requirements for Cases {
    fn lint_req1(&self, t: &mut Suite) {
        t.case(
            "規則に反する所のない IR からは、誤りを作らない",
            || {
                assert_declared(
                    "namespace a {\n  export model M { id: string; }\n  state rows: list<M>;\n  \
                 @repeatable decorator fn tag(name: string);\n  \
                 @tag(\"a\") @tag(\"b\") export fn f(m: M): M;\n}\n",
                    &[],
                );
            },
        );
        t.case(
            "NAME_REQ1: `_` で始まる名前は、どの種類でも。ambient の値の頭の文字は、問わない",
            || {
                assert_declared(
                "namespace a {\n  model M { id: string; }\n  fn _f();\n  state _rows: list<M>;\n  \
                 ambient _low: M;\n  ambient High: M;\n  ambient plain: M;\n  \
                 classify K of M { _One; two; Three; }\n}\n",
                &[
                    ("NAME_REQ1", "fn _f"),
                    ("NAME_REQ1", "state _rows"),
                    ("NAME_REQ1", "ambient _low"),
                    ("NAME_REQ1", "_One"),
                    ("NAME_REQ1", "two"),
                ],
            );
            },
        );
        t.case("NAME_REQ1: 位置は、宣言（付けたデコレータを含む）。名前空間の外の宣言も、見る", || {
            assert_declared(
                "model lower { id: string; }\nnamespace a {\n  decorator fn d();\n  @d\n  fn Upper();\n}\n",
                &[("NAME_REQ1", "model lower"), ("NAME_REQ1", "@d\n")],
            );
        });
        t.case(
            "NAME_REQ1: その場で書いた model と、同じ名前の二つ目の宣言は、見ない",
            || {
                assert_declared_with(
                    "namespace a {\n  union U { arm: { x: string; }; other: string; }\n  \
                 model M { id: string; }\n  fn M();\n}\n",
                    None,
                    &["RES_REQ6"],
                    &[],
                );
            },
        );
        t.case("NAME_REQ1: 語彙の宣言は、見ない", || {
            assert_declared_with(
                "namespace a {\n  model m { id: string; }\n}\n",
                Some("namespace note {\n  model lower { id: string; }\n  fn Upper();\n}\n"),
                &[],
                &[("NAME_REQ1", "model m")],
            );
        });
        t.case(
            "NS_REQ6: 同じ宣言を、二つの export の宣言が見せても、誤りは一つ",
            || {
                let content =
                    "namespace a {\n  model Hidden { id: string; }\n  export fn f(): Hidden;\n  \
                           export model M { h: Hidden; }\n  export fn g(h: Hidden);\n}\n";
                let program = program_with(content, None, &[]);
                let errors = declared(&program);
                assert_eq!(errors.len(), 1, "{errors:?}");
                assert_eq!(errors[0].code, "NS_REQ6");
                assert_eq!(errors[0].at.start, head(content, "model Hidden"));
                assert!(
                    errors[0].message.contains("op a.f"),
                    "{}",
                    errors[0].message
                );
            },
        );
        t.case(
            "NS_REQ6: 見せる宣言ごとに一つで、並びは、見せる export の宣言の順",
            || {
                assert_declared(
                    "namespace a {\n  model One { id: string; }\n  model Two { id: string; }\n  \
                 export fn second(t: Two);\n  export fn first(o: One, t: Two);\n}\n",
                    &[("NS_REQ6", "model Two"), ("NS_REQ6", "model One")],
                );
            },
        );
        t.case("NS_REQ6: 語彙の宣言と、export を書けない宣言と、別の名前空間の export の宣言は、数えない", || {
            assert_declared_with(
                "namespace a {\n  state rows: list<b.Row>;\n  read fn all(): b.Row[] reads rows;\n  \
                 export fn f(n: note.Note): b.Row[] {\n    return all();\n  }\n}\n\
                 namespace b {\n  export model Row { id: string; }\n}\n",
                Some("namespace note {\n  model Note { text: string; }\n}\n"),
                &[],
                &[],
            );
        });
        t.case("NS_REQ6: 型の中の型（`T[]`、`T?`、`T on C.K`、インデックス）と、絞り込む分類も、見せる", || {
            assert_declared(
                "namespace a {\n  model InList { id: string; }\n  model InOption { id: string; }\n  \
                 model Narrowed { id: string; }\n  classify Kind of Narrowed { One; Two; }\n  \
                 model Key { id: string; }\n  scalar Id extends string;\n  \
                 export fn f(xs: InList[], o: InOption?, n: Narrowed on Kind.One);\n  \
                 export model Table { [id: Id]: Key; }\n}\n",
                &[
                    ("NS_REQ6", "model InList"),
                    ("NS_REQ6", "model InOption"),
                    ("NS_REQ6", "model Narrowed"),
                    ("NS_REQ6", "classify Kind"),
                    ("NS_REQ6", "scalar Id"),
                    ("NS_REQ6", "model Key"),
                ],
            );
        });
        t.case(
            "NS_REQ6: デコレータの `outer throws` に書いた引数の名前は、適用が渡した例外",
            || {
                assert_declared(
                    "namespace a {\n  exception Gone;\n  exception Unused;\n  \
                 decorator fn door(e: any exception): outer throws e;\n  \
                 @door(Gone)\n  export fn get(): string;\n}\n",
                    &[("NS_REQ6", "exception Gone")],
                );
            },
        );
        t.case("NS_REQ6: op が読む状態の型、分類のケースの `as` の型、デコレータの `case of` と `reads` と `outer throws`", || {
            assert_declared(
                "namespace a {\n  model Row { id: string; }\n  model Page { id: string; }\n  model Book { id: string; }\n  \
                 model Found { id: string; }\n  model Who { name: string; }\n  exception Gone;\n  \
                 classify Actor of Who { Human; Robot; }\n  state rows: list<Row>;\n  state pages: list<Page>;\n  \
                 state books: list<Book>;\n  read fn count(): int reads rows;\n  read fn paged(): int reads pages;\n  \
                 fn find(id: string): Found?;\n  export fn total(): int {\n    return count();\n  }\n  \
                 export classify Got of find { Some: find as Found; None: find as else; }\n  \
                 @hint export decorator human(kind: any case of Actor) for model;\n  \
                 @hint export decorator typed(kind: any case of Who) for model;\n  \
                 export decorator fn counted(): reads paged;\n  export decorator fn booked(): reads books;\n  \
                 export decorator fn door(): outer throws Gone;\n}\n",
                &[
                    ("NS_REQ6", "model Row"),
                    ("NS_REQ6", "fn find"),
                    ("NS_REQ6", "model Found"),
                    ("NS_REQ6", "classify Actor"),
                    ("NS_REQ6", "model Who"),
                    ("NS_REQ6", "model Page"),
                    ("NS_REQ6", "model Book"),
                    ("NS_REQ6", "exception Gone"),
                ],
            );
        });
        t.case("NS_REQ6: `outer throws` の引数の名前は、その引数に渡した例外だけ。`A | B` と、残りの引数は、渡したすべて", || {
            assert_declared(
                "namespace a {\n  exception One;\n  exception Other;\n  exception Two;\n  exception Three;\n  exception Four;\n  \
                 decorator fn exit(e: any exception, other: any exception): outer throws e;\n  \
                 decorator fn exits(...es: any exception): outer throws es;\n  \
                 @exit(One | Four, Other)\n  export fn leave();\n  @exits(Two, Three)\n  export fn leaveAll();\n}\n",
                &[
                    ("NS_REQ6", "exception One"),
                        ("NS_REQ6", "exception Four"),
                    ("NS_REQ6", "exception Two"),
                    ("NS_REQ6", "exception Three"),
                ],
            );
        });
        t.case("NS_REQ6: 効果の引数のうち、数えるのは、行の引数の型だけ", || {
            assert_declared(
                "namespace a {\n  model Entry { id: string; }\n  model Extra { id: string; }\n  \
                 export classify Stage of Entry { Fresh; Seen; }\n  state visits: list<Entry>;\n  \
                 effect fn visit(extra: Extra, entry: Entry): effects visits.post as Stage.Fresh;\n  \
                 fn extra(): Extra;\n  fn entry(): Entry;\n  \
                 export fn visitAll() {\n    val x = extra();\n    val e = entry();\n    visit(x, e);\n  }\n}\n",
                &[("NS_REQ6", "model Entry")],
            );
        });
        t.case("NS_REQ6 の本体: `val` の型、`for` の並びと中、`collect` の式", || {
            assert_declared(
                "namespace a {\n  model Typed { id: string; }\n  model Row { id: string; }\n  state rows: list<Row>;\n  \
                 fn typed(): Typed?;\n  export decorator fn walked(next: fn) {\n    val all: Typed?[];\n    \
                 for (val each of rows) {\n      all collect typed();\n    }\n    next();\n  }\n}\n",
                &[("NS_REQ6", "model Typed"), ("NS_REQ6", "model Row"), ("NS_REQ6", "fn typed")],
            );
        });
        t.case("NS_REQ6 の本体: 代入の式、`disjoint` と `try` の中、アームのブロックの `throw` と、その引数", || {
            assert_declared(
                "namespace a {\n  model Note { id: string; }\n  state notes: single<Note>;\n  \
                 exception Broken(id: string);\n  fn assigned(): string;\n  fn first();\n  \
                 fn tried(): throws Broken;\n  export fn second();\n  \
                 export classify Failure of any exception { Rest: any exception as else; }\n  \
                 export decorator fn walked(next: fn) {\n    val text: string;\n    text = assigned();\n    \
                 disjoint {\n      first();\n      second();\n    }\n    try {\n      tried();\n    } catch (e by Failure) {\n      \
                 Rest => { throw Broken(notes.id); };\n    }\n    next();\n  }\n}\n",
                &[
                    ("NS_REQ6", "fn assigned"),
                    ("NS_REQ6", "fn first"),
                    ("NS_REQ6", "fn tried"),
                    ("NS_REQ6", "exception Broken"),
                    ("NS_REQ6", "model Note"),
                ],
            );
        });
        t.case("NS_REQ6 の本体: 値の `match` の、対象、絞り込みの型、アームの呼び出しと値、ブロックの値", || {
            assert_declared(
                "namespace a {\n  model Narrow { id: string; }\n  model Other { id: string; }\n  \
                 union Wrap { one: Narrow; two: Other; }\n  \
                 classify Which of Wrap { One: Wrap as Narrow; Two: Wrap as Other; }\n  \
                 model Held { id: string; }\n  model Kept { id: string; }\n  state held: single<Held>;\n  \
                 state kept: single<Kept>;\n  state subject: single<Wrap>;\n  fn inArm(): string;\n  \
                 export fn use(text: string);\n  export classify Size of string { Small; Large; }\n  \
                 export decorator fn walked(next: fn) {\n    val text = match (subject by Which) {\n      \
                 One => inArm();\n      Two => held.id;\n    };\n    val other = match (text by Size) {\n      \
                 Small => { use(\"x\"); return kept.id; };\n      Large => \"y\";\n    };\n    next();\n  }\n}\n",
                &[
                    ("NS_REQ6", "classify Which"),
                    ("NS_REQ6", "union Wrap"),
                    ("NS_REQ6", "model Narrow"),
                    ("NS_REQ6", "fn inArm"),
                    ("NS_REQ6", "model Other"),
                    ("NS_REQ6", "model Held"),
                    ("NS_REQ6", "model Kept"),
                ],
            );
        });
        t.case("NS_REQ6 の本体: アームの値を作る union、並びのリテラルの型と要素、`??` の両辺、受けた例外", || {
            assert_declared(
                "namespace a {\n  export model Item { id: string; }\n  union ArgBox { item: Item; text: string; }\n  \
                 union FieldBox { item: Item; text: string; }\n  model Holder { box: FieldBox; }\n  \
                 model Element { id: string; }\n  model Held { id: string; }\n  model Value { note: string?; }\n  \
                 model Fallback { text: string; }\n  model Shape { note: string; }\n  \
                 exception Lost(note: string): Shape {\n    return { note: note };\n  }\n  \
                 classify Loss of any exception { Known: any exception as Lost; Rest: any exception as else; }\n  \
                 state held: single<Held>;\n  state value: single<Value>;\n  ambient fallback: Fallback;\n  \
                 fn takeArg(b: ArgBox);\n  fn takeField(h: Holder);\n  fn takeElements(es: Element[]);\n  \
                 fn takeTexts(ts: string[]);\n  fn risky(): throws Lost;\n  export fn item(): Item;\n  \
                 export fn use(text: string);\n  export decorator fn walked(next: fn) {\n    val one = item();\n    \
                 takeArg(one);\n    takeField({ box: one });\n    takeElements([{ id: \"x\" }]);\n    \
                 takeTexts([held.id]);\n    use(value.note ?? fallback.text);\n    try {\n      risky();\n    \
                 } catch (e by Loss) {\n      Known => use(e.note);\n      Rest => throw e;\n    }\n    next();\n  }\n}\n",
                &[
                    ("NS_REQ6", "union ArgBox"),
                    ("NS_REQ6", "fn takeArg"),
                    ("NS_REQ6", "union FieldBox"),
                    ("NS_REQ6", "fn takeField"),
                    ("NS_REQ6", "model Element"),
                    ("NS_REQ6", "fn takeElements"),
                    ("NS_REQ6", "model Held"),
                    ("NS_REQ6", "fn takeTexts"),
                    ("NS_REQ6", "model Value"),
                    ("NS_REQ6", "model Fallback"),
                    ("NS_REQ6", "fn risky"),
                    ("NS_REQ6", "classify Loss"),
                    ("NS_REQ6", "exception Lost"),
                ],
            );
        });
        t.case(
            "NS_REQ4: 名前付きデコレータの固定した引数は、適用の側では、数えない",
            || {
                assert_declared(
                    "namespace a {\n  decorator fn fallback(target: any op);\n  \
                 decorator toHidden = fallback(b.hidden);\n  @toHidden\n  fn f();\n}\n\
                 namespace b {\n  fn hidden();\n}\n",
                    &[("NS_REQ4", "decorator toHidden")],
                );
            },
        );
        t.case("NS_REQ4: 引数とフィールドに付けた適用も、見る。同じ名前空間の op と、export の op は、渡せる", || {
            assert_declared(
                "namespace a {\n  decorator fallback(target: any op) for param, field, op;\n  \
                 fn local();\n  fn f(@fallback(b.hidden) x: string, @fallback(local) y: string);\n  \
                 model M { @fallback(target: b.hidden) id: string; @fallback(b.open) n: int; }\n}\n\
                 namespace b {\n  fn hidden();\n  export fn open();\n}\n",
                &[("NS_REQ4", "@fallback(b.hidden)"), ("NS_REQ4", "@fallback(target: b.hidden)")],
            );
        });
        t.case("DEC_REQ13: 二度目からの適用ごとに一つ。引数とケースに付けた適用も、所ごとに数える", || {
            assert_declared(
                "namespace a {\n  model M { id: string; }\n  decorator once for op, param, case;\n  \
                 @once\n  @once // 二度目\n  @once // 三度目\n  fn f(@once x: string, @once @once /* 引数 */ y: string);\n  \
                 classify K of M { @once @once /* ケース */ One; @once Two; }\n}\n",
                &[
                    ("DEC_REQ13", "@once // 二度目"),
                    ("DEC_REQ13", "@once // 三度目"),
                    ("DEC_REQ13", "@once /* 引数 */"),
                    ("DEC_REQ13", "@once /* ケース */"),
                ],
            );
        });
        t.case(
            "DEC_REQ13: 指す宣言のない適用は、見ない",
            || {
                assert_declared_with(
                    "namespace a {\n  @nowhere\n  @nowhere\n  fn f();\n}\n",
                    None,
                    &["RES_REQ1", "RES_REQ1"],
                    &[],
                );
            },
        );
        t.case("DEC_REQ28: `implicit` の効果と read のうち、誤りは、`read fn` に運んだ `implicit` の効果だけ", || {
            assert_declared_with(
                "namespace a {\n  model M { id: string; }\n  state rows: list<M>;\n  \
                 implicit effect fn stamp();\n  implicit read fn peek(): M?;\n  \
                 decorator stamped for read fn, effect fn: implicit calls stamp;\n  \
                 decorator peeked for read fn, effect fn: implicit calls peek;\n  \
                 @stamped /* read */\n  @peeked\n  read fn all(): M[] reads rows;\n  \
                 @stamped\n  @peeked /* effect */\n  effect fn add(m: M): effects rows.post;\n}\n",
                None,
                &["DEC_REQ27", "DEC_REQ27"],
                &[("DEC_REQ28", "@stamped /* read */")],
            );
        });
        t.case("DEC_REQ28: 名前を付けた効果は、どちらにも、運べない", || {
            assert_declared(
                "namespace a {\n  model M { id: string; }\n  exception Full;\n  state rows: list<M>;\n  \
                 state logs: list<M>;\n  effect fn log(): throws Full effects logs.post;\n  \
                 decorator logged for read fn, effect fn: implicit calls log;\n  \
                 @logged /* read */\n  read fn all(): M[] reads rows;\n  \
                 @logged /* effect */\n  effect fn add(m: M): effects rows.post;\n}\n",
                &[("DEC_REQ28", "@logged /* read */"), ("DEC_REQ28", "@logged /* effect */")],
            );
        });
        t.case("DEC_REQ28: 状態を読む op は、`effect fn` に運べない。引数の適用が運んだものの位置は、その引数の、その適用", || {
            assert_declared(
                "namespace a {\n  model M { id: string; }\n  exception Broken;\n  state rows: list<M>;\n  \
                 state logs: list<M>;\n  read fn latest(): M[] reads logs;\n  \
                 fn reading(): M[] {\n    return latest();\n  }\n  implicit fn check(): throws Broken;\n  \
                 implicit fn fine(text: string): string;\n  decorator tagged for param: implicit calls fine;\n  \
                 decorator checked for param: implicit calls check;\n  \
                 decorator viewing for read fn, effect fn: implicit calls reading;\n  \
                 @viewing /* effect */\n  effect fn add(m: M): effects rows.post;\n  \
                 @viewing\n  read fn all(): M[] reads rows;\n  \
                 read fn byId(a: string, @tagged @checked /* 二つ目 */ id: string): M? reads rows;\n}\n",
                &[("DEC_REQ28", "@viewing /* effect */"), ("DEC_REQ28", "@checked /* 二つ目 */")],
            );
        });
        t.case("DEC_REQ13: 効果、read、例外の引数に付けた適用も、見る", || {
            assert_declared(
                "namespace a {\n  model M { id: string; }\n  state rows: list<M>;\n  decorator once for param;\n  \
                 effect fn add(@once @once /* 効果 */ m: M): effects rows.post;\n  \
                 read fn all(@once @once /* read */ id: string): M[] reads rows;\n  \
                 exception Broken(@once @once /* 例外 */ note: string);\n}\n",
                &[
                    ("DEC_REQ13", "@once /* 効果 */"),
                    ("DEC_REQ13", "@once /* read */"),
                    ("DEC_REQ13", "@once /* 例外 */"),
                ],
            );
        });
        t.case(
            "CLS_REQ1: 重なるケース名の位置は、二つ目からのケース（付けたデコレータを含む）。二つ目からの `as else` と `as none` も。位置は、その `X as …`",
            || {
                assert_classified(
                    "namespace a {\n  model M { id: string; }\n  decorator d for case;\n  \
                     classify C of M { A; @d A; B; }\n  \
                     classify Rest of M? {\n    Has: M? as M;\n    Left: M? as else;\n    Again: M? as else;\n    Third: M? as else;\n  }\n  \
                     classify Life of M? {\n    Has: M? as M;\n    Gone: M? as none;\n    Lost: M? as none;\n  }\n}\n",
                    &[],
                    &[
                        ("CLS_REQ1", "@d A"),
                        ("CLS_REQ1", "M? as else;\n    Third"),
                        ("CLS_REQ1", "M? as else;\n  }"),
                        ("CLS_REQ1", "M? as none;\n  }"),
                    ],
                );
            },
        );
        t.case(
            "CLS_REQ1: 例外の分類の、二つ目からの `any exception as else` の位置は、そのケース",
            || {
                assert_classified(
                    "namespace a {\n  exception Failed;\n  classify Why of any exception {\n    \
                     Soft: any exception as Failed;\n    Left: any exception as else;\n    Again: any exception as else;\n  }\n}\n",
                    &[],
                    &[("CLS_REQ1", "Again")],
                );
            },
        );
        t.case(
            "CLS_REQ2: 位置は、分類の宣言（付けたデコレータを含む）。例外の分類と、状態の分類も",
            || {
                assert_classified(
                    "namespace a {\n  model M { id: string; }\n  state rows: list<M>;\n  decorator d for classify;\n  \
                     @d classify Empty of M { }\n  classify Why of any exception { }\n  classify Held of rows { }\n}\n",
                    &[],
                    &[
                        ("CLS_REQ2", "@d classify"),
                        ("CLS_REQ2", "classify Why"),
                        ("CLS_REQ2", "classify Held"),
                    ],
                );
            },
        );
        t.case(
            "CLS_REQ9: 対象のない分類の、`as` を持つケースごとに一つ。位置は、ケースの最初の `as`",
            || {
                assert_classified(
                    "namespace a {\n  model M { id: string; }\n  model N { id: string; }\n  \
                     classify Actor of never {\n    One: M as M, N as N;\n    Two: N as N;\n    Bare;\n  }\n}\n",
                    &[],
                    &[("CLS_REQ9", "M as M"), ("CLS_REQ9", "N as N;\n    Bare")],
                );
            },
        );
        t.case(
            "DEC_REQ6: 位置は、デコレータの宣言（付けた印を含む）。同じ例外がいくつあっても、宣言ごとに一つ",
            || {
                assert_decorated(
                    "namespace a {\n  exception E;\n  exception F;\n  \
                     @repeatable decorator fn both(): catches E, F recovers throws F, E;\n  \
                     decorator fn other(): catches E recovers throws F;\n}\n",
                    &[],
                    &[("DEC_REQ6", "@repeatable")],
                );
            },
        );
        t.case(
            "DEC_REQ17: `return` ごとに一つ。位置は、その文。`try` と `catch` のブロック、アームのブロック、`for` の本体、`disjoint` のアーム、値の `match` のアームのブロックの中の文も",
            || {
                assert_decorated(
                    "namespace a {\n  model T { ok: boolean; }\n  fn ticket(): T;\n  fn ids(): string[];\n  classify Gate of T { Open; Closed; }\n  fn label(): string;\n  fn note();\n  \
                     decorator fn d(next: fn) {\n    try {\n      next();\n      return label();\n    } catch (e) {\n      return \"caught\";\n    }\n    \
                     val t = ticket();\n    match (t by Gate) {\n      Open => {\n        return \"open\";\n      };\n      Closed => label();\n    }\n    \
                     val all = ids();\n    for (val id of all) {\n      return \"loop\";\n    }\n    \
                     disjoint {\n      note();\n      {\n        note();\n        return \"arm\";\n      }\n    }\n    \
                     val s = match (t by Gate) {\n      Open => {\n        match (t by Gate) {\n          Open => {\n            return \"inner\";\n          };\n          Closed => note();\n        }\n        return label();\n      };\n      Closed => label();\n    };\n  }\n}\n",
                    &[],
                    &[
                        ("DEC_REQ17", "return label();\n    }"),
                        ("DEC_REQ17", "return \"caught\""),
                        ("DEC_REQ17", "return \"open\""),
                        ("DEC_REQ17", "return \"loop\""),
                        ("DEC_REQ17", "return \"arm\""),
                        ("DEC_REQ17", "return \"inner\""),
                    ],
                );
            },
        );
        t.case(
            "DEC_REQ18: 位置は、デコレータの宣言。`catches` の節がいくつあっても、宣言ごとに一つ。本体のない宣言は、当たらない",
            || {
                assert_decorated(
                    "namespace a {\n  exception E;\n  exception F;\n  \
                     decorator fn bodied(next: fn): catches E recovers catches F ignores {\n    next();\n  }\n  \
                     decorator fn bare(): catches E recovers;\n}\n",
                    &[],
                    &[("DEC_REQ18", "decorator fn bodied")],
                );
            },
        );
        t.case(
            "DEC_REQ22: 位置は、デコレータの宣言（付けた印を含む）。節と本体と `@entry` のどれでも、宣言ごとに一つ",
            || {
                assert_decorated(
                    "namespace a {\n  exception E;\n  fn note();\n  \
                     @hint decorator fn thrower(): throws E;\n  \
                     @hint decorator fn many(next: fn): throws E outer throws E {\n    next();\n  }\n  \
                     @entry @hint decorator fn door();\n  \
                     decorator fn carrier(): implicit calls note;\n  \
                     @hint decorator fn carried(): implicit calls note;\n  \
                     @hint decorator fn plain(text: string);\n}\n",
                    &[],
                    &[
                        ("DEC_REQ22", "@hint decorator fn thrower"),
                        ("DEC_REQ22", "@hint decorator fn many"),
                        ("DEC_REQ22", "@entry @hint"),
                        ("DEC_REQ22", "@hint decorator fn carried"),
                    ],
                );
            },
        );
        t.case(
            "REL_REQ1: 二度目からの例外ごとに一つ。位置は、デコレータの宣言。`throws` と `outer throws` は、別に数える",
            || {
                assert_decorated(
                    "namespace a {\n  exception E;\n  exception F;\n  \
                     decorator fn d(): throws E, F throws E, E outer throws F, F;\n  \
                     decorator fn split(): throws E outer throws E;\n}\n",
                    &[],
                    &[
                        ("REL_REQ1", "decorator fn d"),
                        ("REL_REQ1", "decorator fn d"),
                        ("REL_REQ1", "decorator fn d"),
                    ],
                );
            },
        );
        t.case(
            "REL_REQ4: `prevents` と `keeps` を両方持つ節（`outer throws` も）ごとに一つ。位置は、デコレータの宣言",
            || {
                assert_decorated(
                    "namespace a {\n  exception E;\n  exception F;\n  \
                     decorator fn d(): throws E keeps effects prevents effects throws F prevents effects keeps effects;\n  \
                     decorator fn outside(): outer throws E keeps effects prevents effects;\n  \
                     decorator fn split(): throws E prevents effects throws F keeps effects;\n}\n",
                    &[],
                    &[("REL_REQ4", "decorator fn d"), ("REL_REQ4", "decorator fn d"), ("REL_REQ4", "decorator fn outside")],
                );
            },
        );
        t.case(
            "STATE_REQ3: 要素が、省略できる型の、`list` の状態（`T?[]`、`list<nullable<T>>`、`single<list<T?>>` も）。位置は、状態の宣言。`single` と `nullable` の状態と、要素の中の、省略できる型は、誤りにしない",
            || {
                assert_stated(
                    "namespace a {\n  model M { id: string; }\n  state many: M?[];\n  state nested: list<nullable<M>>;\n  state wrapped: single<list<M?>>;\n  state fine: list<M>;\n  state maybe: nullable<M>;\n  state inner: list<M?[]>;\n  state one: single<M?>;\n}\n",
                    &[],
                    &[
                        ("STATE_REQ3", "state many"),
                        ("STATE_REQ3", "state nested"),
                        ("STATE_REQ3", "state wrapped"),
                    ],
                );
            },
        );
        t.case(
            "STATE_REQ1: `single` の状態への `post` と `delete`。位置は、効果の宣言。`single` への `put` と、`list` と `nullable` の状態への操作は、誤りにしない",
            || {
                assert_stated(
                    "namespace a {\n  state s: single<string>;\n  state l: list<string>;\n  state n: nullable<string>;\n  effect fn put(): effects s.put;\n  effect fn post(): effects s.post;\n  effect fn del(): effects s.delete;\n  effect fn lpost(): effects l.post;\n  effect fn ldel(): effects l.delete;\n  effect fn npost(): effects n.post;\n  effect fn ndel(): effects n.delete;\n}\n",
                    &[],
                    &[
                        ("STATE_REQ1", "effect fn post"),
                        ("STATE_REQ1", "effect fn del"),
                    ],
                );
            },
        );
        t.case(
            "STATE_REQ8: 操作に合わない行の遷移（ない側のケースは、`as none` のケースも、値がないことだけに当たる `as else` のケースも）。`post` は、`as else` と、ない側のケース。`put` は、ない側のケース。`delete` は、`as else` と、ない側でないケース（ない側のケースを持たない分類も）。位置は、効果の宣言",
            || {
                assert_stated(
                    "namespace a {\n  model Order { id: string; }\n  model Job { id: string; }\n  state orders: list<Order>;\n  classify Stage of Order { Draft; Shipped; }\n  classify Life of Order? { Open: Order? as Order; Absent: Order? as none; }\n  classify Work of Job? { Queued: Job? as Job; Gone: Job? as none; }\n  effect fn p1(order: Order): effects orders.post as Life.Absent;\n  effect fn p2(order: Order): effects orders.post as else;\n  effect fn p3(order: Order): effects orders.post as Life.Open;\n  effect fn p4(order: Order): effects orders.post;\n  effect fn u1(order: Order): effects orders.put as Life.Absent;\n  effect fn u2(order: Order): effects orders.put as else;\n  effect fn u3(order: Order): effects orders.put as Stage.Shipped;\n  effect fn d1(order: Order): effects orders.delete as Stage.Shipped;\n  effect fn d2(order: Order): effects orders.delete as Life.Open;\n  effect fn d3(order: Order): effects orders.delete as else;\n  effect fn d4(order: Order): effects orders.delete as Life.Absent;\n  effect fn d5(order: Order): effects orders.delete;\n  classify Known of Order? { Found: Order? as Order; Missing: Order? as else; }\n  effect fn k1(order: Order): effects orders.post as Known.Missing;\n  effect fn k2(order: Order): effects orders.delete as Known.Missing;\n}\n",
                    &[],
                    &[
                        ("STATE_REQ8", "effect fn p1"),
                        ("STATE_REQ8", "effect fn p2"),
                        ("STATE_REQ8", "effect fn u1"),
                        ("STATE_REQ8", "effect fn d1"),
                        ("STATE_REQ8", "effect fn d2"),
                        ("STATE_REQ8", "effect fn d3"),
                        ("STATE_REQ8", "effect fn k1"),
                    ],
                );
            },
        );
        t.case(
            "STATE_REQ8: `put` と `delete` の行の引数を、ない側のケースに絞り込んだ型（`as` を書かない効果も）。位置は、その引数で、効果ごとに一つ。`post` の行の引数、ない側のケースを含まない型、行の引数でない引数、二つある行の引数は、誤りにしない",
            || {
                assert_stated(
                    "namespace a {\n  model Order { id: string; }\n  model Job { id: string; }\n  state orders: list<Order>;\n  classify Stage of Order { Draft; Shipped; }\n  classify Life of Order? { Open: Order? as Order; Absent: Order? as none; }\n  classify Work of Job? { Queued: Job? as Job; Gone: Job? as none; }\n  effect fn u1(first: Order on Life.Absent): effects orders.put as Life.Open;\n  effect fn u2(second: Order on Life.Open | Life.Absent): effects orders.put;\n  effect fn d1(third: Order on Life.Absent): effects orders.delete as Life.Absent;\n  effect fn d2(fourth: Order on Life.Absent): effects orders.delete as else;\n  effect fn p1(fifth: Order on Life.Absent): effects orders.post;\n  effect fn ok1(order: Order on Life.Open): effects orders.put;\n  effect fn ok2(order: Order on Stage.Draft): effects orders.delete;\n  effect fn ok3(order: Order, job: Job on Work.Gone): effects orders.put;\n  effect fn ok4(job: Job on Work.Gone): effects orders.put;\n  effect fn two(left: Order on Life.Absent, right: Order): effects orders.put;\n}\n",
                    &[],
                    &[
                        ("STATE_REQ8", "first: Order"),
                        ("STATE_REQ8", "second: Order"),
                        ("STATE_REQ8", "third: Order"),
                        ("STATE_REQ8", "fourth: Order"),
                    ],
                );
            },
        );
        t.case(
            "STATE_REQ8: IR 生成が、STATE_REQ7 にした行の遷移（`classify` か `param` が、代わり）の形は、見ない。行の引数の型は、見る。要素の型が、代わりを含む状態は、行の引数を持たない",
            || {
                assert_stated(
                    "namespace a {\n  model Order { id: string; }\n  model Job { id: string; }\n  state orders: list<Order>;\n  classify Stage of Order { Draft; Shipped; }\n  classify Life of Order? { Open: Order? as Order; Absent: Order? as none; }\n  classify Work of Job? { Queued: Job? as Job; Gone: Job? as none; }\n  effect fn a(order: Order): effects orders.delete as Stage.Packed;\n  effect fn b(): effects orders.post as else;\n  effect fn c(row: Order on Life.Absent): effects orders.put as Stage.Packed;\n  state bad: list<Nope>;\n  classify Lost of Nope? { Here: Nope? as Nope; Gone: Nope? as none; }\n  effect fn d(x: Nope on Lost.Gone): effects bad.put;\n}\n",
                    &[
"RES_REQ1","RES_REQ1","RES_REQ1","RES_REQ1","RES_REQ1","RES_REQ1","STATE_REQ7","STATE_REQ7","STATE_REQ7"],
                    &[
                        ("STATE_REQ8", "row: Order"),
                    ],
                );
            },
        );
        t.case(
            "REL_REQ1: 効果の `throws` の、二度目からの例外ごとに一つ。位置は、効果の宣言",
            || {
                assert_stated(
                    "namespace a {\n  model M { id: string; }\n  state rows: list<M>;\n  exception E;\n  exception F;\n  effect fn add(m: M): throws E, F, E, E effects rows.post;\n  effect fn fine(m: M): throws E, F effects rows.put;\n}\n",
                    &[],
                    &[
                        ("REL_REQ1", "effect fn add"),
                        ("REL_REQ1", "effect fn add"),
                    ],
                );
            },
        );
        t.case(
            "BIND_REQ6: `list` の状態の `bind`。位置は、`bind`。`single` と `nullable` の状態は、誤りにしない",
            || {
                assert_stated(
                    "namespace a {\n  state items: list<string>;\n  state one: single<string>;\n  state maybe: nullable<int>;\n  bind items to a.*;\n  bind one to a.*;\n  bind maybe to a.*;\n}\n",
                    &[],
                    &[
                        ("BIND_REQ6", "bind items"),
                    ],
                );
            },
        );
    }

    fn lint_req2(&self, t: &mut Suite) {
        t.case(
            "設定がなければ、`@configurable` の既定の重さ。`@configurable` のない規則は、error",
            || {
                let rules = rules();
                assert!(rules.iter().any(|(_, configurable)| configurable.is_some()));
                assert!(rules.iter().any(|(_, configurable)| configurable.is_none()));
                for (code, configurable) in rules {
                    let want = match &configurable {
                        Some((_, level)) => severity(level),
                        None => Severity::Error,
                    };
                    assert_eq!(
                        reported(&[error_of(&code)], &[]),
                        vec![diagnostic_of(&code, want)],
                        "{code}"
                    );
                }
            },
        );
        t.case(
            "鍵が同じ設定の重さにする。`off` は、診断にしない",
            || {
                for (code, configurable) in rules() {
                    let Some((key, _)) = configurable else {
                        continue;
                    };
                    let errors = [error_of(&code)];
                    assert_eq!(
                        reported(&errors, &[(&key, Level::Error)]),
                        vec![diagnostic_of(&code, Severity::Error)],
                        "{code}"
                    );
                    assert_eq!(
                        reported(&errors, &[("other", Level::Off), (&key, Level::Warning)]),
                        vec![diagnostic_of(&code, Severity::Warning)],
                        "{code}"
                    );
                    assert_eq!(reported(&errors, &[(&key, Level::Off)]), vec![], "{code}");
                }
            },
        );
        t.case(
            "`@configurable` のない規則は、設定で変わらない。ほかの規則の鍵の設定も、読まない",
            || {
                let rules = rules();
                let keys: Vec<String> = rules
                    .iter()
                    .filter_map(|(_, configurable)| Some(configurable.as_ref()?.0.clone()))
                    .collect();
                let mut settings: Vec<(&str, Level)> =
                    keys.iter().map(|key| (key.as_str(), Level::Off)).collect();
                for (code, configurable) in &rules {
                    if configurable.is_none() {
                        settings.push((code.as_str(), Level::Off));
                        assert_eq!(
                            reported(&[error_of(code)], &settings),
                            vec![diagnostic_of(code, Severity::Error)],
                            "{code}"
                        );
                        settings.pop();
                    }
                }
                let naming = [("unused-val", Level::Off), ("NAME_REQ1", Level::Off)];
                assert_eq!(
                    reported(&[error_of("NAME_REQ1")], &naming),
                    vec![diagnostic_of("NAME_REQ1", Severity::Warning)]
                );
            },
        );
        t.case(
            "並びは、誤りの並び。捨てた誤りの前後も、そのまま",
            || {
                let errors = [
                    error_of("NS_REQ6"),
                    error_of("WIRE_REQ8"),
                    error_of("NAME_REQ1"),
                    error_of("DEC_REQ13"),
                ];
                assert_eq!(
                    reported(&errors, &[("unused-val", Level::Off)]),
                    vec![
                        diagnostic_of("NS_REQ6", Severity::Error),
                        diagnostic_of("NAME_REQ1", Severity::Warning),
                        diagnostic_of("DEC_REQ13", Severity::Error),
                    ]
                );
            },
        );
    }

    fn lint_req3(&self, t: &mut Suite) {
        t.case("段 `declared`: 名前空間の順、宣言の順。一つの宣言の中は、判定の順", || {
            assert_declared(
                "namespace b {\n  fn hidden();\n  model low { id: string; }\n}\n\
                 namespace a {\n  model M { id: string; }\n  exception Broken;\n  state rows: list<M>;\n  \
                 implicit fn check(): throws Broken;\n  \
                 decorator fallback(target: any op) for read fn;\n  \
                 decorator checked for read fn: implicit calls check;\n  \
                 @fallback(b.hidden)\n  @fallback(check) // 二度目\n  @checked\n  read fn All(): M[] reads rows;\n  \
                 export decorator Named = fallback(b.hidden);\n}\n",
                &[
                    ("NAME_REQ1", "model low"),
                    ("NAME_REQ1", "@fallback(b.hidden)\n"),
                    ("NS_REQ4", "@fallback(b.hidden)\n"),
                    ("DEC_REQ13", "@fallback(check) // 二度目"),
                    ("DEC_REQ28", "@checked\n"),
                    ("NAME_REQ1", "export decorator Named"),
                    ("NS_REQ6", "decorator fallback"),
                    ("NS_REQ4", "export decorator Named"),
                ],
            );
        });
        t.case(
            "段 `classified`: 名前空間の順、宣言の順。一つの分類の中は、判定の順",
            || {
                assert_classified(
                    "namespace b {\n  classify Late of never { }\n}\n\
                 namespace a {\n  model M { id: string; }\n  \
                 classify Actor of never {\n    Customer: M as M;\n    Customer;\n  }\n  \
                 classify First of never { }\n}\n",
                    &[],
                    &[
                        ("CLS_REQ2", "classify Late"),
                        ("CLS_REQ1", "Customer;"),
                        ("CLS_REQ9", "M as M"),
                        ("CLS_REQ2", "classify First"),
                    ],
                );
            },
        );
        t.case(
            "段 `decorated`: 名前空間の順、宣言の順。一つの宣言の中は、判定の順",
            || {
                assert_decorated(
                    "namespace b {\n  exception Late;\n  decorator fn late(): catches Late recovers throws Late;\n}\n\
                 namespace a {\n  exception E;\n  \
                 @hint decorator fn all(next: fn): catches E recovers throws E, E keeps effects prevents effects {\n    next();\n    return \"x\";\n  }\n}\n",
                    &[],
                    &[
                        ("DEC_REQ6", "decorator fn late"),
                        ("DEC_REQ6", "@hint"),
                        ("DEC_REQ17", "return"),
                        ("DEC_REQ18", "@hint"),
                        ("DEC_REQ22", "@hint"),
                        ("REL_REQ1", "@hint"),
                        ("REL_REQ4", "@hint"),
                    ],
                );
            },
        );
        t.case(
            "段 `stated`: 名前空間の順、宣言の順で、`bind` は、どの宣言よりも後ろ。一つの宣言の中は、判定の順",
            || {
                assert_stated(
                    "namespace b {\n  state items: list<string?>;\n  bind items to b.*;\n}\nnamespace a {\n  exception E;\n  state one: single<string>;\n  classify Life of string? { Here: string? as string; Gone: string? as none; }\n  effect fn all(row: string on Life.Gone): throws E, E effects one.delete;\n  state late: list<string?>;\n}\n",
                    &[],
                    &[
                        ("STATE_REQ3", "state items"),
                        ("STATE_REQ1", "effect fn all"),
                        ("STATE_REQ8", "row: string"),
                        ("REL_REQ1", "effect fn all"),
                        ("STATE_REQ3", "state late"),
                        ("BIND_REQ6", "bind items"),
                    ],
                );
            },
        );
    }
}

#[test]
fn requirements() {
    run_requirements(&Cases);
}
