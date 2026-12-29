//! `Requirement.ANALYZER_REQ105` から `Requirement.ANALYZER_REQ111` までのケース。

use super::*;

pub(super) fn analyzer_req105(t: &mut Suite) {
    t.case(
            "`presence` のケースと、`literal` のケース: 後に書いた方の、`T` の、最初の字句。op の分類、状態の分類も、同じ",
            || {
                assert_diagnostics(
                    "classify A of boolean? { Yes: boolean? as true; Any: boolean? as boolean; }\nclassify B of boolean? { Any: boolean? as boolean; Yes: boolean? as true; No: boolean? as false; }\nfn find(): boolean?;\nclassify C of find { Yes: find as true; Any: find as boolean; }\nstate flag: nullable<boolean>;\nclassify D of flag { Yes: flag as true; Any: flag as boolean; }\n",
                    &[
                        spans(OVERLAP, 1, 66, 7),
                        spans(OVERLAP, 2, 69, 4),
                        spans(OVERLAP, 2, 91, 5),
                        spans(OVERLAP, 4, 54, 7),
                        spans(OVERLAP, 6, 54, 7),
                    ],
                );
            },
        );
    t.case(
            "共通の値のない分類、述語で決まる分類、対象のない分類は、診断にしない",
            || {
                assert_diagnostics(
                    "classify A of boolean? { Yes: boolean? as true; No: boolean? as false; Unset: boolean? as else; }\nclassify B of boolean? { Some: boolean? as boolean; Gone: boolean? as none; }\nclassify C of boolean? { Yes: boolean? as true; Any: boolean? as boolean; Other; }\nclassify D of never { X; Y; }\n",
                    &[],
                );
            },
        );
    t.case(
        "語彙のファイルの classify も見る。並びは、ほかの、ケースの誤りの後ろ",
        || {
            let overlap =
                "classify A of boolean? { Yes: boolean? as true; Any: boolean? as boolean; }\n";
            let content = format!("{overlap}classify B of any exception {{ X; }}\n");
            let got = parse_with(
                &[(PATH, &content)],
                &[(HTTP, &format!("namespace http {{ {overlap} }}"))],
            );
            let found: Vec<(&str, Option<&str>)> = got
                .iter()
                .map(|d| (d.code.as_str(), d.file.as_deref()))
                .collect();
            assert_eq!(
                found,
                [
                    ("CLS_REQ10", Some(PATH)),
                    (OVERLAP, Some(PATH)),
                    (OVERLAP, Some(HTTP)),
                ]
            );
            assert!(got
                .iter()
                .all(|d| d.severity == Severity::Error && !d.message.is_empty()));
        },
    );
}

