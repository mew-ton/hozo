//! ホバーのテスト。

use hozo_analyzer::generated::Reference;
use hozo_common::generated::SourceFile;
use hozo_ir::generated::{
    Decl, DirectEffect, EffectRef, EffectState, NamedEffect, Operation, Program, Signature,
    SignatureRelation,
};
use hozo_language_server as server;
use hozo_language_server::types::{
    Position, PositionEncoding, Range, TextDocumentIdentifier, TextDocumentPositionParams,
};
use hozo_runtime::testing::Suite;

use crate::source;

type Hovered = (String, (i64, i64), (i64, i64));

/// `a.hozo` 一つの仕様を解析したもの。
pub(crate) struct Spec {
    files: Vec<SourceFile>,
    references: Vec<Reference>,
    program: Program,
}

impl Spec {
    pub(crate) fn new(content: &str) -> Spec {
        let files = vec![source("a.hozo", content)];
        let analyzer = hozo_analyzer::ops();
        let references = analyzer
            .references(&files, &Vec::new())
            .expect("references");
        let analysis = analyzer.analyze(&files, &Vec::new(), &Vec::new());
        Spec {
            references,
            program: analysis.expect("an analysis").program,
            files,
        }
    }

    /// op `f` の `signature` を、`signature` にする。
    fn sign(&mut self, signature: Signature) {
        for decl in &mut self.program.namespaces[0].decls {
            if let Decl::Op(op) = decl {
                if op.name == "f" {
                    op.signature = signature.clone();
                }
            }
        }
    }

    fn hover_in(
        &self,
        encoding: PositionEncoding,
        uri: &str,
        line: i64,
        character: i64,
    ) -> Option<Hovered> {
        let params = TextDocumentPositionParams {
            text_document: TextDocumentIdentifier {
                uri: uri.to_string(),
            },
            position: Position { line, character },
        };
        let root = "/w".to_string();
        let got = server::hover(
            &root,
            &encoding,
            &params,
            &self.references,
            &self.program,
            &self.files,
        );
        got.map(|found| {
            let Range { start, end } = found.range;
            (
                found.contents.value,
                (start.line, start.character),
                (end.line, end.character),
            )
        })
    }

    /// 位置の名前の定義: URI と、範囲の始まりと終わり。
    pub(crate) fn definition(&self, line: i64, character: i64) -> Option<Hovered> {
        let params = TextDocumentPositionParams {
            text_document: TextDocumentIdentifier {
                uri: "file:///w/a.hozo".to_string(),
            },
            position: Position { line, character },
        };
        let got = server::definition(
            "/w",
            &PositionEncoding::Utf8,
            &params,
            &self.references,
            &self.program,
            &self.files,
        );
        got.map(|found| {
            let Range { start, end } = found.range;
            (
                found.uri,
                (start.line, start.character),
                (end.line, end.character),
            )
        })
    }

    fn hover(&self, line: i64, character: i64) -> Option<Hovered> {
        self.hover_in(PositionEncoding::Utf8, "file:///w/a.hozo", line, character)
    }
}

