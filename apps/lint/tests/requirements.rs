//! リンターの、要求ごとのテスト（`spec/lint.hozo` の `hozo.lint.Requirement`）。
//!
//! 相乗り `rust-design` が出す口 `Requirements` を実装し、`run_requirements` で走らせる。
//!
//! - 規則ごとの例（`tests/rules/`）が確かめる場合は、`tests/rules.rs` が持つ。ここが持つのは、例にない場合。
//! - IR は、仕様の文字列を、op `hozo.analyzer.analyze` に渡して作る。IR 生成が返す診断のコードも、ケースごとに書く。
//! - 誤りは、書いてある段の葉（`Lint::declared`）を、じかに呼んで得る。期待は、コードと、位置の始まり（仕様の文字列の中の、
//!   一度だけ現れる綴りの頭）。メッセージの文面は、仕様が決めていないので、比べない。

mod common;

use common::{
    assert_errors, diagnostic_of, emitting, error_of, head, program_across, program_with, target,
    OTHER, PATH, VOCABULARY,
};
use hozo_common::generated::{Diagnostic, Severity};
use hozo_ir::generated::{Decl, Program};
use hozo_lint::generated::rust_design::{run_requirements, Requirements};
use hozo_lint::generated::{Emitting, Leaves, Level, Limits, LintError, Setting, Target};
use hozo_lint::Lint;
use hozo_runtime::testing::Suite;

struct Cases;

/// 段 `declared` の誤り。
fn declared(program: &Program) -> Vec<LintError> {
    Lint.declared(&hozo_lint::ops(), program)
        .unwrap_or_else(|err| panic!("declared: want no error, got {err}"))
}

/// 段 `targeted` の誤り。
fn targeted(program: &Program, all: &Emitting) -> Vec<LintError> {
    Lint.targeted(&hozo_lint::ops(), program, all)
        .unwrap_or_else(|err| panic!("targeted: want no error, got {err}"))
}