pub(super) fn analyzer_req106(t: &mut Suite) {
    const SPEC: &str = "namespace a {\n  exception E;\n  exception F;\n  decorator fn d():\n    throws E\n    outer throws F;\n  export model Tok { v: string; }\n  model In { token: Tok; name: string; }\n  /** 包み */\n  export model Wrap { in: In; opt: Tok?; n: int; }\n  state cur: single<Tok>;\n  state rows: list<string>;\n  effect fn add(): effects rows.post;\n  model Plain { n: int; }\n  bind cur to a.*;\n  @d\n  export fn guarded(t: Tok, n: string): void reads rows effects add;\n  export fn deep(w: Wrap, o: Wrap?): void;\n  fn hidden(t: Tok): void;\n  export fn mixed(p: Plain, w: Wrap): void;\n  export fn plain(n: string): void;\n  export fn plain(t: Tok): void;\n}\nnamespace b {\n  state cur: single<a.Tok>;\n  state alt: single<a.Tok>;\n  bind cur to a.*;\n  bind alt to a.*;\n}\n";
    let viewed = |viewer: &str| {
        let got = hozo_analyzer::ops().viewed(&ir(SPEC), &viewer.to_string());
        got.unwrap_or_else(|err| panic!("want no error, got {err}"))
    };
    let bound = |viewed: &Viewed, op: &str| -> Vec<String> {
        let each = viewed.ops.0[op].bound.iter();
        each.map(|position| format!("{} <- {}", position.path.join("."), position.state))
            .collect()
    };
    let params = |viewed: &Viewed, op: &str| -> Vec<String> {
        let each = viewed.ops.0[op].params.iter();
        each.map(|param| param.name.clone()).collect()
    };
    // model `a.Wrap` のフィールド `n` の型。
    let own_wrap_n = |program: &Program| -> Type {
        let spaces = program.namespaces.iter();
        let mut decls = spaces.flat_map(|space| space.decls.iter());
        let found = decls.find_map(|decl| match decl {
            Decl::Model(model) if model.name == "a.Wrap" => Some(model.fields[2].type_.clone()),
            _ => None,
        });
        found.expect("a.Wrap")
    };
    let reference = |target: &str| {
        Type::Ref(RefType {
            target: target.to_string(),
        })
    };
    t.case(
        "op の名前ごとに、一つ。同じ名前の宣言は、最初のもの",
        || {
            let got = viewed("c");
            let names: Vec<&str> = got.ops.0.keys().map(String::as_str).collect();
            assert_eq!(
                names,
                ["a.deep", "a.guarded", "a.hidden", "a.mixed", "a.plain"]
            );
            assert_eq!(params(&got, "a.plain"), ["n"]);
        },
    );
    t.case(
            "例外は、v から見て求めたもの: op の名前空間でなければ、outer throws の例外も。reads と pure は、signature のもの",
            || {
                let program = ir(SPEC);
                let own = ops(&program, "a").into_iter().find(|op| op.name == "a.guarded").unwrap();
                assert_eq!(own.signature.exceptions, ["a.E"]);
                let inside = &viewed("a").ops.0["a.guarded"];
                let outside = &viewed("b").ops.0["a.guarded"];
                assert_eq!(inside.exceptions, ["a.E"]);
                assert_eq!(outside.exceptions, ["a.E", "a.F"]);
                for seen in [inside, outside] {
                    assert_eq!(seen.reads, own.signature.reads);
                    assert_eq!(seen.reads, ["a.rows"]);
                    assert_eq!(seen.pure, own.signature.pure);
                    assert_eq!(seen.effects, own.signature.effects);
                    assert_eq!(seen.effects.len(), 1);
                }
            },
        );
    t.case(
            "bound は、namespace が v の bind が、op に当たる位置。同じ path は、最初の bind だけ。params は、その位置を除いたもの",
            || {
                let inside = viewed("a");
                assert_eq!(bound(&inside, "a.hidden"), ["t <- a.cur"]);
                assert_eq!(params(&inside, "a.hidden"), Vec::<String>::new());
                let outside = viewed("b");
                assert_eq!(bound(&outside, "a.guarded"), ["t <- b.cur"]);
                assert_eq!(params(&outside, "a.guarded"), ["n"]);
                assert_eq!(bound(&outside, "a.hidden"), Vec::<String>::new());
                assert_eq!(params(&outside, "a.hidden"), ["t"]);
                let apart = viewed("c");
                assert_eq!(bound(&apart, "a.guarded"), Vec::<String>::new());
                assert_eq!(params(&apart, "a.guarded"), ["t", "n"]);
                assert_eq!(apart.synthesized, vec![]);
            },
        );
    t.case(
            "フィールドが位置の model は、その位置を除いた model を合成する: 親が先。省略できる型は、省略できるまま",
            || {
                let program = ir(SPEC);
                let own = ops(&program, "a").into_iter().find(|op| op.name == "a.deep").unwrap();
                let got = viewed("b");
                assert_eq!(
                    bound(&got, "a.deep"),
                    ["w.in.token <- b.cur", "w.opt <- b.cur", "o.in.token <- b.cur", "o.opt <- b.cur"]
                );
                let seen = &got.ops.0["a.deep"].params;
                assert_eq!(seen[0].type_, reference("b.deep$w"));
                assert_eq!(
                    seen[1].type_,
                    Type::Optional(Box::new(OptionalType { of: reference("b.deep$o") }))
                );
                let models: Vec<&Model> = got
                    .synthesized
                    .iter()
                    .map(|decl| match decl {
                        Decl::Model(model) => model,
                        other => panic!("want a model, got {other:?}"),
                    })
                    .collect();
                let shape = |model: &Model| -> (String, Vec<String>) {
                    let fields = model.fields.iter().map(|field| field.name.clone());
                    (model.name.clone(), fields.collect())
                };
                let shapes: Vec<(String, Vec<String>)> = models.iter().map(|model| shape(model)).collect();
                let want = |name: &str, fields: &[&str]| -> (String, Vec<String>) {
                    (name.to_string(), fields.iter().map(|field| field.to_string()).collect())
                };
                assert_eq!(
                    shapes,
                    [
                        want("b.deep$w", &["in", "n"]),
                        want("b.deep$w$in", &["name"]),
                        want("b.deep$o", &["in", "n"]),
                        want("b.deep$o$in", &["name"]),
                        want("b.mixed$w", &["in", "n"]),
                        want("b.mixed$w$in", &["name"]),
                    ]
                );
                assert_eq!(got.ops.0["a.mixed"].params[0].type_, reference("a.Plain"));
                assert_eq!(models[0].fields[0].type_, reference("b.deep$w$in"));
                assert_eq!(models[0].fields[1].type_, own_wrap_n(&program));
                for (at, model) in models.iter().enumerate() {
                    let from = if at < 4 { "a.deep" } else { "a.mixed" };
                    assert_eq!(model.synthesized_from.as_deref(), Some(from));
                    assert!(!model.exported && model.description.is_none());
                }
                assert_eq!(models[0].span, own.params[0].span);
                assert_eq!(models[2].span, own.params[1].span);
                assert_ne!(models[1].span, models[0].span);
            },
        );
}

