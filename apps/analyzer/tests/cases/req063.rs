//! `Requirement.ANALYZER_REQ63` のケース。

use super::*;

pub(super) fn analyzer_req63(t: &mut Suite) {
    const STATES: &str = "state rows: list<int>;\n  state other: single<int>;\n  read fn all(): int[] reads rows;\n  effect fn add(): effects rows.post;\n  effect fn del(): effects rows.delete;\n";
    let op_carried = |content: &str, name: &str| -> Carried {
        let got = ir(content);
        let found = ops(&got, "a").into_iter().find(|op| op.name == name);
        found
            .unwrap_or_else(|| panic!("want the op {name}"))
            .carried
            .clone()
    };
    t.case(
            "op の `carried.reads` と `carried.effects` は、宣言の適用の順に、運ぶ宣言の `reads` と `effects` の要素。中身の同じ要素は、最初の一つだけ。`calls` は、空",
            || {
                let content = format!(
                    "namespace a {{\n  {STATES}  decorator fn first(next: fn): reads other, all effects add, rows.put;\n  @repeatable\n  decorator fn second(next: fn): reads rows, other effects del, add, rows.put;\n  @second\n  @first\n  @second\n  fn o(): void reads rows effects add;\n}}\n"
                );
                assert_eq!(
                    op_carried(&content, "a.o"),
                    Carried {
                        reads: vec![
                            ReadRef::Direct(DirectRead { state: "a.rows".to_string() }),
                            ReadRef::Direct(DirectRead { state: "a.other".to_string() }),
                            named_read("a.all"),
                        ],
                        effects: vec![
                            named_effect("a.del"),
                            named_effect("a.add"),
                            direct_effect("a.rows", Operation::Put),
                        ],
                        calls: vec![],
                    }
                );
            },
        );
    t.case(
            "`state` が `$param:名前` の `DirectRead` は、その名前の引数の値の名前ごとに、`DirectRead`。state の `name` でない名前は、代わり `$missing:state`。その名前の引数がなければ、何も並べない",
            || {
                let content = format!(
                    "namespace a {{\n  {STATES}  @repeatable\n  decorator fn takes(next: fn, table: any state?, ...more: any state): reads table, other, more;\n  @takes(rows)\n  fn one(): void;\n  @takes()\n  fn empty(): void;\n  @takes(add, rows, other | rows, [rows, nope], \"x\")\n  fn many(): void;\n  @takes(table: rows)\n  @takes(table: other)\n  fn twice(): void;\n}}\n"
                );
                let states = |name: &str| -> Vec<String> {
                    let reads = op_carried(&content, name).reads.into_iter();
                    reads
                        .map(|read| match read {
                            ReadRef::Direct(read) => read.state,
                            ReadRef::Named(read) => format!("named {}", read.read),
                        })
                        .collect()
                };
                assert_eq!(states("a.one"), ["a.rows", "a.other"]);
                assert_eq!(states("a.empty"), ["a.other"]);
                assert_eq!(states("a.many"), [MISSING_STATE, "a.other", "a.rows"]);
                assert_eq!(states("a.twice"), ["a.rows", "a.other"]);
            },
        );
    t.case(
            "`effect` が `$param:名前` の `NamedEffect` は、その名前の引数の値の名前ごとに: effect は、その `name`、名前だけの union は、その `members` ごとに（effect でない `target` は、代わり）、ほかは、代わり `$missing:effect`",
            || {
                let content = format!(
                    "namespace a {{\n  {STATES}  exception Gone;\n  union Both {{ del; Gone; add; }}\n  decorator fn takes(next: fn, ...write: any effect): effects write, rows.put;\n  @takes(add)\n  fn one(): void;\n  @takes()\n  fn empty(): void;\n  @takes(Both)\n  fn opened(): void;\n  @takes(del | add, [add, rows])\n  fn many(): void;\n  @takes(3)\n  fn literal(): void;\n  implicit effect fn log();\n  @takes(log)\n  fn quiet(): void;\n}}\n"
                );
                let put = direct_effect("a.rows", Operation::Put);
                assert_eq!(op_carried(&content, "a.one").effects, [named_effect("a.add"), put.clone()]);
                assert_eq!(op_carried(&content, "a.empty").effects, std::slice::from_ref(&put));
                assert_eq!(
                    op_carried(&content, "a.opened").effects,
                    [named_effect("a.del"), named_effect(MISSING_EFFECT), named_effect("a.add"), put.clone()]
                );
                assert_eq!(
                    op_carried(&content, "a.many").effects,
                    [named_effect("a.del"), named_effect("a.add"), named_effect(MISSING_EFFECT), put.clone()]
                );
                assert_eq!(op_carried(&content, "a.literal").effects, [named_effect(MISSING_EFFECT), put.clone()]);
                assert_eq!(op_carried(&content, "a.quiet").effects, [named_effect("a.log"), put]);
            },
        );
    t.case(
            "名前付きデコレータを指す適用は、`=` の後ろの名前が指す、先頭のデコレータの宣言が、その `alias.args` で運ぶ。`decorator` が代わりの適用と、運ぶ宣言が名前付きデコレータの適用は、何も運ばない",
            || {
                let content = format!(
                    "namespace a {{\n  {STATES}  decorator fn takes(next: fn, table: any state): reads table effects add;\n  decorator short = takes(other);\n  decorator twice = short();\n  @short\n  fn o(): void;\n  @twice\n  @nope\n  fn empty(): void;\n}}\n"
                );
                assert_eq!(
                    op_carried(&content, "a.o"),
                    Carried {
                        reads: vec![ReadRef::Direct(DirectRead { state: "a.other".to_string() })],
                        effects: vec![named_effect("a.add")],
                        calls: vec![],
                    }
                );
                assert_eq!(
                    op_carried(&content, "a.empty"),
                    Carried { reads: vec![], effects: vec![], calls: vec![] }
                );
            },
        );
    const HOOKS: &str = "implicit fn hook(): void;\n  implicit fn check(): void;\n  implicit read fn peek(): int;\n  read fn plain(): int reads rows;\n  implicit effect fn log();\n";
    let told = |calls: &[CarriedCall]| -> Vec<String> {
        calls
            .iter()
            .map(|call| {
                let callee = match &call.callee {
                    Callee::Op(callee) => callee.op.clone(),
                    Callee::Read(callee) => callee.read.clone(),
                    Callee::Effect(callee) => match &callee.effect {
                        EffectRef::Named(effect) => effect.effect.clone(),
                        EffectRef::Direct(effect) => effect.state.clone(),
                    },
                    Callee::Proceed(_) => "next".to_string(),
                };
                let from = match &call.from {
                    CarriedFrom::Decl(from) => format!("decl[{}]", from.index),
                    CarriedFrom::Param(from) => format!("{}[{}]", from.param, from.index),
                };
                let state = call.state.as_deref().unwrap_or("-");
                let writes = call
                    .writes
                    .as_ref()
                    .map_or("-".to_string(), |writes| writes.join("+"));
                let target = if call.target.is_some() { "target" } else { "-" };
                format!("{callee} {from} {state} {target} {writes}")
            })
            .collect()
    };
    t.case(
            "`carried.calls` は、宣言の適用、引数の適用（引数を書いた順）の順に、運ぶ宣言の `implicitCalls` の要素ごとに、一つ。中身の同じものも、寄せない。`from` の `index` は、その `decorators` の中の番号",
            || {
                let content = format!(
                    "namespace a {{\n  {STATES}  {HOOKS}  @repeatable\n  decorator fn both(next: fn): implicit calls hook, check;\n  decorator plain for op, param;\n  @repeatable\n  decorator onParam for param: implicit calls check;\n  @plain\n  @both\n  @both\n  fn o(p: int, @onParam q: int, @plain @onParam @onParam r: int): void;\n}}\n"
                );
                assert_eq!(
                    told(&op_carried(&content, "a.o").calls),
                    [
                        "a.hook decl[1] - - -",
                        "a.check decl[1] - - -",
                        "a.hook decl[2] - - -",
                        "a.check decl[2] - - -",
                        "a.check q[0] - - -",
                        "a.check r[1] - - -",
                        "a.check r[2] - - -",
                    ]
                );
            },
        );
    t.case(
            "read の宣言の `carried.calls` の `state` は、`callee` が、`implicit` を書いた read のときだけ、その宣言の `state`。effect の宣言の `target` と `writes` は、`callee` が、`implicit` を書いた effect のときだけ、その宣言のもの。op の宣言は、どれも持たない",
            || {
                let content = format!(
                    "namespace a {{\n  {STATES}  {HOOKS}  decorator each for read, effect, op, param: implicit calls hook, peek, plain, log, add;\n  @each\n  read fn byId(@each id: int): int reads other;\n  @each\n  effect fn put(): effects other.put;\n  @each\n  implicit effect fn quiet();\n  @each\n  fn o(): void;\n}}\n"
                );
                let got = ir(&content);
                let read = reads(&got, "a").into_iter().find(|read| read.name == "a.byId").expect("read byId");
                assert_eq!(
                    told(&read.carried.calls),
                    [
                        "a.hook decl[0] - - -",
                        "a.peek decl[0] a.other - -",
                        "a.plain decl[0] - - -",
                        "a.log decl[0] - - -",
                        "a.add decl[0] - - -",
                        "a.hook id[0] - - -",
                        "a.peek id[0] a.other - -",
                        "a.plain id[0] - - -",
                        "a.log id[0] - - -",
                        "a.add id[0] - - -",
                    ]
                );
                let effect = |name: &str| {
                    let found = effects(&got, "a").into_iter().find(|effect| effect.name == name);
                    found.unwrap_or_else(|| panic!("want the effect {name}"))
                };
                let put = effect("a.put");
                assert_eq!(
                    told(&put.carried.calls),
                    [
                        "a.hook decl[0] - - -",
                        "a.peek decl[0] - - -",
                        "a.plain decl[0] - - -",
                        "a.log decl[0] - target a.other",
                        "a.add decl[0] - - -",
                    ]
                );
                assert_eq!(put.carried.calls[3].target, put.target);
                assert!(put.target.is_some());
                assert_eq!(
                    told(&effect("a.quiet").carried.calls)[3],
                    "a.log decl[0] - - -"
                );
                let op = ops(&got, "a").into_iter().find(|op| op.name == "a.o").expect("op o");
                assert_eq!(
                    told(&op.carried.calls),
                    [
                        "a.hook decl[0] - - -",
                        "a.peek decl[0] - - -",
                        "a.plain decl[0] - - -",
                        "a.log decl[0] - - -",
                        "a.add decl[0] - - -",
                    ]
                );
            },
        );
    t.case(
            "運ぶ宣言は、適用の指す宣言: 同じ名前の宣言は、付けた要素の種類を `targets` に持つ、先頭のもの。名前付きデコレータを指す適用では、元の、先頭のもの。同じ `name` の宣言が、いくつもあれば、名前の指す宣言は、先頭",
            || {
                let content = format!(
                    "namespace a {{\n  {STATES}  {HOOKS}  decorator k for param: implicit calls hook;\n  decorator k for read: implicit calls peek;\n  decorator k for read, op: implicit calls check;\n  decorator k for effect: implicit calls log;\n  decorator viaK = k();\n  decorator fn takes(next: fn, table: any state, write: any effect): reads table effects write;\n  @k\n  read fn byId(@k id: int): int reads other;\n  @k\n  fn o(): void;\n  @k\n  effect fn e(): effects rows.put;\n  fn viaAlias(@viaK id: int): void;\n  model peek2 {{ }}\n  implicit read fn peek2(): int;\n  decorator late for read: implicit calls peek2;\n  @late\n  read fn byKey(): int reads other;\n  model twin {{ }}\n  state twin: single<int>;\n  effect fn twin(): effects rows.post;\n  @takes(twin, twin)\n  fn p(): void;\n}}\n"
                );
                let got = ir(&content);
                let read = reads(&got, "a").into_iter().find(|read| read.name == "a.byId").expect("read byId");
                assert_eq!(
                    told(&read.carried.calls),
                    ["a.peek decl[0] a.other - -", "a.hook id[0] - - -"]
                );
                assert_eq!(told(&op_carried(&content, "a.o").calls), ["a.check decl[0] - - -"]);
                let late = reads(&got, "a").into_iter().find(|read| read.name == "a.byKey").expect("read byKey");
                assert_eq!(late.carried.calls.len(), 1);
                assert_eq!(late.carried.calls[0].state, None);
                let effect = effects(&got, "a").into_iter().find(|effect| effect.name == "a.e").expect("effect e");
                assert_eq!(told(&effect.carried.calls), ["a.log decl[0] - target a.rows"]);
                assert_eq!(told(&op_carried(&content, "a.viaAlias").calls), ["a.hook id[0] - - -"]);
                assert_eq!(
                    op_carried(&content, "a.p"),
                    Carried {
                        reads: vec![ReadRef::Direct(DirectRead { state: MISSING_STATE.to_string() })],
                        effects: vec![named_effect(MISSING_EFFECT)],
                        calls: vec![],
                    }
                );
            },
        );
    t.case("語彙のファイルのデコレータの宣言も、運ぶ", || {
            let vocabulary = "namespace http {\n  implicit fn hook(): void;\n  export decorator route for op, effect: implicit calls hook;\n}\n";
            let content = "namespace a {\n  @http.route\n  fn o(): void;\n}\n";
            let got = analyzed(&[(PATH, content)], &[(HTTP, vocabulary)]).program;
            let op = ops(&got, "a").into_iter().find(|op| op.name == "a.o").expect("op o");
            assert_eq!(told(&op.carried.calls), ["http.hook decl[0] - - -"]);
        });
}