#[test]
fn hover() {
    let mut t = Suite::new();
    t.case("説明は、`description.body`", || {
            let spec = Spec::new("/**\n * M の説明。\n *\n * 二つ目の段落。\n */\nmodel M { id: string; }\nstate rows: list<M>;\n");
            assert_eq!(
                spec.hover(6, 18),
                Some((
                    "```hozo\nmodel M\n```\n\nM の説明。\n\n二つ目の段落。\n".to_string(),
                    (6, 17),
                    (6, 18)
                ))
            );
        });
    t.case("見出しは、宣言の形。名前は、見ている名前空間から見た名前。説明のない宣言は、コードブロックだけ", || {
            let spec = Spec::new("namespace a {\n  model M { id: string; }\n  scalar S extends string;\n  ambient scalar T;\n  union U { A: \"a\"; }\n  state rows: list<M>;\n  exception E;\n  classify K of M { One; Two; }\n  effect fn add(m: M): effects rows.post;\n  read fn all(): M[] reads rows;\n  ambient now: string;\n  decorator d for model;\n  decorator fn w(next: fn) { next(); }\n  @d\n  model N { s: S; t: T; u: U; }\n  @w\n  fn f(m: M) {\n    add(m);\n    val xs = all();\n    val l = [rows, now];\n    match (m by K) { One => add(m); else => throw E; };\n  }\n}\n");
            let heading = |line: i64, character: i64| {
                let (value, ..) = spec.hover(line, character).expect("a hover");
                value
            };
            let block = |head: &str| format!("```hozo\n{head}\n```\n");
            assert_eq!(heading(14, 15), block("scalar S extends string"));
            assert_eq!(heading(14, 21), block("ambient scalar T"));
            assert_eq!(heading(14, 27), block("union U"));
            assert_eq!(heading(13, 3), block("decorator d for model"));
            assert_eq!(heading(15, 3), block("decorator fn w()"));
            assert_eq!(heading(16, 10), block("model M"));
            assert_eq!(heading(17, 4), block("effect fn add(m: M): effects rows.post"));
            assert_eq!(heading(18, 13), block("read fn all(): M[] reads rows"));
            assert_eq!(heading(19, 13), block("state rows: list<M>"));
            assert_eq!(heading(19, 19), block("ambient now: string"));
            assert_eq!(heading(20, 16), block("classify K of M"));
            assert_eq!(heading(20, 50), block("exception E"));
        });
    t.case("op は、`signature` の一覧が続く", || {
            let mut spec = Spec::new("/** f の説明 */\nfn f(): void;\nfn g() { f(); }\n");
            let hover = |spec: &Spec| spec.hover(2, 9).expect("a hover").0;
            let direct = |state: &str, operation: Operation| {
                EffectRef::Direct(DirectEffect {
                    state: state.to_string(),
                    operation,
                })
            };
            let named = |effect: &str| {
                EffectRef::Named(NamedEffect {
                    effect: effect.to_string(),
                })
            };
            spec.sign(Signature {
                exceptions: Vec::new(),
                effects: Vec::new(),
                relations: Vec::new(),
                success_effects: Vec::new(),
                reads: Vec::new(),
                pure: true,
            });
            assert_eq!(
                hover(&spec),
                "```hozo\nfn f()\n```\n\nf の説明\n\nthrows: なし\n\neffects: なし\n\n純粋\n"
            );
            let relation = |exception: &str, effect: EffectRef, state: EffectState| {
                SignatureRelation {
                    exception: exception.to_string(),
                    effect,
                    state,
                }
            };
            spec.sign(Signature {
                exceptions: vec!["a.E".to_string(), "F".to_string(), "G".to_string(), "H".to_string()],
                effects: vec![named("a.add"), direct("rows", Operation::Post), direct("cur", Operation::Put), direct("cur", Operation::Delete)],
                relations: vec![
                    relation("a.E", named("a.add"), EffectState::Prevented),
                    relation("F", named("a.add"), EffectState::Unknown),
                    relation("a.E", direct("rows", Operation::Post), EffectState::Kept),
                    relation("a.E", direct("cur", Operation::Put), EffectState::Prevented),
                    relation("G", named("a.add"), EffectState::Kept),
                    relation("G", direct("cur", Operation::Delete), EffectState::Kept),
                    relation("H", named("a.add"), EffectState::Prevented),
                ],
                success_effects: Vec::new(),
                reads: vec!["rows".to_string(), "a.cur".to_string()],
                pure: false,
            });
            assert_eq!(
                hover(&spec),
                "```hozo\nfn f()\n```\n\nf の説明\n\nthrows:\n- `a.E` — prevents a.add | cur.put, keeps rows.post\n- `F`\n- `G` — keeps a.add | cur.delete\n- `H` — prevents a.add\n\neffects:\n- `a.add`\n- `rows.post`\n- `cur.put`\n- `cur.delete`\n\nreads:\n- `rows`\n- `a.cur`\n"
            );
        });
    t.case(
        "`range` は、名前の範囲を、選んだ数え方で数えたもの。名前の終わりも、名前のうち",
        || {
            let spec = Spec::new("model M { }\n/* あ😀 */ model N { m: M; }\n");
            let at = |encoding: PositionEncoding, character: i64| {
                spec.hover_in(encoding, "file:///w/a.hozo", 1, character)
                    .map(|(_, start, end)| (start, end))
            };
            assert_eq!(at(PositionEncoding::Utf16, 23), Some(((1, 23), (1, 24))));
            assert_eq!(at(PositionEncoding::Utf16, 24), Some(((1, 23), (1, 24))));
            assert_eq!(at(PositionEncoding::Utf8, 27), Some(((1, 27), (1, 28))));
            assert_eq!(at(PositionEncoding::Utf16, 22), None);
            assert_eq!(at(PositionEncoding::Utf16, 25), None);
        },
    );
    t.case(
        "名前がないか、ファイルがないか、見えている名前か、宣言が IR になければ、ない",
        || {
            let mut spec = Spec::new("model M { }\nmodel N { m: M; }\n");
            assert_eq!(spec.hover(0, 8), None);
            assert_eq!(
                spec.hover_in(PositionEncoding::Utf8, "file:///w/b.hozo", 1, 13),
                None
            );
            assert!(spec.hover(1, 13).is_some());
            spec.references[0].local = true;
            assert_eq!(spec.hover(1, 13), None);
            spec.references[0].local = false;
            spec.program.namespaces[0].name = "a".to_string();
            assert_eq!(spec.hover(1, 13), None);
            spec.program.namespaces[0].name = String::new();
            spec.program.namespaces[0].decls.remove(0);
            assert_eq!(spec.hover(1, 13), None);
        },
    );
    t.case(
        "`description.body` が空の宣言は、説明を持たない",
        || {
            let spec = Spec::new("/**\n * @param m 引数\n */\nmodel M { }\nmodel N { m: M; }\n");
            let (value, ..) = spec.hover(4, 13).expect("a hover");
            assert_eq!(value, "```hozo\nmodel M\n```\n");
        },
    );
    t.case("同じ名前の宣言は、最初のもの", || {
            let spec = Spec::new("/** 一つ目 */\nfn h(one: int): void;\n/** 二つ目 */\nfn h(two: int, three: int): void;\nfn g() { h(1); }\n");
            let (value, ..) = spec.hover(4, 9).expect("a hover");
            assert!(value.starts_with("```hozo\nfn h(one: int)\n```\n\n一つ目\n"), "{value}");
        });
    t.finish();
}