pub(super) fn analyzer_req107(t: &mut Suite) {
    const SPEC: &str = "namespace app {\n  exception Rejected;\n  exception Taken;\n  exception Shut;\n  exception Bad;\n  exception Missing;\n  exception Boom;\n  exception Caught;\n  exception Failed;\n  exception Broken;\n  exception LimitExceeded;\n\n  state items: list<string>;\n  state door: nullable<string>;\n\n  effect fn addItem(v: string): throws Taken effects items.post;\n  read fn itemById(): string? reads items;\n\n  classify Size of string { Big: string as string; Small: string as string; }\n  classify Door of door { Opened; Closed; }\n\n  @entry decorator fn route();\n  decorator fn limited(): throws LimitExceeded prevents effects;\n  decorator fn swallow(): catches Caught ignores;\n  decorator fn guarded(next: fn) {\n    match (by Door) {\n      Opened => next();\n      Closed => throw Shut;\n    }\n  }\n  decorator fn noted(next: fn) {\n    next();\n    note();\n  }\n\n  fn leaf();\n  fn check(v: string): throws Bad;\n  fn fail(): never throws Boom;\n  fn risky(): throws Bad, Caught;\n  fn note(): throws Failed;\n  fn work(): throws Broken;\n\n  @swallow\n  fn inner() { risky(); }\n  fn other() { risky(); }\n\n  @route\n  export fn add(v: string) {\n    match (v by Size) {\n      Small => addItem(v);\n      Big   => throw Rejected;\n    }\n  }\n  @route\n  export fn byDoor() {\n    match (by Door) {\n      Opened => leaf();\n      Closed => throw Shut;\n    }\n  }\n  @route\n  export fn byValue() {\n    val v = itemById();\n    match (v by nullable) {\n      Some => check(v);\n      None => throw Missing;\n    }\n  }\n  @route\n  export fn twoArms() {\n    val v = itemById();\n    match (v by nullable) {\n      Some => check(v);\n      None => leaf();\n    }\n  }\n  @route\n  export fn byInput(v: string?) {\n    match (v by nullable) {\n      Some => check(v);\n      None => throw Missing;\n    }\n  }\n  @route\n  export fn looped(vs: string[]) {\n    for (val v of vs) {\n      check(v);\n    }\n  }\n  @route\n  export fn run() {\n    inner();\n    inner();\n    fail();\n  }\n  @route\n  export fn both() {\n    inner();\n    other();\n  }\n  @route\n  @limited\n  export fn limitedEntry() { leaf(); }\n  @route\n  @guarded\n  @noted\n  export fn wrapped() { work(); }\n\n  @limited\n  fn lim(): throws LimitExceeded;\n  fn made(): string throws Bad;\n  @route export fn returned(): string { return made(); }\n  @route export fn valued(): string {\n    val v = made();\n    return v;\n  }\n  @route export fn viaLimited() { lim(); }\n  @route export fn loopThen(vs: string[]) {\n    for (val v of vs) {\n      work();\n    }\n    work();\n  }\n  @route export fn loopBoth(vs: string[]) {\n    inner();\n    for (val v of vs) {\n      other();\n    }\n  }\n  decorator fn audited(): implicit calls note;\n  @route @audited export fn carried() { leaf(); }\n}\n";
    const TRY: &str = "namespace app {\n  exception Refused;\n  exception Broken;\n  exception Other;\n  classify Failure of any exception {\n    Soft: any exception as Refused;\n    Hard: any exception as else;\n  }\n  @entry decorator fn route();\n  decorator fn quiet(next: fn) {\n    try { next(); } catch (e) { }\n  }\n  fn send(): throws Refused, Broken;\n  fn note(): throws Other;\n\n  @route export fn swallow() { try { send(); } catch (e) { } }\n  @route export fn noteAndRethrow() { try { send(); } catch (e) { note(); throw e; } }\n  @route export fn classified() {\n    try { send(); } catch (e by Failure) {\n      Soft => note();\n      Hard => throw e;\n    }\n  }\n  @route export fn replace() { try { send(); } catch (e) { throw Other; } }\n  @route export fn replaceArm() {\n    try { send(); } catch (e by Failure) {\n      Soft => throw Other;\n      Hard => throw e;\n    }\n  }\n  @route export fn outside() {\n    try { note(); } catch (e) { }\n    note();\n  }\n  @route @quiet export fn hushed() { send(); }\n\n  exception Late;\n  state door: nullable<string>;\n  classify Door of door { Opened; Closed; }\n  @route export fn replaceHard() {\n    try { send(); } catch (e by Failure) {\n      Soft => note();\n      Hard => throw Late;\n    }\n  }\n  @route export fn skipLoop(vs: string[]) {\n    try {\n      for (val v of vs) {\n        send();\n      }\n      note();\n    } catch (e) { throw Late; }\n  }\n  @route export fn twiceCaught() { try { send(); send(); } catch (e) { } }\n  @route export fn classifiedLoop(vs: string[]) {\n    try { send(); } catch (e by Failure) {\n      Soft => note();\n      Hard => throw e;\n    }\n    for (val v of vs) {\n      send();\n    }\n  }\n  @route export fn rethrowArm() {\n    try { send(); } catch (e) {\n      match (by Door) {\n        Opened => throw e;\n        Closed => note();\n      }\n    }\n  }\n}\n";
    const EDGE: &str = "namespace gate {\n  exception Net;\n  @entry decorator fn remote(): outer throws Net;\n}\nnamespace ext {\n  export exception Down;\n  @gate.remote\n  export fn charge(): throws Down;\n  export fn peek(): string?;\n}\nnamespace store {\n  exception Full;\n  export fn save() { put(); }\n  fn put(): throws Full;\n}\nnamespace api {\n  exception Late;\n  @gate.remote\n  export fn ping(): throws Late;\n}\nnamespace app {\n  exception Empty;\n  @gate.remote\n  export fn run() {\n    ext.charge();\n    store.save();\n    api.ping();\n  }\n  @gate.remote\n  export fn look() {\n    val v = ext.peek();\n    match (v by nullable) {\n      Some => store.save();\n      None => throw Empty;\n    }\n  }\n}\n";
    // 単位を、名前空間ごとに一つずつ置いた、すべての出力の設定。同じ名前を二度書けば、単位が二つ。
    let configs = |units: &[&str]| {
        let mut configs = NamespaceConfigs(Default::default());
        for (at, unit) in units.iter().enumerate() {
            let config = NamespaceConfig {
                index: at as i64 + 1,
                language: "go".to_string(),
                base: "t".to_string(),
                out: format!("gen/{unit}"),
                dir: String::new(),
                transpilers: vec!["t".to_string()],
                options: TranspilerOptions(Default::default()),
                seams: Seams(Default::default()),
                language_options: TranspilerOptions(Default::default()),
            };
            configs.0.entry(unit.to_string()).or_default().push(config);
        }
        configs
    };
    let entries = |spec: &str, viewer: &str, units: &[&str]| -> Vec<Entry> {
        let namespaces = configs(units);
        let output = Output {
            viewer: viewer.to_string(),
            config: namespaces.0[viewer][0].clone(),
            files: vec![PATH.to_string()],
        };
        let got = hozo_analyzer::ops().entries(&ir(spec), &namespaces, &output);
        got.unwrap_or_else(|err| panic!("want no error, got {err}"))
    };
    // `<例外> <種類> <label> made|human <言うこと>`。受ける道は、頭に `caught `。
    let line = |source: &EntrySource| -> String {
        let kind = format!("{:?}", source.kind).to_lowercase();
        let mut out = format!("{} {kind} {}", source.exception, source.label);
        if !source.why.is_empty() {
            assert!(source.steps.is_empty());
            return out + " human";
        }
        out += " made";
        for step in &source.steps {
            let mut at = format!("{:?} {}", step.kind, step.name).to_lowercase();
            at = at.replacen(&step.name.to_lowercase(), &step.name, 1);
            if !step.decorator.is_empty() {
                at = format!("{at}@{}", step.decorator);
            }
            if !step.via.is_empty() {
                at = format!("{}>{at}", step.via.join(">"));
            }
            out += &match step.verb {
                EntryStepVerb::Throws => format!(" [{at} throws {}]", step.exception),
                EntryStepVerb::None => format!(" [{at} none]"),
                EntryStepVerb::Is => format!(" [{at} is {}]", step.case),
            };
        }
        out
    };
    let lines = |spec: &str, entry: &str, units: &[&str]| -> Vec<String> {
        let (viewer, _) = entry.rsplit_once('.').unwrap();
        let all = entries(spec, viewer, units);
        let found = all.iter().find(|found| found.op == entry).expect("entry");
        if !found.blocked.is_empty() {
            assert!(found.sources.is_empty() && found.caught.is_empty());
            return vec![format!("blocked {}", found.blocked)];
        }
        let caught = found
            .caught
            .iter()
            .map(|source| format!("caught {}", line(source)));
        found.sources.iter().map(line).chain(caught).collect()
    };
    let whys = |spec: &str, entry: &str| -> Vec<String> {
        let all = entries(spec, "app", &["app"]);
        let found = all.iter().find(|found| found.op == entry).expect("entry");
        found
            .sources
            .iter()
            .map(|source| source.why.clone())
            .collect()
    };
    t.case(
            "入口は、対象のファイルにあり、entry のデコレータを持つ op。normal は、never を返さないとき",
            || {
                const LIST: &str = "namespace app {\n  exception Boom;\n  @entry decorator fn route();\n  decorator fn plain();\n\n  @route\n  export fn first(): string;\n  @plain\n  export fn notEntry(): string;\n  export fn bare(): string;\n  @route\n  export fn halt(): never throws Boom;\n}\n";
                let got = entries(LIST, "app", &["app"]);
                let seen: Vec<_> = got.iter().map(|entry| (entry.op.as_str(), entry.normal, entry.sources.len())).collect();
                assert_eq!(seen, [("app.first", true, 0), ("app.halt", false, 1)]);
                let namespaces = configs(&["app"]);
                let output = Output {
                    viewer: "app".to_string(),
                    config: namespaces.0["app"][0].clone(),
                    files: vec!["spec/other.hozo".to_string()],
                };
                let got = hozo_analyzer::ops().entries(&ir(LIST), &namespaces, &output);
                assert_eq!(got.unwrap(), []);
            },
        );
    t.case("発生源: 効果、アーム、葉、never、デコレータ。アームに入る条件", || {
            let of = |entry: &str| lines(SPEC, &format!("app.{entry}"), &["app"]);
            assert_eq!(
                of("add"),
                [
                    "app.Taken effect app.addItem made [effect app.addItem throws app.Taken]",
                    "app.Rejected arm app.add.Big made [classify app.Size is Big]",
                ]
            );
            assert_eq!(of("byDoor"), ["app.Shut arm app.byDoor.Closed made [classify app.Door is Closed]"]);
            assert_eq!(
                of("byValue"),
                [
                    "app.Bad leaf app.check made [leaf app.check throws app.Bad]",
                    "app.Missing arm app.byValue.None made [read app.itemById none]",
                ]
            );
            assert_eq!(of("twoArms"), ["app.Bad leaf app.check human"]);
            assert_eq!(
                of("byInput"),
                [
                    "app.Bad leaf app.check made [leaf app.check throws app.Bad]",
                    "app.Missing arm app.byInput.None human",
                ]
            );
            assert_eq!(of("looped"), ["app.Bad leaf app.check human"]);
            assert_eq!(
                of("run"),
                [
                    "app.Bad leaf app.risky made [leaf app.risky throws app.Bad]",
                    "app.Boom never app.fail made",
                ]
            );
            assert_eq!(
                of("both"),
                [
                    "app.Bad leaf app.risky made [leaf app.risky throws app.Bad]",
                    "app.Caught leaf app.risky made [leaf app.risky throws app.Caught]",
                ]
            );
            assert_eq!(
                of("limitedEntry"),
                ["app.LimitExceeded decorator app.limitedEntry@app.limited made [decorator app.limitedEntry@app.limited throws app.LimitExceeded]"]
            );
            assert_eq!(
                of("wrapped"),
                [
                    "app.Broken leaf app.work made [leaf app.work throws app.Broken]",
                    "app.Failed leaf app.note made [leaf app.note throws app.Failed]",
                    "app.Shut arm app.wrapped@app.guarded.Closed made [classify app.Door is Closed]",
                ]
            );
        });
    t.case("文の式の呼び出し。同じ発生源。途中の op が投げない例外。流れにない例外", || {
            let of = |entry: &str| lines(SPEC, &format!("app.{entry}"), &["app"]);
            let made = "app.Bad leaf app.made made [leaf app.made throws app.Bad]";
            assert_eq!(of("returned"), [made]);
            assert_eq!(of("valued"), [made]);
            assert_eq!(
                of("viaLimited"),
                ["app.LimitExceeded decorator app.lim@app.limited made [decorator app.lim@app.limited throws app.LimitExceeded]"]
            );
            assert_eq!(of("loopThen"), ["app.Broken leaf app.work made [leaf app.work throws app.Broken]"]);
            assert_eq!(
                of("loopBoth"),
                [
                    "app.Bad leaf app.risky made [leaf app.risky throws app.Bad]",
                    "app.Caught leaf app.risky human",
                ]
            );
            assert_eq!(of("carried"), ["app.Failed unknown  human"]);
            assert_eq!(whys(SPEC, "app.carried"), ["出どころが、流れの中に、見つからない"]);
            let all = entries(SPEC, "app", &["app"]);
            let field = |entry: &str, at: usize| {
                let found = all.iter().find(|found| found.op == entry).expect("entry");
                let source = &found.sources[at];
                (source.name.clone(), source.decorator.clone(), source.cases.clone(), source.catch)
            };
            let text = |name: &str, decorator: &str| (name.to_string(), decorator.to_string());
            let (name, decorator, cases, catch) = field("app.add", 1);
            assert_eq!(((name, decorator), cases, catch), (text("app.add", ""), vec!["Big".to_string()], false));
            let (name, decorator, cases, _) = field("app.wrapped", 2);
            assert_eq!(((name, decorator), cases), (text("app.wrapped", "app.guarded"), vec!["Closed".to_string()]));
            let (name, decorator, _, _) = field("app.limitedEntry", 0);
            assert_eq!((name, decorator), text("app.limitedEntry", "app.limited"));
        });
    t.case("対象のファイルにない op は、中を辿らない。通す出力は、index か base で決まる", || {
            const A: &str = "namespace app {\n  exception E;\n  exception L;\n  @entry decorator fn route();\n  decorator fn limited(): throws L prevents effects;\n  fn leaf(): throws E;\n  @route export fn run() {\n    helper();\n    store.save();\n  }\n}\n";
            const B: &str = "namespace app {\n  @limited\n  fn helper() { leaf(); }\n}\nnamespace store {\n  export exception Full;\n  export fn save() { put(); }\n  fn put(): throws Full;\n}\n";
            let program = analyzed(&[(PATH, A), ("spec/b.hozo", B)], &[]).program;
            let config = |index: i64, base: &str| NamespaceConfig {
                index,
                base: base.to_string(),
                ..configs(&["x"]).0["x"][0].clone()
            };
            let of = |store: NamespaceConfig| {
                let pairs = [("app".to_string(), vec![config(1, "t")]), ("store".to_string(), vec![store])];
                let output = Output {
                    viewer: "app".to_string(),
                    config: config(1, "t"),
                    files: vec![PATH.to_string()],
                };
                let got = hozo_analyzer::ops().entries(&program, &NamespaceConfigs(pairs.into()), &output);
                got.unwrap()[0].sources.iter().map(line).collect::<Vec<_>>()
            };
            let helper = [
                "app.E leaf app.helper made [leaf app.helper throws app.E]",
                "app.L leaf app.helper made [leaf app.helper throws app.L]",
            ];
            let with = |last: &str| [helper[0], helper[1], last].map(str::to_string);
            assert_eq!(of(config(2, "t")), with("store.Full leaf store.put made [store>leaf store.put throws store.Full]"));
            assert_eq!(of(config(1, "u")), with("store.Full leaf store.save made [store>leaf store.save throws store.Full]"));
            assert_eq!(of(config(2, "u")), with("store.Full external store.save made [op store.save throws store.Full]"));
        });
    t.case("値を「ない」にする条件は、値の発生源を辿って決める", || {
            const NONE: &str = "namespace app {\n  exception A;\n  exception B;\n  state door: nullable<string>;\n  state rows: list<string>;\n  read fn find(): string? reads rows;\n  @entry decorator fn route();\n  fn leaf(): throws B;\n  fn pick(v: string?) {\n    match (v by nullable) {\n      Some => leaf();\n      None => throw A;\n    }\n  }\n  fn found(): string? {\n    val x = find();\n    return x;\n  }\n  fn again(): string? {\n    val x = again();\n    return x;\n  }\n  fn raw(): string?;\n  read fn keep(): string reads rows;\n  fn solid(): string? {\n    val x = keep();\n    return x;\n  }\n  model Pair { left: string?; }\n  state box: single<Pair>;\n  @route export fn bySolid() {\n    val v = solid();\n    match (v by nullable) {\n      Some => leaf();\n      None => throw A;\n    }\n  }\n  @route export fn byPart() {\n    match (box.left by nullable) {\n      Some => leaf();\n      None => throw A;\n    }\n  }\n  @route export fn inArms() {\n    disjoint {\n      {\n        val x = find();\n        match (x by nullable) {\n          Some => leaf();\n          None => throw A;\n        }\n      }\n      {\n        val x = find();\n      }\n    }\n  }\n  @route export fn byState() {\n    match (door by nullable) {\n      Some => leaf();\n      None => throw A;\n    }\n  }\n  @route export fn byArg() {\n    val v = find();\n    pick(v);\n  }\n  @route export fn byReturn() {\n    val v = found();\n    match (v by nullable) {\n      Some => leaf();\n      None => throw A;\n    }\n  }\n  @route export fn byLeaf() {\n    val v = raw();\n    match (v by nullable) {\n      Some => leaf();\n      None => throw A;\n    }\n  }\n  @route export fn byAgain() {\n    val v = again();\n    match (v by nullable) {\n      Some => leaf();\n      None => throw A;\n    }\n  }\n}\n";
            let of = |entry: &str| lines(NONE, &format!("app.{entry}"), &["app"]);
            let arm = |entry: &str, label: &str, said: &str| {
                assert_eq!(of(entry)[1], format!("app.A arm app.{label}.None {said}"));
            };
            arm("byState", "byState", "made [state app.door none]");
            arm("byArg", "pick", "made [read app.find none]");
            arm("byReturn", "byReturn", "made [read app.find none]");
            arm("byLeaf", "byLeaf", "made [leaf app.raw none]");
            arm("byAgain", "byAgain", "human");
            assert_eq!(whys(NONE, "app.byAgain"), ["", "値の出どころを、辿りきれない"]);
            arm("bySolid", "bySolid", "human");
            assert_eq!(whys(NONE, "app.bySolid")[1], "read app.keep が、「ない」を返せない");
            arm("byPart", "byPart", "human");
            assert_eq!(whys(NONE, "app.byPart")[1], "状態 app.box の値の一部で決まる");
            arm("inArms", "inArms", "human");
            assert_eq!(whys(NONE, "app.inArms")[1], "値 x の出どころが、一つに決まらない");
            assert_eq!(whys(SPEC, "app.byInput"), ["", "入口の入力（v）で決まる"]);
            assert_eq!(whys(SPEC, "app.looped"), ["繰り返し（for）の中にある"]);
            assert_eq!(whys(SPEC, "app.twoArms"), ["値で決まり、入るのに、値が要るアーム（Some）"]);
        });
    t.case("try: ブロックの中の発生源は、throw e で足すか、受ける道にする", || {
            let of = |entry: &str| lines(TRY, &format!("app.{entry}"), &["app"]);
            assert_eq!(
                of("swallow"),
                [
                    "caught app.Refused leaf app.send made [leaf app.send throws app.Refused]",
                    "caught app.Broken leaf app.send made [leaf app.send throws app.Broken]",
                ]
            );
            assert_eq!(
                of("noteAndRethrow"),
                [
                    "app.Other leaf app.note made [leaf app.send throws app.Refused] [leaf app.note throws app.Other]",
                    "app.Refused leaf app.send made [leaf app.send throws app.Refused]",
                    "app.Broken leaf app.send made [leaf app.send throws app.Broken]",
                ]
            );
            assert_eq!(
                of("classified"),
                [
                    "app.Other leaf app.note made [leaf app.send throws app.Refused] [leaf app.note throws app.Other]",
                    "app.Broken leaf app.send made [leaf app.send throws app.Broken]",
                    "caught app.Refused leaf app.send made [leaf app.send throws app.Refused]",
                ]
            );
            assert_eq!(of("replace"), ["app.Other arm app.replace.catch made [leaf app.send throws app.Refused]"]);
            assert_eq!(
                of("replaceArm"),
                [
                    "app.Other arm app.replaceArm.catch.Soft made [leaf app.send throws app.Refused]",
                    "app.Broken leaf app.send made [leaf app.send throws app.Broken]",
                ]
            );
            assert_eq!(
                of("outside"),
                [
                    "app.Other leaf app.note made [leaf app.note throws app.Other]",
                    "caught app.Other leaf app.note human",
                ]
            );
            let other = "app.Other leaf app.note made [leaf app.send throws app.Refused] [leaf app.note throws app.Other]";
            assert_eq!(
                of("replaceHard"),
                [
                    other,
                    "app.Late arm app.replaceHard.catch.Hard made [leaf app.send throws app.Broken]",
                    "caught app.Refused leaf app.send made [leaf app.send throws app.Refused]",
                ]
            );
            assert_eq!(of("skipLoop"), ["app.Late arm app.skipLoop.catch made [leaf app.note throws app.Other]"]);
            assert_eq!(of("twiceCaught").len(), 2);
            assert_eq!(
                of("classifiedLoop"),
                [
                    other,
                    "app.Broken leaf app.send made [leaf app.send throws app.Broken]",
                    "app.Refused leaf app.send human",
                    "caught app.Refused leaf app.send human",
                ]
            );
            assert_eq!(
                of("rethrowArm"),
                [
                    "app.Refused leaf app.send human",
                    "app.Broken leaf app.send human",
                    other,
                    "caught app.Refused leaf app.send human",
                    "caught app.Broken leaf app.send human",
                ]
            );
            assert_eq!(whys(TRY, "app.rethrowArm")[0], "例外を受けた後の道の、match のアームにある");
            let all = entries(TRY, "app", &["app"]);
            let replaced = all.iter().find(|found| found.op == "app.replace").expect("entry");
            assert!(replaced.sources[0].catch);
            assert_eq!(
                of("hushed"),
                [
                    "caught app.Refused leaf app.send made [leaf app.send throws app.Refused]",
                    "caught app.Broken leaf app.send made [leaf app.send throws app.Broken]",
                ]
            );
        });
    t.case(
        "別の名前空間の op: 通す出力があれば、中を辿り、なければ、external。境界の発生源",
        || {
            assert_eq!(
                lines(EDGE, "app.run", &["app", "store", "api"]),
                [
                    "ext.Down external ext.charge made [op ext.charge throws ext.Down]",
                    "gate.Net boundary ext.charge@gate.remote made [op ext.charge throws gate.Net]",
                    "gate.Net boundary api.ping@gate.remote made [op api.ping throws gate.Net]",
                    "store.Full leaf store.put made [store>leaf store.put throws store.Full]",
                    "api.Late external api.ping made [op api.ping throws api.Late]",
                ]
            );
            assert_eq!(
                lines(EDGE, "app.look", &["app", "store", "api"]),
                [
                    "store.Full leaf store.put made [store>leaf store.put throws store.Full]",
                    "app.Empty arm app.look.None made [op ext.peek none]",
                ]
            );
            let all = entries(EDGE, "app", &["app", "store", "api"]);
            let names: Vec<&str> = all.iter().map(|entry| entry.op.as_str()).collect();
            assert_eq!(names, ["app.run", "app.look"]);
            assert_eq!(all[0].sources[1].decorator, "gate.remote");
            assert_eq!(
                lines(EDGE, "app.run", &["app", "store", "store", "api"]),
                ["blocked 名前空間 store を出力する、基底 t の単位が、二つ以上ある"]
            );
        },
    );
}