/// 単位 `all.targets[at]` の、対象の宣言に付けたデコレータの、付けた先。
fn holders(program: &Program, all: &Emitting, at: usize) -> Vec<String> {
    let found = Lint
        .attachments(program, &all.targets[at], all)
        .unwrap_or_else(|err| panic!("attachments: want no error, got {err}"));
    found.into_iter().map(|each| each.holder).collect()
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

/// 段 `signed` の誤り。
fn signed(program: &Program) -> Vec<LintError> {
    Lint.signed(&hozo_lint::ops(), program)
        .unwrap_or_else(|err| panic!("signed: want no error, got {err}"))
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

/// 仕様 `content` の、IR 生成の診断のコードが `codes` で、段 `signed` の誤りが、`wants` であることを確かめる。
fn assert_signed(content: &str, codes: &[&str], wants: &[(&str, &str)]) {
    assert_stage(signed, program_with(content, None, codes), content, wants);
}

/// 仕様 `content` の、IR 生成の診断のコードが `codes` で、段 `wired` の誤りが、`wants` であることを確かめる。上限 `limits` は、
/// `val` の数と、入れ子の点数。
fn assert_wired(content: &str, limits: (i64, i64), codes: &[&str], wants: &[(&str, &str)]) {
    let limits = Limits {
        max_bindings: limits.0,
        max_nesting: limits.1,
    };
    let program = program_with(content, None, codes);
    let errors = Lint
        .wired(&hozo_lint::ops(), &program, &limits)
        .unwrap_or_else(|err| panic!("wired: want no error, got {err}"));
    assert_errors(errors, content, wants);
}

/// 仕様 `content` の、段 `branched` の誤りが、`wants` であることを確かめる。
fn assert_branched(content: &str, wants: &[(&str, &str)]) {
    let program = program_with(content, None, &[]);
    let errors = Lint
        .branched(&hozo_lint::ops(), &program)
        .unwrap_or_else(|err| panic!("branched: want no error, got {err}"));
    assert_errors(errors, content, wants);
}

/// 段 `stage` が、`content` の IR `program` から返す誤りが、`wants`（コードと、位置の頭の綴り）であることを確かめる。
fn assert_stage(
    stage: fn(&Program) -> Vec<LintError>,
    program: Program,
    content: &str,
    wants: &[(&str, &str)],
) {
    assert_errors(stage(&program), content, wants);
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
        t.case(
            "STATE_REQ2: 運ぶ効果ごとに一つ。名前だけの union は、メンバーごと。直に書いた効果の持ち主は、その状態の名前空間。前の適用が運んだ効果は、数えない。位置は、適用",
            || {
                assert_signed(
                    "namespace a {\n  state s: list<string>;\n  effect fn e(x: string): effects s.post;\n  effect fn f(x: string): effects s.post;\n  union Both { e; f; }\n  decorator fn doing(...targets: any effect): effects targets;\n  decorator fn posting(): effects s.post;\n  decorator fn again(): effects e;\n}\nnamespace b {\n  @a.doing(a.Both)\n  @a.again\n  @a.posting\n  fn carried(x: string, y: string);\n}\n",
                    &[],
                    &[
                        ("STATE_REQ2", "@a.doing(a.Both)"),
                        ("STATE_REQ2", "@a.doing(a.Both)"),
                        ("STATE_REQ2", "@a.posting"),
                    ],
                );
            },
        );
        t.case(
            "STATE_REQ2: `halts` の効果は、別の名前空間のものだけ。`recovers` と `ignores` の節は、見ない",
            || {
                assert_signed(
                    "namespace a {\n  state s: single<string>;\n  effect fn e(): effects s.put;\n  exception X;\n  decorator fn haltWith(h: any effect): catches X halts h;\n  decorator fn recover(): catches X recovers;\n  fn leaf(): throws X;\n  @haltWith(e)\n  fn own() {\n    leaf();\n  }\n}\nnamespace b {\n  exception Y;\n  decorator fn recover(): catches Y recovers;\n  fn leaf(): throws a.X, Y;\n  @a.haltWith(a.e)\n  @recover\n  fn far() {\n    leaf();\n  }\n}\n",
                    &[],
                    &[("STATE_REQ2", "@a.haltWith(a.e)")],
                );
            },
        );
        t.case(
            "READS_REQ1: 運ぶ状態と read ごとに一つ。前の適用が運んだものは、数えない。位置は、適用",
            || {
                assert_signed(
                    "namespace a {\n  state own: list<string>;\n  decorator fn from(...tables: any state): reads tables;\n  decorator fn fromUsers(): reads b.users;\n  decorator fn fromRead(): reads b.firstUser;\n  @from(own, b.users, b.token)\n  @fromUsers\n  @fromRead\n  fn k(): string[];\n}\nnamespace b {\n  state users: list<string>;\n  state token: nullable<string>;\n  read fn firstUser(): string? reads users;\n}\n",
                    &[],
                    &[
                        ("READS_REQ1", "@from(own, b.users, b.token)"),
                        ("READS_REQ1", "@from(own, b.users, b.token)"),
                        ("READS_REQ1", "@fromRead"),
                    ],
                );
            },
        );
        t.case(
            "STATE_REQ1: op の `effects` の節に、直に書いた、`single` の状態への、`put` でない操作ごとに一つ。位置は、op。`list` の状態と、宣言した効果は、誤りにしない",
            || {
                assert_signed(
                    "namespace a {\n  state title: single<string>;\n  state rows: list<string>;\n  effect fn retitle(t: string): effects title.put;\n  fn g(): effects title.put, title.post, rows.post, title.delete, retitle {\n    title.put(\"t\");\n    rows.post(\"r\");\n    retitle(\"u\");\n  }\n}\n",
                    &[],
                    &[
                        ("STATE_REQ1", "fn g"),
                        ("STATE_REQ1", "fn g"),
                        ("EFF_REQ2", "fn g"),
                        ("EFF_REQ2", "fn g"),
                    ],
                );
            },
        );
        t.case(
            "EFF_REQ2: 効果ごとに一つ（二度書いても、一つ）。`calls` の節の op も、見る。葉の op と、循環の op は、見ない",
            || {
                assert_signed(
                    "namespace a {\n  state s: list<string>;\n  effect fn e(x: string): effects s.post;\n  effect fn f(x: string): effects s.post;\n  fn doing(x: string): effects e {\n    e(x);\n  }\n  fn twice(x: string): effects f, e, f {\n    e(x);\n  }\n  fn called(x: string): effects e, f calls doing;\n  fn turn(x: string): effects f {\n    back(x);\n  }\n  fn back(x: string): effects f calls turn;\n  fn self1(x: string): effects f {\n    self1(x);\n  }\n}\n",
                    &[],
                    &[("EFF_REQ2", "fn twice"), ("EFF_REQ2", "fn called")],
                );
            },
        );
        t.case(
            "EFF_REQ2 と READS_REQ2: 循環は、付けた、本体を持つデコレータの本体の呼び出しも、辿る",
            || {
                assert_signed(
                    "namespace a {\n  state s: list<string>;\n  effect fn e(x: string): effects s.post;\n  fn note(x: string);\n  decorator fn around(next: fn) {\n    wrapped(\"x\");\n    next();\n  }\n  @around\n  fn wrapped(x: string): reads s effects e {\n    note(x);\n  }\n  fn plain(x: string): reads s effects e {\n    note(x);\n  }\n}\n",
                    &[],
                    &[("EFF_REQ2", "fn plain"), ("READS_REQ2", "fn plain")],
                );
            },
        );
        t.case(
            "READS_REQ2: 状態ごとに一つ（read の名前で書いても、その宛先の状態で数える）。宛先を持たない read は、数えない。葉の op と、循環の op は、見ない",
            || {
                assert_signed(
                    "namespace a {\n  state users: list<string>;\n  state token: nullable<string>;\n  read fn byId(id: string): string? reads users;\n  fn fallback(): string;\n  fn both(): string reads byId, users, token, byId {\n    return fallback();\n  }\n  fn some(id: string): string? reads users, token {\n    return byId(id);\n  }\n  fn self1(): string reads users {\n    return self1();\n  }\n}\n",
                    &[],
                    &[
                        ("READS_REQ2", "fn both"),
                        ("READS_REQ2", "fn both"),
                        ("READS_REQ2", "fn some"),
                    ],
                );
            },
        );
        t.case(
            "EFF_REQ2、READS_REQ2、REL_REQ2、DEC_REQ14: 本体が、代わりの名前を呼ぶ op と、節の、代わりの名前は、見ない",
            || {
                assert_signed(
                    "namespace a {\n  state s: list<string>;\n  effect fn e(x: string): effects s.post;\n  exception E;\n  decorator fn recoverE(): catches E recovers;\n  fn note();\n  @recoverE\n  fn f(): reads s effects e {\n    nope();\n  }\n  fn g(): throws E keeps effects {\n    nope();\n  }\n  fn h(): reads lost effects gone {\n    note();\n  }\n}\n",
                    &["RES_REQ1", "RES_REQ1", "RES_REQ1", "RES_REQ1"],
                    &[],
                );
            },
        );
        t.case(
            "REL_REQ1: op の `throws` の節を通して、二度目からの例外ごとに一つ。REL_REQ4: 両方を持つ節ごとに一つ。位置は、op",
            || {
                assert_signed(
                    "namespace a {\n  state s: list<string>;\n  effect fn e(): effects s.post;\n  exception E;\n  exception F;\n  decorator fn doing(...targets: any effect): effects targets;\n  @doing(e)\n  fn twice(): throws E, F, E throws E;\n  @doing(e)\n  fn mixed(): throws E prevents effects keeps effects throws F keeps effects prevents effects;\n  @doing(e)\n  fn fine(): throws E prevents effects throws F keeps effects;\n}\n",
                    &[],
                    &[
                        ("REL_REQ1", "@doing(e)\n  fn twice"),
                        ("REL_REQ1", "@doing(e)\n  fn twice"),
                        ("REL_REQ4", "@doing(e)\n  fn mixed"),
                        ("REL_REQ4", "@doing(e)\n  fn mixed"),
                    ],
                );
            },
        );
        t.case(
            "REL_REQ2: op ごとに一つ。効果を持つかは、デコレータを当てた後の型で決める。`prevents` も `keeps` も持たない `throws` は、誤りにしない",
            || {
                assert_signed(
                    "namespace a {\n  state s: list<string>;\n  effect fn e(): effects s.post;\n  exception E;\n  exception F;\n  decorator fn doing(...targets: any effect): effects targets;\n  fn bare(): throws E prevents effects throws F keeps effects;\n  fn plain(): throws E, F;\n  @doing(e)\n  fn carried(): throws E prevents effects;\n}\n",
                    &[],
                    &[("REL_REQ2", "fn bare")],
                );
            },
        );
        t.case(
            "DEC_REQ4: `ignores` を持つ適用ごとに一つ。`recovers` と `halts` の適用と、値を返さない op は、誤りにしない",
            || {
                assert_signed(
                    "namespace a {\n  state s: single<string>;\n  effect fn e(): effects s.put;\n  exception E;\n  exception F;\n  exception G;\n  decorator fn ignoreE(): catches E ignores;\n  decorator fn mixed(): catches F recovers catches G ignores;\n  decorator fn recoverF(): catches F recovers;\n  decorator fn haltG(): catches G halts e;\n  fn leaf(): string throws E, F, G;\n  fn quiet(): throws E, F, G;\n  @ignoreE\n  @recoverF\n  @haltG\n  fn valued(): string {\n    return leaf();\n  }\n  @mixed\n  fn valued2(): string {\n    return leaf();\n  }\n  @ignoreE\n  @mixed\n  fn silent() {\n    quiet();\n  }\n}\n",
                    &[],
                    &[("DEC_REQ4", "@ignoreE\n  @recoverF"), ("DEC_REQ4", "@mixed\n  fn valued2")],
                );
            },
        );
        t.case(
            "DEC_REQ5: 見るのは、デコレータを当てる前の型。状態が `unknown` の効果も、誤り。ほかのデコレータが運ぶ効果と、`ignores` と `halts` の節と、当てる前の型が投げない例外は、見ない",
            || {
                assert_signed(
                    "namespace a {\n  state s: list<string>;\n  effect fn e(): effects s.post;\n  effect fn f(): effects s.post;\n  exception E;\n  exception F;\n  decorator fn recoverE(): catches E recovers;\n  decorator fn recoverF(): catches F recovers;\n  decorator fn ignoreE(): catches E ignores;\n  decorator fn doing(...targets: any effect): effects targets;\n  fn fail(): throws E;\n  fn write(): effects e { e(); }\n  @doing(f)\n  fn unsure(): throws E;\n  @recoverE\n  @doing(e)\n  fn carried() {\n    fail();\n  }\n  @recoverE\n  fn unknown1() {\n    unsure();\n  }\n  @ignoreE\n  @recoverF\n  fn other() {\n    fail();\n    write();\n  }\n}\n",
                    &[],
                    &[("DEC_REQ5", "@recoverE\n  fn unknown1"),
                        ("DEC_REQ14", "@recoverF"),],
                );
            },
        );
        t.case(
            "DEC_REQ14: `throws` の節に書いた例外は、当てる前の型にある。引数で渡した例外は、渡した例外ごとに見る。本体を持つデコレータは、見ない",
            || {
                assert_signed(
                    "namespace a {\n  exception E;\n  exception F;\n  decorator fn catching(...caught: any exception): catches caught recovers;\n  decorator fn around(next: fn) {\n    next();\n  }\n  fn leaf();\n  @catching(E)\n  fn written(): throws E {\n    leaf();\n  }\n  @catching(E, F)\n  @around\n  fn passed(): throws F {\n    leaf();\n  }\n  @catching(E, F)\n  fn leafOp();\n}\n",
                    &[],
                    &[
                        ("DEC_REQ14", "@catching(E, F)\n  @around"),
                        ("DEC_REQ14", "@catching(E, F)\n  fn leafOp"),
                        ("DEC_REQ14", "@catching(E, F)\n  fn leafOp"),
                    ],
                );
            },
        );
        t.case(
            "DEC_REQ29: 一つのデコレータが、二つの節で、同じ例外を受けても、誤りにしない。受ける例外のうち、一つでも、前の適用が受けていれば、誤り",
            || {
                assert_signed(
                    "namespace a {\n  state s: single<string>;\n  effect fn e(): effects s.put;\n  exception E;\n  exception F;\n  exception G;\n  decorator fn both(): catches E, F recovers;\n  decorator fn haltF(): catches F, G halts e;\n  decorator fn onlyG(): catches G recovers;\n  fn leaf(): throws E, F, G;\n  @both\n  @haltF\n  @onlyG\n  fn all() {\n    leaf();\n  }\n  @onlyG\n  @both\n  fn apart() {\n    leaf();\n  }\n}\n",
                    &[],
                    &[("DEC_REQ29", "@haltF"), ("DEC_REQ29", "@onlyG\n  fn all")],
                );
            },
        );
        t.case(
            "DEC_REQ20: 適用ごとに一つ。`export` の op と、op の名前空間の `export` のない op は、呼べる。`for` の並び、`throw` の引数、`??` の両辺、並びの要素に書いた状態も、触れたもの",
            || {
                assert_signed(
                    "namespace a {\n  exception Bad(why: string);\n  state names: list<string>;\n  state current: nullable<string>;\n  export fn show(text: string);\n  export fn showAll(texts: string[]);\n  fn hidden();\n  decorator fn fine(next: fn) {\n    show(\"x\");\n    b.local();\n    next();\n  }\n  decorator fn loops(next: fn) {\n    for (val name of names) {\n      show(name);\n    }\n    next();\n  }\n  decorator fn falls(next: fn) {\n    show(current ?? \"none\");\n    next();\n  }\n  decorator fn lists(next: fn) {\n    showAll([\"x\", current ?? \"none\"]);\n    next();\n  }\n  decorator fn many(next: fn) {\n    hidden();\n    hidden();\n    next();\n  }\n}\nnamespace b {\n  fn local();\n  @a.fine\n  fn f();\n  @a.loops\n  fn g();\n  @a.falls\n  fn h();\n  @a.lists\n  fn i();\n  @a.many\n  fn j();\n}\n",
                    &[],
                    &[
                        ("DEC_REQ20", "@a.loops"),
                        ("DEC_REQ20", "@a.falls"),
                        ("DEC_REQ20", "@a.lists"),
                        ("DEC_REQ20", "@a.many"),
                    ],
                );
            },
        );
        t.case(
            "DEC_REQ21: アームのブロックの中の後ろと、`for` の中の後ろも、後ろ。`catch` のブロックの中は、見ない。包んだ関数の呼び出しが、最後なら、誤りにしない",
            || {
                assert_signed(
                    "namespace a {\n  exception Denied;\n  exception Shut;\n  model Ticket { ok: boolean; }\n  classify Gate of Ticket { Open; Closed; }\n  fn ticket(): Ticket;\n  fn record();\n  decorator fn inArm(next: fn) {\n    val now = ticket();\n    match (now by Gate) {\n      Open => {\n        next();\n        record();\n      };\n      Closed => throw Shut;\n    }\n  }\n  decorator fn lastInArm(next: fn) {\n    val now = ticket();\n    match (now by Gate) {\n      Open => {\n        record();\n        next();\n      };\n      Closed => throw Shut;\n    }\n  }\n  decorator fn afterArm(next: fn) {\n    val now = ticket();\n    match (now by Gate) {\n      Open => {\n        record();\n        next();\n      };\n      Closed => throw Shut;\n    }\n    record();\n  }\n  decorator fn before(next: fn) {\n    record();\n    record();\n    next();\n  }\n  @inArm\n  fn a1(): never throws Denied;\n  @lastInArm\n  fn a2(): never throws Denied;\n  @afterArm\n  fn a3(): never throws Denied;\n  @before\n  fn a4(): never throws Denied;\n  @inArm\n  fn a5(): string throws Denied;\n}\n",
                    &[],
                    &[("DEC_REQ21", "@inArm\n  fn a1"), ("DEC_REQ21", "@afterArm")],
                );
            },
        );
        t.case(
            "DEC_REQ23: 入れ子の `try` も、見る。包んだ関数の呼び出しで始まらない `try` と、`catch` のブロックが「返らない」の `try` は、誤りにしない",
            || {
                assert_signed(
                    "namespace a {\n  exception Failed;\n  model Ticket { ok: boolean; }\n  classify Gate of Ticket { Open; Closed; }\n  fn ticket(): Ticket;\n  fn note();\n  decorator fn nested(next: fn) {\n    val now = ticket();\n    match (now by Gate) {\n      Open => {\n        try {\n          next();\n        } catch (e) {\n          note();\n        }\n      };\n      Closed => throw Failed;\n    }\n  }\n  decorator fn noteFirst(next: fn) {\n    try {\n      note();\n    } catch (e) {\n      note();\n    }\n    next();\n  }\n  decorator fn rethrows(next: fn) {\n    try {\n      next();\n    } catch (e) {\n      throw e;\n    }\n  }\n  @nested\n  fn a1(): string throws Failed;\n  @noteFirst\n  fn a2(): string throws Failed;\n  @rethrows\n  fn a3(): string throws Failed;\n  @nested\n  fn a4(): throws Failed;\n}\n",
                    &[],
                    &[("DEC_REQ23", "@nested\n  fn a1")],
                );
            },
        );
        t.case(
            "EFF_REQ2: `calls` の節が、代わりの名前を呼ぶ op と、本体が、代わりの状態への操作を、直に呼ぶ op は、見ない",
            || {
                assert_signed(
                    "namespace a {\n  state s: list<string>;\n  effect fn e(x: string): effects s.post;\n  fn c(): effects e calls nope;\n  fn d(): effects e {\n    lost.post(\"x\");\n  }\n}\n",
                    &["RES_REQ1", "RES_REQ1"],
                    &[],
                );
            },
        );
        t.case(
            "DEC_REQ14: `catches` の、代わりの名前の例外は、見ない",
            || {
                assert_signed(
                    "namespace a {\n  decorator fn catching(): catches Nope recovers;\n  fn note();\n  @catching\n  fn f() {\n    note();\n  }\n}\n",
                    &["RES_REQ1"],
                    &[],
                );
            },
        );
        t.case(
            "DEC_REQ20: read だけ、効果だけに触れる本体も、誤り。`catch` のブロックの中、`throw` の引数、アームの値、アームの `throw` の引数、`??` の右辺も、見る",
            || {
                assert_signed(
                    "namespace a {\n  exception Bad(why: string);\n  model Ticket { ok: boolean; }\n  classify Gate of Ticket { Open; Closed; }\n  state log: list<string>;\n  state current: single<string>;\n  read fn entries(): string[] reads log;\n  effect fn add(text: string): effects log.post;\n  export fn ticket(): Ticket;\n  export fn find(): string?;\n  export fn show(text: string);\n  export fn showAll(lines: string[]);\n  fn hidden();\n  decorator fn reads1(next: fn) {\n    val all = entries();\n    showAll(all);\n    next();\n  }\n  decorator fn adds(next: fn) {\n    next();\n    add(\"done\");\n  }\n  decorator fn inCatch(next: fn) {\n    try {\n      next();\n    } catch (e) {\n      hidden();\n      throw e;\n    }\n  }\n  decorator fn throwsState(next: fn) {\n    try {\n      next();\n    } catch (e) {\n      throw Bad(current);\n    }\n  }\n  decorator fn blockValue(next: fn) {\n    val now = ticket();\n    val text = match (now by Gate) {\n      Open => {\n        show(\"open\");\n        return current;\n      };\n      Closed => \"closed\";\n    };\n    show(text);\n    next();\n  }\n  decorator fn armValue(next: fn) {\n    val now = ticket();\n    val text = match (now by Gate) {\n      Open => current;\n      Closed => \"closed\";\n    };\n    show(text);\n    next();\n  }\n  decorator fn armThrow(next: fn) {\n    val now = ticket();\n    match (now by Gate) {\n      Open => next();\n      Closed => throw Bad(current);\n    }\n  }\n  decorator fn fallsBack(next: fn) {\n    val found = find();\n    show(found ?? current);\n    next();\n  }\n}\nnamespace b {\n  @a.reads1\n  fn f1();\n  @a.adds\n  fn f2();\n  @a.inCatch\n  fn f3();\n  @a.throwsState\n  fn f4();\n  @a.armValue\n  fn f5();\n  @a.armThrow\n  fn f6();\n  @a.fallsBack\n  fn f7();\n  @a.blockValue\n  fn f8();\n}\n",
                    &[],
                    &[
                        ("DEC_REQ20", "@a.reads1"),
                        ("DEC_REQ20", "@a.adds"),
                        ("DEC_REQ20", "@a.inCatch"),
                        ("DEC_REQ20", "@a.throwsState"),
                        ("DEC_REQ20", "@a.armValue"),
                        ("DEC_REQ20", "@a.armThrow"),
                        ("DEC_REQ20", "@a.fallsBack"),
                        ("DEC_REQ20", "@a.blockValue"),
                    ],
                );
            },
        );
        t.case(
            "DEC_REQ21: `val` に入れる `match` の、アームのブロックの中の後ろも、後ろ",
            || {
                assert_signed(
                    "namespace a {\n  exception Denied;\n  model Ticket { ok: boolean; }\n  classify Gate of Ticket { Open; Closed; }\n  fn ticket(): Ticket;\n  fn show(text: string);\n  fn record();\n  decorator fn valued(next: fn) {\n    val now = ticket();\n    val text = match (now by Gate) {\n      Open => {\n        next();\n        record();\n        return \"a\";\n      };\n      Closed => throw Denied;\n    };\n  }\n  @valued\n  fn a1(): never throws Denied;\n}\n",
                    &[],
                    &[("DEC_REQ21", "@valued")],
                );
            },
        );
        t.case(
            "DEC_REQ4: 同じ名前のデコレータの宣言が、いくつもあれば、見るのは、op に付けられる宣言",
            || {
                assert_signed(
                    "namespace a {\n  exception E;\n  decorator quiet(name: string) for model;\n  decorator fn quiet(name: string): catches E ignores;\n  fn leaf(): string throws E;\n  @quiet(\"x\")\n  fn f(): string {\n    return leaf();\n  }\n}\n",
                    &[],
                    &[("DEC_REQ4", "@quiet")],
                );
            },
        );
        t.case(
            "EFF_REQ2: 循環は、デコレータが運ぶ呼び出しも、辿る",
            || {
                assert_signed(
                    "namespace a {\n  state s: list<string>;\n  effect fn e(x: string): effects s.post;\n  fn note();\n  decorator calling for op, read: implicit calls carried;\n  @calling\n  fn carried(): effects e {\n    note();\n  }\n}\n",
                    &[],
                    &[],
                );
            },
        );
        t.case(
            "`decorator fn` の本体にも、op の判定を当てる。当てないのは、`val` の数（WIRE_REQ6）、いちばん外の `return`（WIRE_REQ3）、`extern` の op の呼び出し（WIRE_REQ20）",
            || {
                assert_wired(
                    "namespace b {\n  state rows: list<string>;\n  read fn first(): string? reads rows;\n  effect fn add(x: string): effects rows.post;\n  fn hidden(): string;\n  exception X;\n  fn fail(): never throws X;\n}\nnamespace a {\n  model M { id: string; }\n  classify C of M { A; B; }\n  state own: list<string>;\n  state one: single<string>;\n  fn leaf(): string;\n  @extern(\"legacy.go:Find\")\n  fn legacy(): string;\n  decorator fn around(next: fn, label: string, m: M, xs: string[]) {\n    val label = leaf();\n    val unused = leaf();\n    val late: string;\n    val twice = legacy();\n    val all: string[];\n    twice = late;\n    all collect leaf();\n    for (val item of xs) {\n      return item;\n    }\n    val picked = match (m by C) {\n      A => { leaf(); };\n      B => twice;\n    };\n    b.fail();\n    b.hidden();\n    b.add(picked);\n    val got = b.first();\n    one.post(twice);\n    own.put(twice);\n    next();\n    disjoint {\n      leaf();\n      {\n        try {\n          leaf();\n        } catch (e) {\n          leaf();\n        }\n      }\n    }\n    return leaf();\n  }\n  decorator fn bodiless(label: string);\n}\n",
                    (2, 3),
                    &["TYPE_REQ8"],
                    &[
                        ("WIRE_REQ3", "A => {"),
                        ("WIRE_REQ4", "val lab"),
                        ("WIRE_REQ8", "val un"),
                        ("WIRE_REQ8", "val go"),
                        ("WIRE_REQ9", "b.fail"),
                        ("WIRE_REQ10", "late;"),
                        ("WIRE_REQ11", "twice = la"),
                        ("WIRE_REQ12", "val lat"),
                        ("WIRE_REQ12", "val al"),
                        ("WIRE_REQ13", "return i"),
                        ("WIRE_REQ14", "all co"),
                        ("WIRE_REQ18", "decorator fn a"),
                        ("NS_REQ4", "b.fail"),
                        ("NS_REQ4", "b.hidd"),
                        ("NS_REQ5", "b.add("),
                        ("NS_REQ5", "b.firs"),
                        ("STATE_REQ1", "one.po"),
                        ("STATE_REQ6", "own.pu"),
                    ],
                );
            },
        );
        t.case(
            "例外の本体: `return`、名前、`val` の判定と、WIRE_REQ17、WIRE_REQ21。`val` の数と、入れ子は、見ない。集める文、`disjoint`、`for`、`try`、`throw` の文は、誤り一つで、その中は、見ない",
            || {
                assert_wired(
                    "namespace a {\n  model Body { note: string; size: int; }\n  classify C of string { A; B; }\n  fn lookup(): string;\n  exception Plain(note: string);\n  exception NoReturn(note: string): Body {\n    val x = note;\n  }\n  exception Early(note: string): Body {\n    return { note: note, size: 1 };\n    val note = \"a\";\n    val unused = \"b\";\n    val late: string;\n    val seen = late;\n    val kept = seen;\n    val twice = \"c\";\n    twice = \"d\";\n  }\n  exception Forbidden(note: string, items: string[]): Body {\n    val text = match (note by C) { A => lookup(); B => \"x\"; };\n    val gathered = \"g\";\n    val all: string[];\n    all collect gathered;\n    for (val item of items) {\n      val item = lookup();\n      return { note: item, size: 1 };\n    }\n    disjoint {\n      lookup();\n      lookup();\n    }\n    try {\n      lookup();\n    } catch (e) {\n      lookup();\n    }\n    match (note by C) {\n      A => throw Plain(note);\n      B => { return { note: note, size: 2 }; };\n    }\n    match (note by C) {\n      A => { throw Plain(note); };\n      B => { lookup(); };\n    }\n    return { note: text, size: 3 };\n  }\n}\n",
                    (1, 1),
                    &["TYPE_REQ16"],
                    &[
                        ("WIRE_REQ3", "exception N"),
                        ("WIRE_REQ8", "val x "),
                        ("WIRE_REQ3", "return { note: note, size: 1"),
                        ("WIRE_REQ4", "val no"),
                        ("WIRE_REQ8", "val un"),
                        ("WIRE_REQ8", "val ke"),
                        ("WIRE_REQ8", "val tw"),
                        ("WIRE_REQ10", "late;"),
                        ("WIRE_REQ11", "twice = \"d"),
                        ("WIRE_REQ12", "val la"),
                        ("WIRE_REQ8", "val gathered"),
                        ("WIRE_REQ12", "val al"),
                        ("WIRE_REQ13", "return { note: note, size: 2"),
                        ("WIRE_REQ17", "lookup(); B"),
                        ("WIRE_REQ17", "all co"),
                        ("WIRE_REQ17", "for (v"),
                        ("WIRE_REQ17", "disjoi"),
                        ("WIRE_REQ17", "try {"),
                        ("WIRE_REQ17", "throw Plain(note);\n"),
                        ("WIRE_REQ17", "throw Plain(note); "),
                        ("WIRE_REQ17", "lookup(); }"),
                        ("WIRE_REQ21", "match (note by C) { A => lookup"),
                        ("WIRE_REQ21", "match (note by C) {\n      A => throw"),
                        ("WIRE_REQ21", "match (note by C) {\n      A => {"),
                    ],
                );
            },
        );
        t.case(
            "代わりの名前を指す呼び出しは、どの判定も、黙る。見えている名前を指さない、値を入れる文と、集める文も、黙るが、その式の読み出しは、数える",
            || {
                assert_wired(
                    "namespace a {\n  model Body { note: string; }\n  fn f(m: string, ms: string[]) {\n    val x = m;\n    val y = m;\n    gone = x;\n    for (val each of ms) {\n      lost collect y;\n    }\n    nowhere(m);\n    b.nowhere(m);\n  }\n  exception E(note: string): Body {\n    val z = nowhere();\n    return { note: z };\n  }\n}\n",
                    (5, 3),
                    &["RES_REQ1", "RES_REQ1", "RES_REQ1", "RES_REQ1", "RES_REQ1"],
                    &[
                    ],
                );
            },
        );
        t.case(
            "`calls` の節の要素にも、呼び出しの判定を当てる。位置は、op。`extern` の付いた op は、`extern` の op を呼べる",
            || {
                assert_wired(
                    "namespace b {\n  state rows: list<string>;\n  read fn first(): string? reads rows;\n  effect fn add(x: string): effects rows.post;\n  fn hidden(): string;\n  export fn open(): string;\n}\nnamespace a {\n  state own: list<string>;\n  state one: single<string>;\n  state maybe: nullable<string>;\n  read fn mine(): string? reads maybe;\n  effect fn keep(x: string): effects own.post;\n  fn near(): string;\n  @extern(\"legacy.go:Find\")\n  fn legacy(): string;\n  fn allowed(): calls b.open, near, mine, keep, own.post, one.put, maybe.post, maybe.put, maybe.delete;\n  fn viaHidden(): calls b.hidden;\n  fn viaRead(): calls b.first;\n  fn viaEffect(): calls b.add;\n  fn viaPost(): calls one.post;\n  fn viaDelete(): calls one.delete;\n  fn viaPut(): calls own.put;\n  fn viaListDelete(): calls own.delete;\n  fn viaExtern(): calls legacy;\n  @extern(\"legacy.go:Other\")\n  fn other(): calls legacy;\n}\n",
                    (5, 3),
                    &[],
                    &[
                        ("NS_REQ4", "fn viaH"),
                        ("NS_REQ5", "fn viaR"),
                        ("NS_REQ5", "fn viaEf"),
                        ("STATE_REQ1", "fn viaPo"),
                        ("STATE_REQ1", "fn viaD"),
                        ("STATE_REQ6", "fn viaPu"),
                        ("STATE_REQ6", "fn viaL"),
                        ("WIRE_REQ20", "fn viaEx"),
                    ],
                );
            },
        );
        t.case(
            "WIRE_REQ18 の点数: `for` は 1、`disjoint for`、`disjoint`、`try`、`match` は 2。受けた例外の `match` だけの `catch` は、`try` の一部。式の `match` と、アームの値の `match` も、数える",
            || {
                assert_wired(
                    "namespace a {\n  model M { id: string; }\n  classify C of M { A; B; }\n  exception Failed;\n  exception Broken;\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  fn leaf(): string;\n  fn take(x: string);\n  fn send(): throws Failed, Broken;\n  fn loops(xs: string[]) {\n    for (val x of xs) {\n      for (val y of xs) {\n        take(y);\n      }\n      take(x);\n    }\n  }\n  fn disjointFor(xs: string[]) {\n    disjoint for (val x of xs) {\n      for (val y of xs) {\n        take(y);\n      }\n    }\n  }\n  fn tried(xs: string[]) {\n    try {\n      for (val x of xs) {\n        take(x);\n      }\n      send();\n    } catch (e) {\n      take(\"a\");\n    }\n  }\n  fn caught(xs: string[]) {\n    try {\n      send();\n    } catch (e) {\n      for (val x of xs) {\n        take(x);\n      }\n    }\n  }\n  fn caughtMatch() {\n    try {\n      send();\n    } catch (e by Failure) {\n      Soft => { take(\"a\"); };\n      Rest => { take(\"b\"); };\n    }\n  }\n  fn caughtMatchDeep(xs: string[]) {\n    try {\n      send();\n    } catch (e by Failure) {\n      Soft => { take(\"a\"); };\n      Rest => {\n        for (val x of xs) {\n          take(x);\n        }\n      };\n    }\n  }\n  fn disjointed(xs: string[]) {\n    disjoint {\n      take(\"a\");\n      {\n        for (val x of xs) {\n          take(x);\n        }\n      }\n    }\n  }\n  fn matched(m: M, xs: string[]) {\n    match (m by C) {\n      A => {\n        for (val x of xs) {\n          take(x);\n        }\n      };\n      B => take(\"b\");\n    }\n  }\n  fn valMatch(m: M, xs: string[]) {\n    val v = match (m by C) {\n      A => {\n        for (val x of xs) {\n          take(x);\n        }\n        return \"x\";\n      };\n      B => \"y\";\n    };\n    take(v);\n  }\n  fn assignMatch(m: M, xs: string[]) {\n    val v: string;\n    v = match (m by C) {\n      A => {\n        for (val x of xs) {\n          take(x);\n        }\n        return \"x\";\n      };\n      B => \"y\";\n    };\n    take(v);\n  }\n  fn collectMatch(m: M, xs: string[]) {\n    val all: string[];\n    for (val x of xs) {\n      all collect match (m by C) {\n        A => { return x; };\n        B => \"y\";\n      };\n    }\n    take2(all);\n  }\n  fn take2(xs: string[]);\n  fn returnMatch(m: M): string {\n    return match (m by C) {\n      A => {\n        return match (m by C) { A => { return \"x\"; }; B => \"y\"; };\n      };\n      B => \"z\";\n    };\n  }\n  fn flat(m: M): string {\n    return match (m by C) { A => { return \"x\"; }; B => \"y\"; };\n  }\n}\n",
                    (9, 2),
                    &[],
                    &[
                        ("WIRE_REQ18", "fn disjointF"),
                        ("WIRE_REQ18", "fn tri"),
                        ("WIRE_REQ18", "fn caught("),
                        ("WIRE_REQ18", "fn caughtMatchD"),
                        ("WIRE_REQ18", "fn disjointe"),
                        ("WIRE_REQ18", "fn mat"),
                        ("WIRE_REQ18", "fn val"),
                        ("WIRE_REQ18", "fn ass"),
                        ("WIRE_REQ18", "fn col"),
                        ("WIRE_REQ18", "fn ret"),
                    ],
                );
            },
        );
        t.case(
            "WIRE_REQ6 が数えるのは、op の本体の `val` の文のすべて: 入れ子のブロックの中も、見えている名前と同じ名前の `val` も。上限と同じ数は、誤りにしない",
            || {
                assert_wired(
                    "namespace a {\n  model M { id: string; }\n  classify C of M { A; B; }\n  model Body { note: string; }\n  fn leaf(): string;\n  fn take(x: string);\n  fn two() {\n    val p = leaf();\n    val q = p;\n    take(q);\n  }\n  fn nested(m: M, xs: string[]) {\n    val p = leaf();\n    for (val item of xs) {\n      val q = item;\n      take(q);\n    }\n    match (m by C) {\n      A => {\n        val r = p;\n        take(r);\n      };\n      B => take(p);\n    }\n  }\n  fn shadowed(p: string) {\n    val q = p;\n    val q = leaf();\n    val p = q;\n  }\n  exception Many(note: string): Body {\n    val p = note;\n    val q = p;\n    val r = q;\n    return { note: r };\n  }\n}\n",
                    (2, 9),
                    &[],
                    &[
                        ("WIRE_REQ6", "fn nes"),
                        ("WIRE_REQ4", "val q = l"),
                        ("WIRE_REQ4", "val p = q"),
                        ("WIRE_REQ6", "fn sha"),
                    ],
                );
            },
        );
        t.case(
            "読み出しは、値の中の値（レコードのフィールド、並びの要素、`??` の両辺）、`for` の並び、`match` の対象、アームの値と呼び出しの引数、`throw` の引数でも、数える",
            || {
                assert_wired(
                    "namespace a {\n  model M { id: string; tags: string[]; }\n  classify C of string { A; B; }\n  exception X(id: string);\n  fn take(m: M);\n  fn tags(xs: string[]);\n  fn used(id: string?, xs: string[]): throws X {\n    val inRecord = \"a\";\n    val inList = \"b\";\n    val inCoalesce = id;\n    val inFallback = \"c\";\n    val inSeq = xs;\n    val inSubject = \"d\";\n    val inThrow = \"e\";\n    val inArmThrow = \"f\";\n    val inArmValue = \"g\";\n    val inArmCall = \"h\";\n    take({ id: inRecord, tags: [inList] });\n    val joined = inCoalesce ?? inFallback;\n    for (val each of inSeq) {\n      tags([each]);\n    }\n    val picked = match (inSubject by C) { A => inArmValue; B => throw X(inArmThrow); };\n    match (picked by C) { A => tags([inArmCall]); B => tags([joined]); };\n    match (picked by C) { A => { throw X(inThrow); }; B => tags(xs); };\n  }\n  fn early(xs: string[], maybe: string?): throws X {\n    val late: string;\n    val lateList: string[];\n    take({ id: late, tags: xs });\n    tags([late, \"a\"]);\n    val other = maybe ?? late;\n    for (val each of lateList) {\n      tags([each]);\n    }\n    val picked = match (late by C) { A => \"x\"; B => other; };\n    val armValue = match (picked by C) { A => late; B => \"y\"; };\n    match (armValue by C) { A => tags([late]); B => tags(xs); };\n    match (armValue by C) { A => throw X(late); B => tags(xs); };\n    match (armValue by C) { A => tags(xs); B => { throw X(late); }; };\n  }\n}\n",
                    (99, 9),
                    &[],
                    &[
                        ("WIRE_REQ10", "late, t"),
                        ("WIRE_REQ10", "late, \""),
                        ("WIRE_REQ10", "late;\n"),
                        ("WIRE_REQ10", "lateList)"),
                        ("WIRE_REQ10", "late b"),
                        ("WIRE_REQ10", "late; "),
                        ("WIRE_REQ10", "late])"),
                        ("WIRE_REQ10", "late); B"),
                        ("WIRE_REQ10", "late); }"),
                        ("WIRE_REQ12", "val late:"),
                        ("WIRE_REQ12", "val lateL"),
                    ],
                );
            },
        );
        t.case(
            "WIRE_REQ7: 循環ごとに一つで、位置は、循環の上の op のうち、宣言が最初のもの。循環の上の op を呼ぶだけの op は、循環の上にない",
            || {
                assert_wired(
                    "namespace a {\n  fn leaf();\n  fn outside() {\n    pairA();\n  }\n  fn pairA() {\n    pairB();\n  }\n  fn first() {\n    second();\n  }\n  fn pairB() {\n    pairA();\n    leaf();\n  }\n  fn second() {\n    third();\n  }\n  fn third() {\n    first();\n    second();\n  }\n  fn alone() {\n    alone();\n  }\n}\n",
                    (5, 3),
                    &[],
                    &[
                        ("WIRE_REQ7", "fn pairA"),
                        ("WIRE_REQ7", "fn fir"),
                        ("WIRE_REQ7", "fn alo"),
                    ],
                );
            },
        );
        t.case(
            "分かれ道の後の代入: `catch` だけが値を入れた `val` は、読めない。一部のアームだけが値を入れた `val` は、もう、値を入れられない。`catch` が受けた名前も、見えている名前と重ねない。返らない文で終わる、値を返すアームのブロックは、`return` が要らないが、op の本体は、要る。別の名前空間の状態の、じかの操作は、形を確かめない",
            || {
                assert_wired(
                    "namespace b {\n  state rows: list<string>;\n}\nnamespace a {\n  model M { id: string; }\n  classify C of M { A; B; }\n  exception X;\n  fn send(): throws X;\n  fn fail(): never throws X;\n  fn take(x: string);\n  fn caughtOnly(p: string) {\n    val x: string;\n    try {\n      send();\n    } catch (p) {\n      x = \"a\";\n    }\n    take(x);\n  }\n  fn oneArm(m: M) {\n    val y: string;\n    match (m by C) {\n      A => { y = \"a\"; };\n      B => take(\"b\");\n    }\n    y = \"c\";\n  }\n  fn neverArm(m: M): string {\n    val v = match (m by C) { A => { fail(); }; B => \"y\"; };\n    take(v);\n    fail();\n  }\n  fn far(q: string) {\n    b.rows.put(q);\n  }\n}\n",
                    (5, 3),
                    &["RES_REQ5"],
                    &[
                        ("WIRE_REQ4", "catch (p)"),
                        ("WIRE_REQ10", "x);"),
                        ("WIRE_REQ8", "val y: string;"),
                        ("WIRE_REQ11", "y = \"c\";"),
                        ("WIRE_REQ3", "fn neverArm"),
                    ],
                );
            },
        );
        t.case(
            "葉 `cycles`: 循環ごとに、その上の op（宣言の順）。循環の上にない op は、どの循環にも、入らない",
            || {
                let program = program_with(
                    "namespace a {\n  fn leaf();\n  fn outside() {\n    pairA();\n  }\n  fn pairA() {\n    pairB();\n  }\n  fn first() {\n    second();\n  }\n  fn pairB() {\n    pairA();\n    leaf();\n  }\n  fn second() {\n    first();\n  }\n  fn alone() {\n    alone();\n  }\n}\n",
                    None,
                    &[],
                );
                let found = Lint
                    .cycles(&program)
                    .unwrap_or_else(|err| panic!("cycles: want no error, got {err}"));
                let ops: Vec<Vec<String>> = found.into_iter().map(|cycle| cycle.ops).collect();
                assert_eq!(
                    ops,
                    [
                        vec!["a.pairA", "a.pairB"],
                        vec!["a.first", "a.second"],
                        vec!["a.alone"]
                    ]
                );
            },
        );
        t.case(
            "`disjoint` のアーム一つの中の、`match` のアームどうしと、`try` と `catch` の代入と、`match` のアームの集める文と、別のアームの代入は、`disjoint` の別のアームの書き込みではない。`calls` の節の `extern` の相手は、相手ごとに WIRE_REQ20",
            || {
                assert_wired(
                    "namespace a {\n  model M { id: string; }\n  classify C of M { A; B; }\n  exception X;\n  fn send(): string throws X;\n  fn take(x: string);\n  @extern(\"legacy.go:Find\")\n  fn legacy();\n  @extern(\"legacy.go:Count\")\n  fn legacyToo();\n  fn arms(m: M, xs: string[]) {\n    val x: string;\n    val y: string;\n    val all: string[];\n    disjoint {\n      {\n        match (m by C) {\n          A => { x = \"a\"; };\n          B => { x = \"b\"; };\n        }\n      }\n      {\n        try {\n          y = send();\n        } catch (e) {\n          y = \"c\";\n        }\n      }\n      {\n        match (m by C) {\n          A => {\n            for (val each of xs) {\n              all collect each;\n            }\n          };\n          B => { all = xs; };\n        }\n      }\n    }\n    take(x);\n    take(y);\n    for (val each of all) {\n      take(each);\n    }\n  }\n  fn viaTwo(): calls legacy, legacyToo;\n}\n",
                    (5, 5),
                    &[],
                    &[("WIRE_REQ20", "fn viaTwo"), ("WIRE_REQ20", "fn viaTwo")],
                );
            },
        );
        t.case(
            "MATCH_REQ9: `try` のブロックが投げうる例外は、呼んだ op の、関数の型の例外と、呼んだ効果の例外と、`throw` の例外。位置は、その `match`（アームの形の `catch` は、`catch`）",
            || {
                assert_branched(
                    "namespace a {\n  model Order { id: string; }\n  model Wrap { order: Order; other: Order; }\n  model Line { id: string; }\n  state orders: list<Order>;\n  state lines: list<Line>;\n  state counter: single<int>;\n  state current: single<Order>;\n  state spare: single<Order>;\n  state boxed: single<Wrap>;\n  scalar Token extends string;\n  state token: single<Token>;\n  bind token to a.*;\n  classify Stock of orders { Full; Bare; }\n  exception Failed;\n  exception Broken;\n  exception Lost;\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Hard: any exception as Broken;\n  }\n  classify Open of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  classify Life of Order { Draft; Placed; }\n  read fn all(): Order[] reads orders;\n  effect fn touch(order: Order): effects orders.put;\n  effect fn pair(one: Order, two: Order): effects orders.put;\n  effect fn risky(order: Order): throws Lost effects orders.put;\n  effect fn addLine(line: Line): effects lines.post;\n  effect fn bump(n: int): effects counter.put;\n  fn send(): throws Failed, Broken, Lost;\n  fn soft(): throws Failed;\n  fn save(order: Order) {\n    touch(order);\n  }\n  fn peek(): Order[] {\n    return all();\n  }\n  fn note();\n  fn fetch(): Order throws Lost;\n  fn needs(t: Token);\n  effect fn tag(label: string, order: Order): effects orders.put;\n  fn use(x: Order[]);\n  fn viaEffect(o: Order) {\n    try {\n      risky(o);\n    } catch (e1 by Failure) {\n      Soft => note();\n      Hard => note();\n    }\n  }\n  fn viaThrow(o: Order) {\n    try {\n      match (o by Life) {\n        Draft => throw Lost;\n        Placed => note();\n      }\n    } catch (e2) {\n      match (e2 by Failure) {\n        Soft => note();\n        Hard => note();\n      }\n    }\n  }\n  fn viaRead() {\n    try {\n      val got = all();\n      use(got);\n      soft();\n    } catch (e3 by Failure) {\n      Soft => note();\n      Hard => note();\n    }\n  }\n  fn viaOp() {\n    try {\n      send();\n    } catch (e4 by Failure) {\n      Soft => note();\n      Hard => note();\n    }\n  }\n}\n",
                    &[
                    ("MATCH_REQ9", "catch (e1"),
                    ("MATCH_REQ9", "match (e2"),
                        ("MATCH_REQ9", "catch (e4"),
                ],
                );
            },
        );
        t.case(
            "MATCH_REQ9: 中の `try` が受ける例外は、数えない。中の `catch` のブロックが出す例外は、数える。投げ直す例外は、そのアームのケースに当たるものだけ",
            || {
                assert_branched(
                    "namespace a {\n  model Order { id: string; }\n  model Wrap { order: Order; other: Order; }\n  model Line { id: string; }\n  state orders: list<Order>;\n  state lines: list<Line>;\n  state counter: single<int>;\n  state current: single<Order>;\n  state spare: single<Order>;\n  state boxed: single<Wrap>;\n  scalar Token extends string;\n  state token: single<Token>;\n  bind token to a.*;\n  classify Stock of orders { Full; Bare; }\n  exception Failed;\n  exception Broken;\n  exception Lost;\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Hard: any exception as Broken;\n  }\n  classify Open of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  classify Life of Order { Draft; Placed; }\n  read fn all(): Order[] reads orders;\n  effect fn touch(order: Order): effects orders.put;\n  effect fn pair(one: Order, two: Order): effects orders.put;\n  effect fn risky(order: Order): throws Lost effects orders.put;\n  effect fn addLine(line: Line): effects lines.post;\n  effect fn bump(n: int): effects counter.put;\n  fn send(): throws Failed, Broken, Lost;\n  fn soft(): throws Failed;\n  fn save(order: Order) {\n    touch(order);\n  }\n  fn peek(): Order[] {\n    return all();\n  }\n  fn note();\n  fn fetch(): Order throws Lost;\n  fn needs(t: Token);\n  effect fn tag(label: string, order: Order): effects orders.put;\n  fn use(x: Order[]);\n  fn inner() {\n    try {\n      try {\n        send();\n      } catch (x1) {\n        note();\n      }\n      soft();\n    } catch (e1 by Failure) {\n      Soft => note();\n      Hard => note();\n    }\n  }\n  fn fromCatch() {\n    try {\n      try {\n        soft();\n      } catch (x2) {\n        send();\n      }\n    } catch (e2 by Failure) {\n      Soft => note();\n      Hard => note();\n    }\n  }\n  fn rethrowRest() {\n    try {\n      try {\n        send();\n      } catch (x3 by Open) {\n        Soft => note();\n        Rest => throw x3;\n      }\n    } catch (e3 by Failure) {\n      Soft => note();\n      Hard => note();\n    }\n  }\n  fn rethrowSoft() {\n    try {\n      try {\n        send();\n      } catch (x4 by Open) {\n        Soft => throw x4;\n        Rest => note();\n      }\n    } catch (e4 by Failure) {\n      Soft => note();\n      Hard => note();\n    }\n  }\n  fn rethrowAll() {\n    try {\n      try {\n        send();\n      } catch (x5) {\n        throw x5;\n      }\n    } catch (e5 by Failure) {\n      Soft => note();\n      Hard => note();\n    }\n  }\n}\n",
                    &[
                    ("MATCH_REQ9", "catch (e2"),
                    ("MATCH_REQ9", "catch (e3"),
                    ("MATCH_REQ9", "catch (e5"),
                ],
                );
            },
        );
        t.case(
            "MATCH_REQ9: 同じ名前で受けた例外は、内側の `catch` のもの。`match` のアームの中の `try` も、見る",
            || {
                assert_branched(
                    "namespace a {\n  model Order { id: string; }\n  model Wrap { order: Order; other: Order; }\n  model Line { id: string; }\n  state orders: list<Order>;\n  state lines: list<Line>;\n  state counter: single<int>;\n  state current: single<Order>;\n  state spare: single<Order>;\n  state boxed: single<Wrap>;\n  scalar Token extends string;\n  state token: single<Token>;\n  bind token to a.*;\n  classify Stock of orders { Full; Bare; }\n  exception Failed;\n  exception Broken;\n  exception Lost;\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Hard: any exception as Broken;\n  }\n  classify Open of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  classify Life of Order { Draft; Placed; }\n  read fn all(): Order[] reads orders;\n  effect fn touch(order: Order): effects orders.put;\n  effect fn pair(one: Order, two: Order): effects orders.put;\n  effect fn risky(order: Order): throws Lost effects orders.put;\n  effect fn addLine(line: Line): effects lines.post;\n  effect fn bump(n: int): effects counter.put;\n  fn send(): throws Failed, Broken, Lost;\n  fn soft(): throws Failed;\n  fn save(order: Order) {\n    touch(order);\n  }\n  fn peek(): Order[] {\n    return all();\n  }\n  fn note();\n  fn fetch(): Order throws Lost;\n  fn needs(t: Token);\n  effect fn tag(label: string, order: Order): effects orders.put;\n  fn use(x: Order[]);\n  fn shadowed() {\n    try {\n      send();\n    } catch (e) {\n      try {\n        soft();\n      } catch (e) {\n        match (e by Failure) {\n          Soft => note();\n          Hard => note();\n        }\n      }\n    }\n  }\n  fn inArm(o: Order) {\n    match (o by Life) {\n      Draft => {\n        try {\n          send();\n        } catch (e1 by Failure) {\n          Soft => note();\n          Hard => note();\n        }\n      };\n      Placed => note();\n    }\n  }\n}\n",
                    &[
                    ("MATCH_REQ9", "catch (e1"),
                ],
                );
            },
        );
        t.case(
            "DISJ_REQ1: 例外を出しうるアームと、効果を持つ、別のアームの組ごと。効果は、呼んだ op の、関数の型の効果も。同じアームだけが、出して、効果を持つなら、当たらない",
            || {
                assert_branched(
                    "namespace a {\n  model Order { id: string; }\n  model Wrap { order: Order; other: Order; }\n  model Line { id: string; }\n  state orders: list<Order>;\n  state lines: list<Line>;\n  state counter: single<int>;\n  state current: single<Order>;\n  state spare: single<Order>;\n  state boxed: single<Wrap>;\n  scalar Token extends string;\n  state token: single<Token>;\n  bind token to a.*;\n  classify Stock of orders { Full; Bare; }\n  exception Failed;\n  exception Broken;\n  exception Lost;\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Hard: any exception as Broken;\n  }\n  classify Open of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  classify Life of Order { Draft; Placed; }\n  read fn all(): Order[] reads orders;\n  effect fn touch(order: Order): effects orders.put;\n  effect fn pair(one: Order, two: Order): effects orders.put;\n  effect fn risky(order: Order): throws Lost effects orders.put;\n  effect fn addLine(line: Line): effects lines.post;\n  effect fn bump(n: int): effects counter.put;\n  fn send(): throws Failed, Broken, Lost;\n  fn soft(): throws Failed;\n  fn save(order: Order) {\n    touch(order);\n  }\n  fn peek(): Order[] {\n    return all();\n  }\n  fn note();\n  fn fetch(): Order throws Lost;\n  fn needs(t: Token);\n  effect fn tag(label: string, order: Order): effects orders.put;\n  fn use(x: Order[]);\n  fn viaOp(a: Order) {\n    disjoint {\n      soft();\n      save(a);\n    }\n  }\n  fn both(a: Order, b: Order) {\n    disjoint {\n      risky(a);\n      risky(b);\n    }\n  }\n  fn alone(a: Order) {\n    disjoint {\n      risky(a);\n      note();\n    }\n  }\n  fn three(a: Order, l: Line) {\n    disjoint {\n      send();\n      touch(a);\n      addLine(l);\n    }\n  }\n}\n",
                    &[
                    ("DISJ_REQ1", "disjoint {\n      soft"),
                    ("DISJ_REQ1", "disjoint {\n      risky(a);\n      risky(b)"),
                    ("DISJ_REQ1", "disjoint {\n      risky(a);\n      risky(b)"),
                    ("DISJ_REQ1", "disjoint {\n      send"),
                    ("DISJ_REQ1", "disjoint {\n      send"),
                ],
                );
            },
        );
        t.case(
            "DISJ_REQ2: 読む状態は、呼んだ op の、関数の型の読む状態、値に書いた状態、`for` の並びの状態も。同じアームが、書いて、読むなら、当たらない。`disjoint for` は、ブロックが、書いて、読む",
            || {
                assert_branched(
                    "namespace a {\n  model Order { id: string; }\n  model Wrap { order: Order; other: Order; }\n  model Line { id: string; }\n  state orders: list<Order>;\n  state lines: list<Line>;\n  state counter: single<int>;\n  state current: single<Order>;\n  state spare: single<Order>;\n  state boxed: single<Wrap>;\n  scalar Token extends string;\n  state token: single<Token>;\n  bind token to a.*;\n  classify Stock of orders { Full; Bare; }\n  exception Failed;\n  exception Broken;\n  exception Lost;\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Hard: any exception as Broken;\n  }\n  classify Open of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  classify Life of Order { Draft; Placed; }\n  read fn all(): Order[] reads orders;\n  effect fn touch(order: Order): effects orders.put;\n  effect fn pair(one: Order, two: Order): effects orders.put;\n  effect fn risky(order: Order): throws Lost effects orders.put;\n  effect fn addLine(line: Line): effects lines.post;\n  effect fn bump(n: int): effects counter.put;\n  fn send(): throws Failed, Broken, Lost;\n  fn soft(): throws Failed;\n  fn save(order: Order) {\n    touch(order);\n  }\n  fn peek(): Order[] {\n    return all();\n  }\n  fn note();\n  fn fetch(): Order throws Lost;\n  fn needs(t: Token);\n  effect fn tag(label: string, order: Order): effects orders.put;\n  fn use(x: Order[]);\n  fn viaOp(a: Order) {\n    disjoint {\n      touch(a);\n      {\n        val got = peek();\n        use(got);\n      }\n    }\n  }\n  fn viaValue(b: Order) {\n    disjoint {\n      touch(b);\n      use(orders);\n    }\n  }\n  fn viaFor(c: Order) {\n    disjoint {\n      save(c);\n      {\n        for (val each of orders) {\n          note();\n        }\n      }\n    }\n  }\n  fn same(d: Order, l: Line) {\n    disjoint {\n      {\n        touch(d);\n        use(orders);\n      }\n      addLine(l);\n    }\n  }\n  fn looped(items: Order[], ls: Line[]) {\n    disjoint for (val l of ls) {\n      use(orders);\n      addLine(l);\n    }\n    disjoint for (val p of items) {\n      use(orders);\n      touch(p);\n    }\n  }\n}\n",
                    &[
                    ("DISJ_REQ2", "disjoint {\n      touch(a)"),
                    ("DISJ_REQ2", "disjoint {\n      touch(b)"),
                    ("DISJ_REQ2", "disjoint {\n      save(c)"),
                    ("DISJ_REQ2", "disjoint for (val p"),
                ],
                );
            },
        );
        t.case(
            "DISJ_REQ3: 行を受け取る引数が、ちょうど一つの呼び出しどうしで、渡した値が違えば、当たらない: 効果、直に呼んだ操作、op。同じ値は、アームの組ごとに、一つ",
            || {
                assert_branched(
                    "namespace a {\n  model Order { id: string; }\n  model Wrap { order: Order; other: Order; }\n  model Line { id: string; }\n  state orders: list<Order>;\n  state lines: list<Line>;\n  state counter: single<int>;\n  state current: single<Order>;\n  state spare: single<Order>;\n  state boxed: single<Wrap>;\n  scalar Token extends string;\n  state token: single<Token>;\n  bind token to a.*;\n  classify Stock of orders { Full; Bare; }\n  exception Failed;\n  exception Broken;\n  exception Lost;\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Hard: any exception as Broken;\n  }\n  classify Open of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  classify Life of Order { Draft; Placed; }\n  read fn all(): Order[] reads orders;\n  effect fn touch(order: Order): effects orders.put;\n  effect fn pair(one: Order, two: Order): effects orders.put;\n  effect fn risky(order: Order): throws Lost effects orders.put;\n  effect fn addLine(line: Line): effects lines.post;\n  effect fn bump(n: int): effects counter.put;\n  fn send(): throws Failed, Broken, Lost;\n  fn soft(): throws Failed;\n  fn save(order: Order) {\n    touch(order);\n  }\n  fn peek(): Order[] {\n    return all();\n  }\n  fn note();\n  fn fetch(): Order throws Lost;\n  fn needs(t: Token);\n  effect fn tag(label: string, order: Order): effects orders.put;\n  fn use(x: Order[]);\n  fn fine(a: Order, b: Order, l: Line) {\n    disjoint {\n      orders.put(a);\n      orders.put(b);\n    }\n    disjoint {\n      save(a);\n      save(b);\n      addLine(l);\n    }\n  }\n  fn direct(c: Order) {\n    disjoint {\n      orders.put(c);\n      orders.put(c);\n    }\n  }\n  fn viaOp(d: Order) {\n    disjoint {\n      save(d);\n      touch(d);\n    }\n  }\n  fn two(e: Order, f: Order, g: Order) {\n    disjoint {\n      pair(e, f);\n      touch(g);\n    }\n  }\n  fn three(h: Order, i: Order) {\n    disjoint {\n      touch(h);\n      touch(i);\n      {\n        touch(h);\n        touch(h);\n      }\n    }\n  }\n  fn deep(w: Wrap, x: Wrap) {\n    disjoint {\n      touch(w.order);\n      touch(x.order);\n    }\n    disjoint {\n      touch(x.order);\n      save(x.order);\n    }\n  }\n}\n",
                    &[
                    ("DISJ_REQ3", "disjoint {\n      orders.put(c)"),
                    ("DISJ_REQ3", "disjoint {\n      save(d)"),
                    ("DISJ_REQ3", "disjoint {\n      pair"),
                    ("DISJ_REQ3", "disjoint {\n      touch(h)"),
                    ("DISJ_REQ3", "disjoint {\n      touch(x.order);\n      save"),
                ],
                );
            },
        );
        t.case(
            "DISJ_REQ3: `disjoint for` は、どの行の値も、回の変数から始まれば、当たらない。外の `disjoint` を、中の `disjoint` より先に並べる",
            || {
                assert_branched(
                    "namespace a {\n  model Order { id: string; }\n  model Wrap { order: Order; other: Order; }\n  model Line { id: string; }\n  state orders: list<Order>;\n  state lines: list<Line>;\n  state counter: single<int>;\n  state current: single<Order>;\n  state spare: single<Order>;\n  state boxed: single<Wrap>;\n  scalar Token extends string;\n  state token: single<Token>;\n  bind token to a.*;\n  classify Stock of orders { Full; Bare; }\n  exception Failed;\n  exception Broken;\n  exception Lost;\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Hard: any exception as Broken;\n  }\n  classify Open of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  classify Life of Order { Draft; Placed; }\n  read fn all(): Order[] reads orders;\n  effect fn touch(order: Order): effects orders.put;\n  effect fn pair(one: Order, two: Order): effects orders.put;\n  effect fn risky(order: Order): throws Lost effects orders.put;\n  effect fn addLine(line: Line): effects lines.post;\n  effect fn bump(n: int): effects counter.put;\n  fn send(): throws Failed, Broken, Lost;\n  fn soft(): throws Failed;\n  fn save(order: Order) {\n    touch(order);\n  }\n  fn peek(): Order[] {\n    return all();\n  }\n  fn note();\n  fn fetch(): Order throws Lost;\n  fn needs(t: Token);\n  effect fn tag(label: string, order: Order): effects orders.put;\n  fn use(x: Order[]);\n  fn looped(items: Wrap[], a: Order) {\n    disjoint for (val w of items) {\n      touch(w.order);\n      save(w.order);\n    }\n    disjoint for (val v of items) {\n      touch(v.order);\n      touch(a);\n    }\n    disjoint for (val u of items) {\n      bump(1);\n    }\n  }\n  fn nested(b: Order) {\n    disjoint {\n      {\n        disjoint {\n          touch(b);\n          save(b);\n        }\n      }\n      touch(b);\n    }\n  }\n}\n",
                    &[
                    ("DISJ_REQ3", "disjoint for (val v"),
                    ("DISJ_REQ3", "disjoint for (val u"),
                    ("DISJ_REQ3", "disjoint {\n      {\n        disjoint"),
                    ("DISJ_REQ3", "disjoint {\n          touch(b)"),
                ],
                );
            },
        );
        t.case(
            "MATCH_REQ9: `val` の値、入れる値、集める値、`return` の値、`for` の中、値の `match` のアーム（呼び出し、ブロックの文、ブロックの値）の例外も、数える",
            || {
                assert_branched(
                    "namespace a {\n  model Order { id: string; }\n  model Wrap { order: Order; other: Order; }\n  model Line { id: string; }\n  state orders: list<Order>;\n  state lines: list<Line>;\n  state counter: single<int>;\n  state current: single<Order>;\n  state spare: single<Order>;\n  state boxed: single<Wrap>;\n  scalar Token extends string;\n  state token: single<Token>;\n  bind token to a.*;\n  classify Stock of orders { Full; Bare; }\n  exception Failed;\n  exception Broken;\n  exception Lost;\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Hard: any exception as Broken;\n  }\n  classify Open of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  classify Life of Order { Draft; Placed; }\n  read fn all(): Order[] reads orders;\n  effect fn touch(order: Order): effects orders.put;\n  effect fn pair(one: Order, two: Order): effects orders.put;\n  effect fn risky(order: Order): throws Lost effects orders.put;\n  effect fn addLine(line: Line): effects lines.post;\n  effect fn bump(n: int): effects counter.put;\n  fn send(): throws Failed, Broken, Lost;\n  fn soft(): throws Failed;\n  fn save(order: Order) {\n    touch(order);\n  }\n  fn peek(): Order[] {\n    return all();\n  }\n  fn note();\n  fn fetch(): Order throws Lost;\n  fn needs(t: Token);\n  effect fn tag(label: string, order: Order): effects orders.put;\n  fn use(x: Order[]);\n  fn viaVal() {\n    try {\n      val x = fetch();\n      save(x);\n    } catch (e1 by Failure) {\n      Soft => note();\n      Hard => note();\n    }\n  }\n  fn viaAssign() {\n    val x: Order;\n    try {\n      x = fetch();\n    } catch (e2 by Failure) {\n      Soft => note();\n      Hard => note();\n    }\n  }\n  fn viaCollect(xs: Order[]): Order[] {\n    val all: Order[];\n    try {\n      for (val each of xs) {\n        all collect fetch();\n      }\n    } catch (e3 by Failure) {\n      Soft => note();\n      Hard => note();\n    }\n    return all;\n  }\n  fn viaReturn(): Order {\n    try {\n      return fetch();\n    } catch (e4 by Failure) {\n      Soft => throw e4;\n      Hard => throw e4;\n    }\n  }\n  fn viaArmCall(o: Order) {\n    try {\n      val x = match (o by Life) { Draft => fetch(); Placed => o; };\n      save(x);\n    } catch (e5 by Failure) {\n      Soft => note();\n      Hard => note();\n    }\n  }\n  fn viaArmBlock(o: Order) {\n    try {\n      match (o by Life) {\n        Draft => { send(); };\n        Placed => note();\n      }\n    } catch (e6 by Failure) {\n      Soft => note();\n      Hard => note();\n    }\n  }\n  fn viaArmValue(o: Order) {\n    try {\n      val x = match (o by Life) {\n        Draft => { note(); return fetch(); };\n        Placed => o;\n      };\n      save(x);\n    } catch (e7 by Failure) {\n      Soft => note();\n      Hard => note();\n    }\n  }\n}\n",
                    &[
                    ("MATCH_REQ9", "catch (e1"),
                    ("MATCH_REQ9", "catch (e2"),
                    ("MATCH_REQ9", "catch (e3"),
                    ("MATCH_REQ9", "catch (e4"),
                    ("MATCH_REQ9", "catch (e5"),
                    ("MATCH_REQ9", "catch (e6"),
                    ("MATCH_REQ9", "catch (e7"),
                ],
                );
            },
        );
        t.case(
            "MATCH_REQ9: 受けた例外は、名前で探す。`catch` と、`match` のアームを出たら、その外の受けた例外に戻る",
            || {
                assert_branched(
                    "namespace a {\n  model Order { id: string; }\n  model Wrap { order: Order; other: Order; }\n  model Line { id: string; }\n  state orders: list<Order>;\n  state lines: list<Line>;\n  state counter: single<int>;\n  state current: single<Order>;\n  state spare: single<Order>;\n  state boxed: single<Wrap>;\n  scalar Token extends string;\n  state token: single<Token>;\n  bind token to a.*;\n  classify Stock of orders { Full; Bare; }\n  exception Failed;\n  exception Broken;\n  exception Lost;\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Hard: any exception as Broken;\n  }\n  classify Open of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  classify Life of Order { Draft; Placed; }\n  read fn all(): Order[] reads orders;\n  effect fn touch(order: Order): effects orders.put;\n  effect fn pair(one: Order, two: Order): effects orders.put;\n  effect fn risky(order: Order): throws Lost effects orders.put;\n  effect fn addLine(line: Line): effects lines.post;\n  effect fn bump(n: int): effects counter.put;\n  fn send(): throws Failed, Broken, Lost;\n  fn soft(): throws Failed;\n  fn save(order: Order) {\n    touch(order);\n  }\n  fn peek(): Order[] {\n    return all();\n  }\n  fn note();\n  fn fetch(): Order throws Lost;\n  fn needs(t: Token);\n  effect fn tag(label: string, order: Order): effects orders.put;\n  fn use(x: Order[]);\n  fn outer() {\n    try {\n      send();\n    } catch (e) {\n      try {\n        soft();\n      } catch (x) {\n        match (e by Failure) {\n          Soft => note();\n          Hard => note();\n        }\n      }\n    }\n  }\n  fn afterTry() {\n    try {\n      try {\n        send();\n      } catch (e) {\n        try {\n          soft();\n        } catch (e) {\n          note();\n        }\n        throw e;\n      }\n    } catch (e1 by Failure) {\n      Soft => note();\n      Hard => note();\n    }\n  }\n  fn afterMatch() {\n    try {\n      try {\n        send();\n      } catch (e) {\n        match (e by Open) {\n          Rest => note();\n          Soft => note();\n        }\n        throw e;\n      }\n    } catch (e2 by Failure) {\n      Soft => note();\n      Hard => note();\n    }\n  }\n}\n",
                    &[
                    ("MATCH_REQ9", "match (e by Failure"),
                    ("MATCH_REQ9", "catch (e1"),
                    ("MATCH_REQ9", "catch (e2"),
                ],
                );
            },
        );
        t.case(
            "DISJ_REQ2: `bind` で埋まる引数の状態と、対象を書かない `match` の、状態の分類の状態も、読む状態",
            || {
                assert_branched(
                    "namespace a {\n  model Order { id: string; }\n  model Wrap { order: Order; other: Order; }\n  model Line { id: string; }\n  state orders: list<Order>;\n  state lines: list<Line>;\n  state counter: single<int>;\n  state current: single<Order>;\n  state spare: single<Order>;\n  state boxed: single<Wrap>;\n  scalar Token extends string;\n  state token: single<Token>;\n  bind token to a.*;\n  classify Stock of orders { Full; Bare; }\n  exception Failed;\n  exception Broken;\n  exception Lost;\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Hard: any exception as Broken;\n  }\n  classify Open of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  classify Life of Order { Draft; Placed; }\n  read fn all(): Order[] reads orders;\n  effect fn touch(order: Order): effects orders.put;\n  effect fn pair(one: Order, two: Order): effects orders.put;\n  effect fn risky(order: Order): throws Lost effects orders.put;\n  effect fn addLine(line: Line): effects lines.post;\n  effect fn bump(n: int): effects counter.put;\n  fn send(): throws Failed, Broken, Lost;\n  fn soft(): throws Failed;\n  fn save(order: Order) {\n    touch(order);\n  }\n  fn peek(): Order[] {\n    return all();\n  }\n  fn note();\n  fn fetch(): Order throws Lost;\n  fn needs(t: Token);\n  effect fn tag(label: string, order: Order): effects orders.put;\n  fn use(x: Order[]);\n  fn viaBind(t: Token) {\n    disjoint {\n      token.put(t);\n      needs();\n    }\n  }\n  fn viaClassify(a: Order) {\n    disjoint {\n      touch(a);\n      {\n        match (by Stock) {\n          Full => note();\n          Bare => note();\n        }\n      }\n    }\n  }\n}\n",
                    &[
                    ("DISJ_REQ2", "disjoint {\n      token"),
                    ("DISJ_REQ2", "disjoint {\n      touch(a)"),
                ],
                );
            },
        );
        t.case(
            "DISJ_REQ3: 同じ値は、要素まで同じ名前か、要素まで同じ状態。行の値は、行を受け取る引数に渡したもの。比べるのは、同じ状態の書き込みどうし。`disjoint for` は、名前でない行の値も、当たる",
            || {
                assert_branched(
                    "namespace a {\n  model Order { id: string; }\n  model Wrap { order: Order; other: Order; }\n  model Line { id: string; }\n  state orders: list<Order>;\n  state lines: list<Line>;\n  state counter: single<int>;\n  state current: single<Order>;\n  state spare: single<Order>;\n  state boxed: single<Wrap>;\n  scalar Token extends string;\n  state token: single<Token>;\n  bind token to a.*;\n  classify Stock of orders { Full; Bare; }\n  exception Failed;\n  exception Broken;\n  exception Lost;\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Hard: any exception as Broken;\n  }\n  classify Open of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  classify Life of Order { Draft; Placed; }\n  read fn all(): Order[] reads orders;\n  effect fn touch(order: Order): effects orders.put;\n  effect fn pair(one: Order, two: Order): effects orders.put;\n  effect fn risky(order: Order): throws Lost effects orders.put;\n  effect fn addLine(line: Line): effects lines.post;\n  effect fn bump(n: int): effects counter.put;\n  fn send(): throws Failed, Broken, Lost;\n  fn soft(): throws Failed;\n  fn save(order: Order) {\n    touch(order);\n  }\n  fn peek(): Order[] {\n    return all();\n  }\n  fn note();\n  fn fetch(): Order throws Lost;\n  fn needs(t: Token);\n  effect fn tag(label: string, order: Order): effects orders.put;\n  fn use(x: Order[]);\n  fn paths(w: Wrap) {\n    disjoint {\n      touch(w.order);\n      touch(w.other);\n    }\n    disjoint {\n      touch(current);\n      touch(spare);\n    }\n    disjoint {\n      touch(boxed.order);\n      touch(boxed.other);\n    }\n  }\n  fn sameState() {\n    disjoint {\n      touch(spare);\n      touch(spare);\n    }\n  }\n  fn labels(n: string, a: Order, b: Order) {\n    disjoint {\n      tag(n, a);\n      tag(n, b);\n    }\n  }\n  fn second(c: Order, l: Line) {\n    disjoint {\n      touch(c);\n      {\n        addLine(l);\n        touch(c);\n      }\n    }\n  }\n  fn looped(items: Order[]) {\n    disjoint for (val o of items) {\n      touch(current);\n    }\n  }\n}\n",
                    &[
                    ("DISJ_REQ3", "disjoint {\n      touch(spare);\n      touch(spare)"),
                    ("DISJ_REQ3", "disjoint {\n      touch(c)"),
                    ("DISJ_REQ3", "disjoint for (val o"),
                ],
                );
            },
        );
        t.case(
            "MATCH_REQ9: 代わりの名前の例外の `throw` は、数えない。材料は、同じ例外を、一度だけ持つ",
            || {
                let content = "namespace a {\n  model Order { id: string; }\n  exception Failed;\n  exception Lost;\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n  }\n  classify Life of Order { Draft; Placed; }\n  fn send(): throws Failed, Lost;\n  fn note();\n  fn unknown(o: Order) {\n    try {\n      match (o by Life) {\n        Draft => throw Nowhere;\n        Placed => note();\n      }\n    } catch (e by Failure) {\n      Soft => note();\n    }\n  }\n  fn twice() {\n    try {\n      send();\n      send();\n    } catch (e by Failure) {\n      Soft => note();\n    }\n  }\n}\n";
                let program = program_with(content, None, &["RES_REQ1"]);
                let caught: Vec<Vec<String>> = program
                    .namespaces
                    .iter()
                    .flat_map(|each| &each.decls)
                    .filter_map(|decl| match decl {
                        Decl::Op(unit) => Some(unit),
                        _ => None,
                    })
                    .flat_map(|unit| Lint.caught_matches(&program, unit).unwrap())
                    .map(|found| found.unclassified)
                    .collect();
                assert_eq!(caught, vec![vec![], vec!["a.Lost".to_string()]]);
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
        t.case(
            "段 `signed`: 名前空間の順、宣言の順。一つの op の中は、判定の順",
            || {
                assert_signed(
                    "namespace b {\n  state far: list<string>;\n  effect fn put(x: string): effects far.post;\n  exception X;\n  fn hidden();\n  decorator fn carrying(): reads far effects put;\n  decorator fn swallow(): catches X ignores;\n  decorator fn recover(): catches X recovers;\n  decorator fn wrap(next: fn) {\n    try {\n      next();\n    } catch (e) {\n      hidden();\n    }\n    hidden();\n  }\n  @wrap\n  fn late(): throws X;\n}\nnamespace a {\n  state one: single<string>;\n  exception E;\n  fn leaf(): string;\n  @b.carrying\n  @b.swallow\n  @b.recover\n  fn first(x: string): string reads one effects one.post throws E, E throws E prevents effects keeps effects {\n    return leaf();\n  }\n  @b.wrap\n  fn second(): never throws E keeps effects;\n}\n",
                    &[],
                    &[
                        ("STATE_REQ2", "@b.carrying"),
                        ("READS_REQ1", "@b.carrying"),
                        ("STATE_REQ1", "@b.carrying"),
                        ("EFF_REQ2", "@b.carrying"),
                        ("READS_REQ2", "@b.carrying"),
                        ("REL_REQ1", "@b.carrying"),
                        ("REL_REQ1", "@b.carrying"),
                        ("REL_REQ4", "@b.carrying"),
                        ("DEC_REQ4", "@b.swallow"),
                        ("DEC_REQ14", "@b.swallow"),
                        ("DEC_REQ14", "@b.recover"),
                        ("DEC_REQ29", "@b.recover"),
                        ("REL_REQ2", "@b.wrap\n  fn second"),
                        ("DEC_REQ20", "@b.wrap\n  fn second"),
                        ("DEC_REQ21", "@b.wrap\n  fn second"),
                        ("DEC_REQ23", "@b.wrap\n  fn second"),
                    ],
                );
            },
        );
        t.case(
            "段 `wired`: 名前空間の順、宣言の順（op、例外、`decorator fn` を、通して）。一つの単位の中は、判定の順",
            || {
                assert_wired(
                    "namespace b {\n  state rows: list<string>;\n  read fn first(): string? reads rows;\n  fn hidden(): string;\n  exception X;\n  fn fail(): never throws X;\n  decorator fn late(next: fn) {\n    val unused = hidden();\n    next();\n  }\n  fn last() {\n    val unusedToo = hidden();\n  }\n}\nnamespace a {\n  model Body { note: string; }\n  state own: list<string>;\n  state one: single<string>;\n  @extern(\"legacy.go:Find\")\n  fn legacy(): string;\n  exception Odd(note: string): Body {\n    val note = \"a\";\n    b.hidden();\n  }\n  fn all(p: string, xs: string[]) {\n    own.put(p);\n    one.post(p);\n    val got = b.first();\n    b.fail();\n    val bare: string[];\n    val idle: string;\n    for (val item of xs) {\n      for (val p of xs) {\n        bare collect item;\n        got collect item;\n        return p;\n      }\n    }\n    val lateOne: string;\n    val early = lateOne;\n    lateOne = legacy();\n    p = b.hidden();\n    all(early, xs);\n    return got;\n  }\n}\n",
                    (1, 1),
                    &["TYPE_REQ16"],
                    &[
                        ("WIRE_REQ8", "val unused "),
                        ("WIRE_REQ8", "val unusedT"),
                        ("WIRE_REQ3", "exception O"),
                        ("WIRE_REQ4", "val no"),
                        ("WIRE_REQ17", "b.hidden();\n  }"),
                        ("WIRE_REQ3", "return g"),
                        ("WIRE_REQ4", "for (val p"),
                        ("WIRE_REQ6", "fn all"),
                        ("WIRE_REQ7", "fn all"),
                        ("WIRE_REQ8", "val ba"),
                        ("WIRE_REQ9", "b.fail"),
                        ("WIRE_REQ10", "lateOne;"),
                        ("WIRE_REQ11", "p = b."),
                        ("WIRE_REQ12", "val id"),
                        ("WIRE_REQ13", "return p"),
                        ("WIRE_REQ14", "got co"),
                        ("WIRE_REQ18", "fn all"),
                        ("WIRE_REQ20", "legacy();"),
                        ("NS_REQ4", "b.fail"),
                        ("NS_REQ4", "b.hidden();\n   "),
                        ("NS_REQ5", "b.firs"),
                        ("STATE_REQ1", "one.po"),
                        ("STATE_REQ6", "own.pu"),
                    ],
                );
            },
        );
        t.case(
            "段 `branched`: 名前空間の順、宣言の順。一つの op の中は、判定の順",
            || {
                assert_branched(
                    "namespace b {\n  model Order { id: string; }\n  state orders: list<Order>;\n  effect fn touch(order: Order): effects orders.put;\n  fn last(z: Order) {\n    disjoint {\n      touch(z);\n      touch(z);\n    }\n  }\n}\nnamespace a {\n  exception Failed;\n  exception Lost;\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n  }\n  state own: list<b.Order>;\n  effect fn risky(order: b.Order): throws Lost effects own.put;\n  fn use(x: b.Order[]);\n  fn note();\n  fn all(a: b.Order) {\n    disjoint {\n      {\n        risky(a);\n        use(own);\n      }\n      risky(a);\n    }\n    try {\n      risky(a);\n    } catch (e by Failure) {\n      Soft => note();\n    }\n  }\n  fn next(y: b.Order) {\n    disjoint {\n      b.touch(y);\n      b.touch(y);\n    }\n  }\n}\n",
                    &[
                        ("DISJ_REQ3", "disjoint {\n      touch(z)"),
                        ("MATCH_REQ9", "catch (e by"),
                        ("DISJ_REQ1", "disjoint {\n      {"),
                        ("DISJ_REQ1", "disjoint {\n      {"),
                        ("DISJ_REQ2", "disjoint {\n      {"),
                        ("DISJ_REQ3", "disjoint {\n      {"),
                        ("DISJ_REQ3", "disjoint {\n      b.touch"),
                    ],
                );
            },
        );
    }

    fn lint_req5(&self, t: &mut Suite) {
        // 名前空間 d のデコレータ mark を、名前空間 a、a.b、a.b.c、z の model に、一つずつ付けた仕様。
        const NESTED: &str = "namespace d {\n  decorator mark for model;\n}\nnamespace a {\n  @d.mark\n  model A { id: string; }\n}\nnamespace a.b {\n  @d.mark\n  model B { id: string; }\n}\nnamespace a.b.c {\n  @d.mark\n  model C { id: string; }\n}\nnamespace z {\n  @d.mark\n  model Z { id: string; }\n}\n";
        t.case(
            "名前空間を対象にする単位は、namespace が、いちばん近い祖先か、その名前空間のもの",
            || {
                let program = program_with(NESTED, None, &[]);
                let all = emitting(vec![target("a", &[]), target("a.b", &[])], &[]);
                assert_eq!(holders(&program, &all, 0), ["a.A"]);
                assert_eq!(holders(&program, &all, 1), ["a.b.B", "a.b.c.C"]);
                let only = emitting(vec![target("a", &[])], &[]);
                assert_eq!(holders(&program, &only, 0), ["a.A", "a.b.B", "a.b.c.C"]);
            },
        );
        t.case("名前が、単位の namespace で始まるだけの名前空間は、対象でない", || {
            let content = "namespace d {\n  decorator mark for model;\n}\nnamespace ab {\n  @d.mark\n  model A { id: string; }\n}\n";
            let all = emitting(vec![target("a", &[])], &[]);
            assert_eq!(holders(&program_with(content, None, &[]), &all, 0), Vec::<String>::new());
        });
        t.case(
            "同じ namespace の単位は、どちらも、対象にする",
            || {
                let program = program_with(NESTED, None, &[]);
                let all = emitting(vec![target("z", &[]), target("z", &[])], &[]);
                assert_eq!(holders(&program, &all, 0), ["z.Z"]);
                assert_eq!(holders(&program, &all, 1), ["z.Z"]);
            },
        );
        t.case(
            "namespace が空の単位は、何も、対象にしない",
            || {
                let program = program_with(NESTED, None, &[]);
                let all = emitting(vec![target("", &[])], &[]);
                assert_eq!(holders(&program, &all, 0), Vec::<String>::new());
            },
        );
        t.case(
            "対象は、位置のファイルが、単位の files か、shared にある宣言だけ",
            || {
                let program = program_with(NESTED, None, &[]);
                let elsewhere = Target {
                    files: vec!["spec/b.hozo".to_string()],
                    ..target("a", &[])
                };
                let all = emitting(vec![elsewhere.clone()], &[]);
                assert_eq!(holders(&program, &all, 0), Vec::<String>::new());
                let shared = Emitting {
                    shared: vec![PATH.to_string()],
                    ..emitting(vec![elsewhere], &[])
                };
                assert_eq!(holders(&program, &shared, 0), ["a.A", "a.b.B", "a.b.c.C"]);
            },
        );
        t.case("語彙のファイルの宣言は、shared に、そのファイルがあれば、対象", || {
            let vocabulary = "namespace note {\n  decorator mark for model;\n  @mark\n  model N { id: string; }\n}\n";
            let program = program_with("namespace a {\n  fn f();\n}\n", Some(vocabulary), &[]);
            let all = emitting(vec![target("note", &[])], &[]);
            assert_eq!(holders(&program, &all, 0), Vec::<String>::new());
            let shared = Emitting { shared: vec![VOCABULARY.to_string()], ..all };
            assert_eq!(holders(&program, &shared, 0), ["note.N"]);
        });
        t.case("別のプロジェクトから読んだ宣言は、ファイルが files にあっても、対象でない", || {
            let other = "namespace b {\n  export decorator mark for model;\n  @mark\n  export model B { id: string; }\n}\n";
            let program = program_across("namespace a {\n  fn f(): b.B;\n}\n", other);
            let wide = Target { files: vec![PATH.to_string(), format!("{OTHER}/b.hozo")], ..target("b", &[]) };
            let all = emitting(vec![wide], &[]);
            assert_eq!(holders(&program, &all, 0), Vec::<String>::new());
        });
        t.case("見るのは、宣言と、フィールドと、ケースに付けたデコレータ。IR の順", || {
            let content = "namespace a {\n  decorator mark for model, classify, field;\n  decorator tag for case of never;\n  decorator fn wrap();\n  @wrap\n  fn f();\n  @mark\n  classify Role of never {\n    @tag\n    Admin;\n    @tag\n    Member;\n  }\n  @mark\n  model M {\n    @mark\n    id: string;\n    name: string;\n  }\n}\n";
            let all = emitting(vec![target("a", &[])], &[]);
            assert_eq!(
                holders(&program_with(content, None, &[]), &all, 0),
                ["a.f", "a.Role", "a.Role.Admin", "a.Role.Member", "a.M", "a.M.id"]
            );
        });
        // 本体のない a.plain、a.other と、本体のある a.logged、`@hint` の a.note を、op に付けた仕様。
        const KINDS: &str = "namespace a {\n  decorator fn plain();\n  decorator fn other();\n  decorator fn logged(next: fn) { next(); }\n  @hint\n  decorator note for op, field;\n  @plain\n  @other\n  @logged\n  @note\n  fn f();\n}\n";
        t.case(
            "CFG_REQ19 は、本体のない、@hint でないデコレータのうち、interpreted にないもの",
            || {
                let program = program_with(KINDS, None, &[]);
                let all = emitting(vec![target("a", &[])], &["a.other"]);
                assert_errors(targeted(&program, &all), KINDS, &[("CFG_REQ19", "@plain")]);
                let none = emitting(vec![target("a", &[])], &[]);
                assert_errors(
                    targeted(&program, &none),
                    KINDS,
                    &[("CFG_REQ19", "@plain"), ("CFG_REQ19", "@other")],
                );
            },
        );
        t.case(
            "CFG_REQ2 は、単位の unsupported にあるデコレータ: 本体があっても、@hint でも",
            || {
                let program = program_with(KINDS, None, &[]);
                let all = emitting(
                    vec![target("a", &["a.logged", "a.note", "a.absent"])],
                    &["a.plain", "a.other"],
                );
                assert_errors(
                    targeted(&program, &all),
                    KINDS,
                    &[("CFG_REQ2", "@logged"), ("CFG_REQ2", "@note")],
                );
            },
        );
        t.case("同じ位置に、二つの規則の誤りがあれば、どちらも返す: 単位の中は、CFG_REQ2、CFG_REQ19 の順", || {
            let program = program_with(KINDS, None, &[]);
            let all = emitting(vec![target("a", &["a.plain"])], &["a.other"]);
            assert_errors(
                targeted(&program, &all),
                KINDS,
                &[("CFG_REQ2", "@plain"), ("CFG_REQ19", "@plain")],
            );
        });
        t.case(
            "同じ位置の、同じ規則の誤りは、一度だけ: 後ろの単位では、誤りにしない",
            || {
                let program = program_with(KINDS, None, &[]);
                let all = emitting(
                    vec![
                        target("a", &["a.logged"]),
                        target("a", &["a.logged", "a.note"]),
                    ],
                    &["a.plain", "a.other"],
                );
                assert_errors(
                    targeted(&program, &all),
                    KINDS,
                    &[("CFG_REQ2", "@logged"), ("CFG_REQ2", "@note")],
                );
            },
        );
        t.case("同じ行の、別の位置の誤りは、どちらも返す", || {
            let content = "namespace a {\n  decorator fn plain();\n  decorator fn other();\n  @plain @other\n  fn f();\n}\n";
            let program = program_with(content, None, &[]);
            let all = emitting(vec![target("a", &["a.plain", "a.other"])], &["a.plain", "a.other"]);
            assert_errors(
                targeted(&program, &all),
                content,
                &[("CFG_REQ2", "@plain"), ("CFG_REQ2", "@other")],
            );
        });
        // 汎用デコレータ a.label を、名前付きデコレータ a.tagged を通して付けた所と、直に付けた所のある仕様。
        const NAMED: &str = "namespace a {\n  decorator label(name: string) for field;\n  decorator tagged = label(\"t\");\n  model M {\n    @tagged\n    id: string;\n    @label(\"u\")\n    name: string;\n  }\n}\n";
        t.case("名前付きデコレータを通した適用は、汎用デコレータの FQN でも、名前付きデコレータの FQN でも、照らす", || {
            let program = program_with(NAMED, None, &[]);
            let named = emitting(vec![target("a", &["a.tagged"])], &["a.tagged"]);
            assert_errors(
                targeted(&program, &named),
                NAMED,
                &[("CFG_REQ2", "@tagged"), ("CFG_REQ19", "@label")],
            );
            let general = emitting(vec![target("a", &["a.label"])], &["a.label"]);
            assert_errors(
                targeted(&program, &general),
                NAMED,
                &[("CFG_REQ2", "@tagged"), ("CFG_REQ2", "@label")],
            );
        });
        t.case("誤りの並びは、単位の順（Emitting.targets の順）で、仕様の中の順ではない", || {
            let content = "namespace d {\n  decorator early for model;\n  decorator late for model;\n}\nnamespace a {\n  @d.early\n  model A { id: string; }\n}\nnamespace b {\n  @d.late\n  model B { id: string; }\n}\n";
            let program = program_with(content, None, &[]);
            let all = emitting(
                vec![target("b", &["d.late"]), target("a", &["d.early"])],
                &["d.early", "d.late"],
            );
            assert_errors(
                targeted(&program, &all),
                content,
                &[("CFG_REQ2", "@d.late"), ("CFG_REQ2", "@d.early")],
            );
        });
        t.case(
            "指すデコレータの宣言が、IR にない適用は、CFG_REQ19 にしない",
            || {
                let content = "namespace a {\n  @absent\n  fn f();\n}\n";
                let program = program_with(content, None, &["RES_REQ1"]);
                let all = emitting(vec![target("a", &[])], &[]);
                assert_eq!(holders(&program, &all, 0), ["a.f"]);
                assert_eq!(targeted(&program, &all), vec![]);
            },
        );
        t.case("CFG_REQ19 のメッセージは、その宣言で取れる直し方を並べる", || {
            let content = "namespace a {\n  exception E;\n  state items: list<string>;\n  fn note();\n  decorator plain for model;\n  decorator fn bare();\n  decorator fn throwing(): throws E;\n  @entry\n  decorator fn door(): outer throws E;\n  @entry\n  decorator fn gate();\n  decorator fn catching(): catches E recovers;\n  decorator fn reading(): reads items;\n  decorator fn writing(): effects items.post;\n  decorator fn calling(): implicit calls note;\n  decorator fn outer(): outer throws E;\n  @plain\n  model M { id: string; }\n  @bare @throwing @door @gate @catching @reading @writing @calling @outer\n  fn f();\n}\n";
            let program = program_with(content, None, &[]);
            let all = emitting(vec![target("a", &[])], &[]);
            let errors = targeted(&program, &all);
            assert_eq!(errors[1].message, "@a.bare を解釈するトランスパイラが、hozo.toml のどの単位にもない（何も生成されない）。デコレータの宣言に本体を書く。または、解釈するトランスパイラを、hozo.toml の単位の transpilers に並べる。または、解釈されなくてよい印なら、デコレータの宣言に @hint を付ける");
            let got: Vec<(bool, bool, bool)> = errors
                .iter()
                .map(|error| {
                    let has = |part: &str| error.message.contains(part);
                    (has("本体を書く"), has("transpilers に並べる"), has("@hint を付ける"))
                })
                .collect();
            let want = [
                (false, true, true),
                (true, true, true),
                (true, true, false),
                (true, true, false),
                (true, true, false),
                (true, true, false),
                (true, true, false),
                (true, true, false),
                (true, true, false),
                (true, true, false),
            ];
            assert_eq!(got, want);
        });
        t.case("単位がなければ、誤りはない", || {
            let program = program_with(KINDS, None, &[]);
            assert_eq!(targeted(&program, &emitting(vec![], &[])), vec![]);
        });
        t.case("op `lint`: 段 targeted の診断は、ほかの段の後ろで、既定の重要度は、warning。設定で、変えられる", || {
            let content = "namespace a {\n  decorator fn plain();\n  @plain\n  fn f();\n  model low { id: string; }\n}\n";
            let program = program_with(content, None, &[]);
            let limits = Limits { max_bindings: 5, max_nesting: 3 };
            let all = emitting(vec![target("a", &["a.plain"])], &[]);
            let lint = |settings: Vec<Setting>| -> Vec<(String, Severity)> {
                let got = hozo_lint::ops()
                    .lint(&program, &limits, &settings, &all)
                    .unwrap_or_else(|err| panic!("lint: want no error, got {err}"));
                got.into_iter().map(|each| (each.code, each.severity)).collect()
            };
            let code = |code: &str, severity: Severity| (code.to_string(), severity);
            assert_eq!(
                lint(vec![]),
                vec![
                    code("NAME_REQ1", Severity::Warning),
                    code("CFG_REQ2", Severity::Warning),
                    code("CFG_REQ19", Severity::Warning),
                ]
            );
            let changed = vec![
                Setting { key: "unsupported-decorator".to_string(), level: Level::Error },
                Setting { key: "uninterpreted-decorator".to_string(), level: Level::Off },
            ];
            assert_eq!(
                lint(changed),
                vec![code("NAME_REQ1", Severity::Warning), code("CFG_REQ2", Severity::Error)]
            );
        });
    }

    fn lint_req4(&self, t: &mut Suite) {
        // 段ごとの、規則に反する仕様と、それを、読む側の仕様として確かめたときの、誤りのコード。
        let wired = |program: &Program| {
            let limits = Limits {
                max_bindings: 5,
                max_nesting: 3,
            };
            Lint.wired(&hozo_lint::ops(), program, &limits)
                .unwrap_or_else(|err| panic!("wired: want no error, got {err}"))
        };
        let branched = |program: &Program| {
            Lint.branched(&hozo_lint::ops(), program)
                .unwrap_or_else(|err| panic!("branched: want no error, got {err}"))
        };
        type Stage<'a> = &'a dyn Fn(&Program) -> Vec<LintError>;
        let stages: [(&str, Stage, &str, &[&str]); 7] = [
            (
                "declared",
                &declared,
                "namespace b {\n  model low { id: string; }\n}\n",
                &["NAME_REQ1"],
            ),
            (
                "classified",
                &classified,
                "namespace b {\n  classify Late of never { }\n}\n",
                &["CLS_REQ2"],
            ),
            (
                "decorated",
                &decorated,
                "namespace b {\n  exception Late;\n  decorator fn late(): catches Late recovers throws Late;\n}\n",
                &["DEC_REQ6"],
            ),
            (
                "stated",
                &stated,
                "namespace b {\n  exception E;\n  state items: list<string?>;\n  state one: single<string>;\n  effect fn all(row: string): throws E, E effects one.delete;\n}\n",
                &["STATE_REQ3", "STATE_REQ1", "REL_REQ1"],
            ),
            (
                "signed",
                &signed,
                "namespace b {\n  state one: single<string>;\n  fn idle(): string reads one {\n    return \"a\";\n  }\n}\n",
                &["READS_REQ2"],
            ),
            (
                "wired",
                &wired,
                "namespace b {\n  fn hidden(): string;\n  model Body { note: string; }\n  exception Odd(note: string): Body {\n    val note = \"a\";\n    return { note: note };\n  }\n  decorator fn late(next: fn) {\n    val unused = hidden();\n    next();\n  }\n  fn last() {\n    val unusedToo = hidden();\n  }\n}\n",
                &["WIRE_REQ4", "WIRE_REQ8", "WIRE_REQ8"],
            ),
            (
                "branched",
                &branched,
                "namespace b {\n  model Order { id: string; }\n  state orders: list<Order>;\n  effect fn touch(order: Order): effects orders.put;\n  fn last(z: Order) {\n    disjoint {\n      touch(z);\n      touch(z);\n    }\n  }\n}\n",
                &["DISJ_REQ3"],
            ),
        ];
        let codes = |errors: Vec<LintError>| -> Vec<String> {
            errors.iter().map(|error| error.code.clone()).collect()
        };
        for (name, stage, content, own) in stages {
            t.case(
                &format!("段 `{name}`: 別のプロジェクトから読んだ宣言は、単位にしない"),
                || {
                    assert_eq!(codes(stage(&program_with(content, None, &[]))), own);
                    let across = program_across("namespace a {\n  fn f();\n}\n", content);
                    assert_eq!(stage(&across), vec![]);
                },
            );
        }
        t.case(
            "段 `stated`: 別のプロジェクトの `bind` は、IR になく、誤りにしない",
            || {
                let content =
                    "namespace b {\n  state items: list<string>;\n  bind items to b.*;\n}\n";
                assert_eq!(
                    codes(stated(&program_with(content, None, &[]))),
                    ["BIND_REQ6"]
                );
                let across = program_across("namespace a {\n  fn f();\n}\n", content);
                assert_eq!(stated(&across), vec![]);
            },
        );
        t.case(
            "op `lint`: 別のプロジェクトの宣言からは、診断を作らない",
            || {
                let content = "namespace b {\n  model low { id: string; }\n  classify Late of never { }\n  fn hidden(): string;\n  fn last() {\n    val unusedToo = hidden();\n  }\n}\n";
                let limits = Limits {
                    max_bindings: 5,
                    max_nesting: 3,
                };
                let lint = |program: &Program| {
                    hozo_lint::ops()
                        .lint(program, &limits, &vec![], &emitting(vec![], &[]))
                        .unwrap_or_else(|err| panic!("lint: want no error, got {err}"))
                };
                assert_eq!(lint(&program_with(content, None, &[])).len(), 3);
                let across = program_across("namespace a {\n  fn f();\n}\n", content);
                assert_eq!(lint(&across), vec![]);
            },
        );
        t.case(
            "読む側の `export` の宣言が、別のプロジェクトの、`export` のない宣言を見せても、誤りにしない",
            || {
                let own = "namespace a {\n  @b.guard\n  export fn f();\n}\n";
                let other =
                    "namespace b {\n  exception X;\n  export decorator fn guard(): throws X;\n}\n";
                let alone = format!("{other}namespace a {{\n  @b.guard\n  export fn f();\n}}\n");
                assert_eq!(
                    codes(declared(&program_with(&alone, None, &[]))),
                    ["NS_REQ6"]
                );
                assert_eq!(declared(&program_across(own, other)), vec![]);
            },
        );
        t.case(
            "読む側の宣言を確かめるときは、別のプロジェクトの宣言を、名前から引く",
            || {
                let own = "namespace a {\n  fn f(): string {\n    b.fail();\n    return \"a\";\n  }\n}\n";
                let other =
                    "namespace b {\n  export exception X;\n  export fn fail(): never throws X;\n}\n";
                let across = program_across(own, other);
                assert_errors(wired(&across), own, &[("WIRE_REQ9", "b.fail")]);
            },
        );
    }
}

#[test]
fn requirements() {
    run_requirements(&Cases);
}