#[test]
fn hover_inside() {
    let mut t = Suite::new();
    let spec = Spec::new(
        "namespace a {\n  export model Order { id: string; total: int; }\n  /** 注文を返す */\n  fn find(id: string): Order;\n  export model Summary { total: int; }\n  /**\n   * まとめる\n   * @param id 注文の id\n   */\n  export fn summarize(id: string): Summary {\n    val order = find(id);\n    return { total: order.total };\n  }\n}\nnamespace b {\n  fn g(): a.Order;\n}\n",
    );
    let heading = |line: i64, character: i64| {
        let (value, start, end) = spec.hover(line, character).expect("a hover");
        let block = value.split("```\n").next().unwrap_or_default().to_string();
        (
            block.trim_start_matches("```hozo\n").to_string(),
            value,
            start,
            end,
        )
    };
    t.case(
        "呼び出しの名前は、呼び出し先の見出し: 引数と型",
        || {
            let (head, value, ..) = heading(10, 17);
            assert_eq!(head, "fn find(id: string): Order\n");
            assert!(value.contains("\n注文を返す\n"), "{value}");
        },
    );
    t.case(
        "宣言の名前は、その宣言。範囲は、名前の字句",
        || {
            let (head, value, start, end) = heading(9, 15);
            assert_eq!(head, "export fn summarize(id: string): Summary\n");
            assert!(value.contains("\nまとめる\n"), "{value}");
            assert_eq!((start, end), ((9, 12), (9, 21)));
        },
    );
    t.case(
        "val を使う所は、宣言の見出しと、val の行",
        || {
            let (head, value, ..) = heading(11, 21);
            assert_eq!(
                head,
                "export fn summarize(id: string): Summary\n  val order: Order\n"
            );
            assert!(!value.contains("まとめる"), "{value}");
        },
    );
    t.case(
        "引数を使う所は、宣言の見出しと、引数の行。説明は、@param",
        || {
            let (head, value, ..) = heading(10, 22);
            assert_eq!(
                head,
                "export fn summarize(id: string): Summary\n  id: string\n"
            );
            assert!(value.contains("```\n\n注文の id\n"), "{value}");
            let (head, ..) = heading(9, 23);
            assert_eq!(
                head,
                "export fn summarize(id: string): Summary\n  id: string\n"
            );
        },
    );
    t.case(
        "フィールドの名前は、model の見出しと、フィールドの行",
        || {
            let (head, ..) = heading(1, 37);
            assert_eq!(head, "export model Order\n  total: int\n");
        },
    );
    t.case(
        "別の名前空間の名前は、名前空間をつけて書く",
        || {
            let (head, ..) = heading(15, 15);
            assert_eq!(head, "export model a.Order\n");
            let (head, ..) = heading(15, 5);
            assert_eq!(head, "fn g(): a.Order\n");
        },
    );
    t.case(
        "名前でない所と、宣言の中の、名前でない語は、ない",
        || {
            assert_eq!(spec.hover(10, 4), None);
            assert_eq!(spec.hover(1, 25), None);
            assert_eq!(spec.hover(13, 0), None);
        },
    );
    t.finish();
}