pub(super) fn analyzer_req108(t: &mut Suite) {
    t.case("viewer、config、files は、output のもの。ほかは、viewed と entries の返したもの", || {
            const SPEC: &str = "namespace a {\n  exception E;\n  @entry decorator fn route();\n  export model Tok { v: string; }\n  model Wrap { tok: Tok; n: int; }\n  state cur: single<Tok>;\n  bind cur to a.*;\n  @route\n  export fn run(w: Wrap): void throws E;\n}\n";
            let program = ir(SPEC);
            let config = NamespaceConfig {
                index: 1,
                language: "go".to_string(),
                base: "t".to_string(),
                out: "gen".to_string(),
                dir: String::new(),
                transpilers: vec!["t".to_string()],
                options: TranspilerOptions(Default::default()),
                seams: Seams(Default::default()),
                language_options: TranspilerOptions(Default::default()),
            };
            let namespaces = NamespaceConfigs([("a".to_string(), vec![config.clone()])].into());
            let output = Output {
                viewer: "a".to_string(),
                config,
                files: vec![PATH.to_string()],
            };
            let got = hozo_analyzer::ops().view(&program, &namespaces, &output).unwrap();
            let viewed = hozo_analyzer::ops().viewed(&program, &output.viewer).unwrap();
            let entries = hozo_analyzer::ops().entries(&program, &namespaces, &output).unwrap();
            assert_eq!((&got.viewer, &got.config, &got.files), (&output.viewer, &output.config, &output.files));
            assert_eq!(got.synthesized.len(), 1);
            assert_eq!((&got.ops, &got.synthesized), (&viewed.ops, &viewed.synthesized));
            assert_eq!(entries.len(), 1);
            assert_eq!(got.entries, entries);
        });
}

