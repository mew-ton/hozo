//! `Requirement.ANALYZER_REQ107` のケース。

use super::*;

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
            "呼び出しの層は、前から順に辿る。本体のない層の例外は、差し替えられない `decorator` の発生源",
            || {
                const CALLS: &str = "namespace app {\n  exception Shut;\n  exception Late;\n  exception Bad;\n  state door: nullable<string>;\n  classify Door of door { Opened; Closed; }\n  @entry decorator fn route();\n  decorator fn timed(): throws Late;\n  decorator fn guarded(next: fn) {\n    match (by Door) {\n      Opened => next();\n      Closed => throw Shut;\n    }\n  }\n  decorator fn again(next: fn) { @again check(); next(); }\n  fn check(): throws Bad;\n  @route export fn run() { @guarded @timed check(); }\n  @route export fn twice() { @again check(); }\n}\n";
                assert_eq!(
                    lines(CALLS, "app.run", &["app"]),
                    [
                        "app.Bad leaf app.check made [leaf app.check throws app.Bad]",
                        "app.Late decorator app.run@app.timed human",
                        "app.Shut arm app.run@app.guarded.Closed made [classify app.Door is Closed]",
                    ]
                );
                assert_eq!(whys(CALLS, "app.run")[1], "呼び出しに付けたデコレータは、差し替えられない");
                assert_eq!(lines(CALLS, "app.twice", &["app"]), ["app.Bad leaf app.check made [leaf app.check throws app.Bad]"]);
            },
        );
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