#[test]
fn hover_members() {
    let mut t = Suite::new();
    let spec = Spec::new(
        "model M { }\nunion U {\n  /** アーム */\n  A: M;\n}\nclassify K of M {\n  One: M as M;\n  Two;\n}\nexception E;\nclassify C of any exception { Bad: any exception as E; Rest: any exception as else; }\ndecorator lim(n: int, ...rest: any state) for op, model;\nfn f(xs: M[]) {\n  for (val x of xs) { try { val y = x; } catch (e) { throw e; }; };\n}\n",
    );
    let head = |line: i64, character: i64| {
        let (value, ..) = spec.hover(line, character).expect("a hover");
        value
    };
    t.case("union のアームと、分類のケース", || {
        assert_eq!(head(3, 2), "```hozo\nunion U\n  A: M\n```\n\nアーム\n");
        assert_eq!(head(6, 3), "```hozo\nclassify K of M\n  One: M as M\n```\n");
        assert_eq!(head(7, 3), "```hozo\nclassify K of M\n  Two\n```\n");
        assert_eq!(
            head(10, 31),
            "```hozo\nclassify C of any exception\n  Bad: any exception as E\n```\n"
        );
        assert_eq!(
            head(10, 56),
            "```hozo\nclassify C of any exception\n  Rest: any exception as else\n```\n"
        );
    });
    t.case("デコレータの見出しと引数", || {
        assert_eq!(
            head(11, 11),
            "```hozo\ndecorator lim(n: int, ...rest: any state) for op, model\n```\n"
        );
        assert_eq!(
            head(11, 14),
            "```hozo\ndecorator lim(n: int, ...rest: any state) for op, model\n  n: int\n```\n"
        );
    });
    t.case(
        "引数、for の変数、catch の名前、入れ子の val。val を宣言した名前も",
        || {
            let line = |line: i64, character: i64| {
                let value = head(line, character);
                let lines: Vec<&str> = value.lines().collect();
                lines[2].to_string()
            };
            assert_eq!(line(13, 17), "  xs: M[]");
            assert_eq!(line(13, 37), "  for (val x: M of …)");
            assert_eq!(line(13, 32), "  val y: M");
            assert_eq!(
                head(13, 59),
                format!("```hozo\nfn f(xs: M[])\n  catch (e)\n```\n{}", signature())
            );
        },
    );
    t.case(
        "span が別のファイルの宣言は、カーソルを含まない",
        || {
            let mut moved = Spec::new("model M { }\n");
            assert!(moved.hover(0, 6).is_some());
            for decl in &mut moved.program.namespaces[0].decls {
                if let Decl::Model(model) = decl {
                    model.span.file = "b.hozo".to_string();
                }
            }
            assert_eq!(moved.hover(0, 6), None);
        },
    );
    t.finish();
}

/// 何も投げず、効果のない op の `signature` の一覧。
fn signature() -> &'static str {
    "\nthrows: なし\n\neffects: なし\n\n純粋\n"
}