pub(super) fn analyzer_req109(t: &mut Suite) {
    t.case("宣言の種類ごとの kind と、子", || {
            assert_outline(
                "/** d */\nmodel M { a: int; override b; }\nmodel I { [k: string]: int; }\nscalar S extends string;\nunion U { A: M; B: { x: int; }; N; }\nstate s: list<M>;\nfn f();\nexception E;\neffect fn add(): effects s.post;\nread fn all(): M[] reads s;\nclassify K of M { One; Two; }\ndecorator d for state;\nbind s to a.*;\nambient v: string;\n",
                &[
                    "model M <M> /** d */\nmodel M { a: int; override b; }",
                    "  field a <a> a: int;",
                    "  field b <b> override b;",
                    "model I <I> model I { [k: string]: int; }",
                    "scalar S <S> scalar S extends string;",
                    "union U <U> union U { A: M; B: { x: int; }; N; }",
                    "  arm A <A> A: M;",
                    "  arm B <B> B: { x: int; };",
                    "    field x <x> x: int;",
                    "  arm N <N> N;",
                    "state s <s> state s: list<M>;",
                    "op f <f> fn f();",
                    "exception E <E> exception E;",
                    "effect add <add> effect fn add(): effects s.post;",
                    "read all <all> read fn all(): M[] reads s;",
                    "classify K <K> classify K of M { One; Two; }",
                    "  case One <One> One;",
                    "  case Two <Two> Two;",
                    "decorator d <d> decorator d for state;",
                    "bind s <s> bind s to a.*;",
                ],
            );
        });
    t.case("名前空間のブロックは、中の宣言と、中のブロックを、書いた順に持つ", || {
            assert_outline(
                "fn top();\n/** n */\nnamespace a.b {\n  fn f();\n  namespace c { fn g(); }\n  fn h();\n}\nnamespace a.b { }\nfn last();\n",
                &[
                    "op top <top> fn top();",
                    "namespace a.b <a.b> /** n */\nnamespace a.b {\n  fn f();\n  namespace c { fn g(); }\n  fn h();\n}",
                    "  op f <f> fn f();",
                    "  namespace c <c> namespace c { fn g(); }",
                    "    op g <g> fn g();",
                    "  op h <h> fn h();",
                    "namespace a.b <a.b> namespace a.b { }",
                    "op last <last> fn last();",
                ],
            );
        });
    t.case(
        "ブロックの `}` に続けて書いた宣言は、ブロックの外",
        || {
            assert_outline(
                "namespace a { }fn g();\n",
                &["namespace a <a> namespace a { }", "op g <g> fn g();"],
            );
        },
    );
    t.case(
        "頭に誤りのある名前空間のブロックと、その中の宣言は、ない",
        || {
            assert_outline("namespace { fn f(); }\nfn g();\n", &["op g <g> fn g();"]);
        },
    );
}

pub(super) fn analyzer_req110(t: &mut Suite) {
    const DECLS: &str = "model M { id: string; }\nstate rows: list<M>;\nstate cur: M?;\nambient now: string;\nunion U { A: \"a\"; B: M; }\nexception E;\nclassify K of M { One; Two; }\nread fn all(): M[] reads rows;\neffect fn add(m: M): effects rows.post;\nfn g(m: M): M;\n";
    t.case(
            "呼び出しの op、read、効果、直に呼ぶ状態、値の位置の state、ambient、union のアーム、`by` の分類、`throw` の例外。値の `match` のアームの中の名前も、一つずつ",
            || {
                let source = format!("{DECLS}fn f(m: M) {{\n  g(m);\n  all();\n  add(m);\n  rows.post(m);\n  val a = [cur, now, U.A];\n  match (m by K) {{ One => g(m); else => throw E; }};\n  val r = match (cur by nullable) {{ None => g(m); Some => cur; }};\n}}\n");
                assert_eq!(
                    body_references(&[(PATH, &source)], &[], 12),
                    [
                        "12:3 g -> g@10:4",
                        "13:3 all -> all@8:9",
                        "14:3 add -> add@9:11",
                        "15:3 rows -> rows@2:7",
                        "16:12 cur -> cur@3:7",
                        "16:17 now -> now@4:9",
                        "16:22 U -> U@5:7",
                        "17:15 K -> K@7:10",
                        "17:27 g -> g@10:4",
                        "17:47 E -> E@6:11",
                        "18:18 cur -> cur@3:7",
                        "18:45 g -> g@10:4",
                        "18:59 cur -> cur@3:7",
                    ]
                );
            },
        );
    t.case(
            "見えている名前と、宣言を指さない名前、値にならない宣言、リテラルでないアーム、`by list`、受けた例外の `throw` は、参照にならない",
            || {
                let source = format!("{DECLS}fn f(rows: M, g: M, xs: M[]) {{\n  rows.post(rows);\n  g(g);\n  val now = rows;\n  nope(now);\n  M(g);\n  val b = [U.B, U.C, K];\n  match (xs by list) {{ Empty => add(g); else => throw Nope; }};\n  match (g by Nope) {{ One => add(g); else => add(g); }};\n  try {{ add(g); }} catch (e) {{ throw e; }}\n}}\n");
                assert_eq!(
                    body_references(&[(PATH, &source)], &[], 12),
                    [
                        "18:33 add -> add@9:11",
                        "19:30 add -> add@9:11",
                        "19:46 add -> add@9:11",
                        "20:9 add -> add@9:11",
                    ]
                );
            },
        );
    t.case(
            "修飾した名前は、宣言の部分まで。指す宣言は、その名前空間のもの",
            || {
                let source = "namespace a {\n  model M { id: string; }\n  state rows: list<M>;\n  state cur: M;\n  fn g(m: M): void;\n  fn f(m: M) {\n    a.rows.post(m);\n    a.g(a.cur);\n    val i = a.cur.id;\n  }\n}\n";
                assert_eq!(
                    body_references(&[(PATH, source)], &[], 7),
                    [
                        "7:5 a.rows -> a.rows@3:9",
                        "8:5 a.g -> a.g@5:6",
                        "8:9 a.cur -> a.cur@4:9",
                        "9:13 a.cur -> a.cur@4:9",
                    ]
                );
            },
        );
    t.case(
            "木に書いた名前の参照の後ろに、宣言の順、本体の中では、書いた順。例外と `decorator fn` の本体、語彙のファイルの本体も",
            || {
                let got = body_references(
                    &[(
                        PATH,
                        "fn g(): void;\nfn f(m: M) {\n  val x: M = h(m, m);\n}\nmodel M { }\nfn h(a: M, b: M): M;\nfn g2(): M;\nexception E: M { g(); return { }; }\ndecorator fn d(next: fn) { g(); next(); }\n",
                    )],
                    &[(HTTP, "namespace http { fn top(): void { g(); } }\n")],
                    1,
                );
                assert_eq!(
                    got,
                    [
                        "2:9 M -> M@5:7",
                        "3:10 M -> M@5:7",
                        "6:9 M -> M@5:7",
                        "6:15 M -> M@5:7",
                        "6:19 M -> M@5:7",
                        "7:10 M -> M@5:7",
                        "8:14 M -> M@5:7",
                        "3:14 h -> h@6:4",
                        "8:18 g -> g@1:4",
                        "9:28 g -> g@1:4",
                        "hozo:1:35 g -> g@1:4",
                    ]
                );
            },
        );
}

pub(super) fn analyzer_req111(t: &mut Suite) {
    t.case(
            "引数、`val`、`for` の変数、`catch` の名前: 値の位置、値を入れる文と集める文の左、`throw`。指す先は、宣言した字句",
            || {
                let source = "model M { id: string; }\nexception E;\nclassify R of any exception { Gone: any exception as E; Rest: any exception as else; }\nfn g(m: M): M;\nfn f(m: M, xs: M[]) {\n  val a, b: M?;\n  val all: list<M>;\n  a = m;\n  for (val x of xs) { all collect g(x); }\n  val i = m.id;\n  try { g(b ?? m); } catch (e) {\n    match (e by R) { Gone => g(m); else => throw e; };\n  }\n}\n";
                assert_eq!(
                    local_references(source),
                    [
                        "8:3 a -> a@6:7",
                        "8:7 m -> m@5:6",
                        "9:17 xs -> xs@5:12",
                        "9:23 all -> all@7:7",
                        "9:37 x -> x@9:12",
                        "10:11 m -> m@5:6",
                        "11:11 b -> b@6:10",
                        "11:16 m -> m@5:6",
                        "12:12 e -> e@11:29",
                        "12:32 m -> m@5:6",
                        "12:50 e -> e@11:29",
                    ]
                );
            },
        );
    t.case(
            "同じ名前を、内側で宣言し直すことは、ない: 見えなくなった名前と、包む相手を受ける引数は、参照にならない。呼び出しの名前は、なる",
            || {
                let source = "model M { id: string; }\nfn g(m: M): M;\nfn f(m: M, xs: M[]) {\n  for (val x of xs) { g(x); }\n  g(x);\n  m(m);\n}\ndecorator fn d(next: fn, n: int) { val k = n; next(); }\nexception E(m: M): M { return m; }\n";
                assert_eq!(
                    local_references(source),
                    [
                        "4:17 xs -> xs@3:12",
                        "4:25 x -> x@4:12",
                        "6:3 m -> m@3:6",
                        "6:5 m -> m@3:6",
                        "8:44 n -> n@8:26",
                        "9:31 m -> m@9:13",
                    ]
                );
            },
        );
}
