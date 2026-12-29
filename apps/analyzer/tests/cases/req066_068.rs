//! `Requirement.ANALYZER_REQ66` から `Requirement.ANALYZER_REQ68` までのケース。

use super::*;

pub(super) fn analyzer_req66(t: &mut Suite) {
    const DECLS: &str = "  model M { id: string; n: int?; sub: Sub; opt: Sub?; tag: \"t\"; ids: Id[]; }\n  model Sub { v: int; deep: Sub?; }\n  model N { id: string; }\n  scalar Id extends string;\n  ambient scalar Tok;\n  ambient who: Tok;\n  union Color { Red: \"red\"; Blue: \"blue\"; }\n  union Shape { One: M; Two: N; }\n  classify K of M { A; B; C; }\n  classify Opt of M? { Has: M? as M; Not: M? as none; }\n  state rows: list<M>;\n  state cur: nullable<M>;\n  state alt: nullable<M>;\n  state one: single<M>;\n  fn same(m: M): M;\n  fn maybe(m: M): M?;\n  fn many(): M[];\n  fn nothing(m: M): void;\n  exception Gone(id: string, n: int);\n  exception Lost(id: string, n: float);\n  fn gone(): never throws Gone;\n  read fn first(): M? reads rows;\n  effect fn drop(m: M): effects rows.delete;";
    t.case(
            "集める文の式から型を決めた `val` は、後ろの集める文の式の型が、その型と等しくなければ、その文から後ろで、型を持たない。等しければ、持ったまま。型を書いた `val` は、書いた型",
            || {
                assert_eq!(typed_run(DECLS, "m: M, ms: M[]", "    val xs;\n    val ys;\n    val zs: M[];\n    for (val each of ms) {\n      xs collect same(each);\n      val mid = xs;\n      xs collect maybe(each);\n      val late = xs;\n      xs collect same(each);\n      ys collect same(each);\n      ys collect each;\n      zs collect maybe(each);\n    }\n    val after = xs;\n    val kept = ys;\n    val typed = zs;\n    xs = ms;\n    val again = xs;"), ["val xs", "val ys: a.M[]", "val zs: a.M[]", "for each: a.M", "val mid: a.M[]", "val late", "val after", "val kept: a.M[]", "val typed: a.M[]", "val again"]);
            },
        );
    t.case(
            "状態の分類の、対象の外の型は、state の値の型: 中が省略できる並びの state は、中の型の並び",
            || {
                assert_eq!(typed_run("  model M { id: string; }\n  state opts: list<M?>;\n  classify L of opts { Full: opts as M[]; Rest; }\n  fn nothing(m: M): void;", "m: M", "    match (by L) { Full => nothing(m); else => nothing(m); };"), ["Full =>", "Rest =>"]);
            },
        );
    t.case(
        "集める文は、`val` でない名前の型を、決めない",
        || {
            let got = ir(&format!(
                "namespace a {{
{DECLS}
  decorator fn wrap(next: fn, e: any exception) {{
    e collect 1;
    val g = e;
    next();
  }}
}}
"
            ));
            let decorator = decorators(&got, "a")
                .into_iter()
                .find(|decl| decl.name == "a.wrap");
            let body = decorator
                .and_then(|decl| decl.body.clone())
                .expect("a body");
            assert_eq!(typings_in(&body.statements), ["val g"]);
        },
    );
    t.case(
            "`StateAtom` の型: 中の型が、省略できる型の並びの state は、その省略できる型の中の型の、並び",
            || {
                assert_eq!(typed_run(&format!("{DECLS}\n  state opts: list<M?>;\n  state nested: list<M[]>;"), "m: M", "    val a = opts;\n    val b = nested;\n    val c = cur;"), ["val a: a.M[]", "val b: a.M[][]", "val c: a.M?"]);
            },
        );
    t.case(
            "アームの中の型: 二つ以上のケースを受ける `else` のアームでは、`as` の型は、そろわない。名前で並べたアームと、一つのケースを受ける `else` のアームでは、そろう",
            || {
                assert_eq!(typed_run(&format!("{DECLS}\n  classify Three of M? {{ P: M? as M; Q: M? as M; R: M? as none; }}\n  classify Both of cur, alt {{ Two: cur as M, alt as M; OneOnly: cur as M; Zero; }}"), "m: M, o: M?", "    match (o by Three) { R => nothing(m); else => nothing(m); };\n    match (o by Three) { P, Q => nothing(m); R => nothing(m); };\n    match (o by Three) { P => nothing(m); R => nothing(m); else => nothing(m); };\n    match (by Both) { Zero => nothing(m); else => nothing(m); };\n    match (by Both) { Zero => nothing(m); Two => nothing(m); else => nothing(m); };"), ["R => (a.M? on a.Three[R])", "P,Q => (a.M? on a.Three[P,Q])", "P,Q => (a.M on a.Three[P,Q])", "R => (a.M? on a.Three[R])", "P => (a.M on a.Three[P])", "R => (a.M? on a.Three[R])", "Q => (a.M on a.Three[Q])", "Zero =>", "Two,OneOnly =>", "Zero =>", "Two => a.cur: a.M, a.alt: a.M", "OneOnly => a.cur: a.M"]);
            },
        );
    t.case(
            "`ValStmt.type`: 型を書いた `val` は、その型（指す先のない型は、代わり）。書かない `val` は、式の型。リテラルの値は、核の型",
            || {
                assert_eq!(
                    typed_run(DECLS, "m: M", "    val a: M? = none;\n    val b: list<M on K.A>;\n    val n: Nope = m;\n    val c = m;\n    val d = \"x\";\n    val e = 1;\n    val f = 1.5;\n    val g = true;\n    val h = 5s;\n    val i = Color.Red;"),
                    [
                        "val a: a.M?",
                        "val b: (a.M on a.K[A])[]",
                        format!("val n: {MISSING_TYPE}").as_str(),
                        "val c: a.M",
                        "val d: string",
                        "val e: int",
                        "val f: float",
                        "val g: boolean",
                        "val h: duration",
                        "val i: string",
                    ]
                );
            },
        );
    t.case(
            "入れる式: 式のない `val` は、その名前に、値を入れる文と、集める文の式のうち、型を持つ、最初のもの。集める文は、並びの型。どれも型を持たなければ、持たない",
            || {
                assert_eq!(
                    typed_run(DECLS, "m: M, k: M on K.A, ms: M[]", "    val a;\n    a = none;\n    a = k;\n    a = m;\n    val b;\n    val c;\n    val d;\n    for (val each of ms) {\n      b collect each;\n      c collect \"x\";\n      d collect none;\n    }\n    val e;\n    e = nothing(m);\n    val f, g;\n    g = m;\n    val h = none;\n    h = m;\n    val lit;\n    lit = 1;\n    val mixed = [m, \"x\"];"),
                    [
                        "val a: (a.M on a.K[A])",
                        "val b: a.M[]",
                        "val c: string[]",
                        "val d",
                        "for each: a.M",
                        "val e",
                        "val f",
                        "val g: a.M",
                        "val h: a.M",
                        "val lit: int",
                        "val mixed",
                    ]
                );
            },
        );
    t.case(
            "式の型: op の呼び出しは、`returns`（持たないものと、`never` は、持たない）。read の呼び出しは、`returns`。効果の呼び出し、組み込みの効果、指す先のない呼び出しは、持たない",
            || {
                assert_eq!(
                    typed_run(DECLS, "m: M", "    val a = same(m);\n    val b = maybe(m);\n    val c = many();\n    val d = nothing(m);\n    val e = gone();\n    val f = first();\n    val g = drop(m);\n    val h = rows.post(m);\n    val i = nope(m);"),
                    [
                        "val a: a.M",
                        "val b: a.M?",
                        "val c: a.M[]",
                        "val d",
                        "val e",
                        "val f: a.M?",
                        "val g",
                        "val h",
                        "val i",
                    ]
                );
            },
        );
    t.case(
            "値の型: 名前の値は、見えている名前の型から、要素を辿る。state と ambient は、その `type` から。リテラルの型の引数とフィールドは、リテラルの型のまま。`none`、レコード、見えていない名前は、持たない。並びは、その `type`",
            || {
                assert_eq!(
                    typed_run(DECLS, "m: M, o: M?, k: M on K.A, lit: \"x\", u: unknown", "    val a = m.id;\n    val b = m.n;\n    val c = o.id;\n    val d = m.opt.v;\n    val e = o.opt.deep.v;\n    val f = k;\n    val g = k.id;\n    val h = m.tag;\n    val i = m.ids;\n    val j = lit;\n    val l = u;\n    val p = cur;\n    val q = cur.id;\n    val r = one.sub.v;\n    val s = rows;\n    val t = who;\n    val v = none;\n    val w = { id: \"x\" };\n    val x = [m, m];\n    val y = nope;\n    val z = nope.id;"),
                    [
                        "val a: string",
                        "val b: int?",
                        "val c: string?",
                        "val d: int?",
                        "val e: int?",
                        "val f: (a.M on a.K[A])",
                        "val g: string",
                        "val h: \"t\"",
                        "val i: a.Id[]",
                        "val j: \"x\"",
                        "val l: unknown",
                        "val p: a.M?",
                        "val q: string?",
                        "val r: int",
                        "val s: a.M[]",
                        "val t: a.Tok",
                        "val v",
                        "val w",
                        "val x: a.M[]",
                        "val y",
                        "val z",
                    ]
                );
            },
        );
    t.case(
            "要素を辿れない型: model にないフィールド、model でない型（核の型、scalar、並び、union、`unknown`、ambient の型）、型を持たない名前。同じ名前の model は、先頭の宣言",
            || {
                assert_eq!(
                    typed_run(&format!("{DECLS}\n  model Twice {{ first: int; }}\n  model Twice {{ second: int; }}"), "m: M, ms: M[], id: Id, s: Shape, u: unknown, w: Twice", "    val a = m.nope;\n    val b = m.id.len;\n    val c = id.len;\n    val d = ms.id;\n    val e = s.id;\n    val f = u.id;\n    val g = who.id;\n    val h;\n    val i = h.id;\n    val j = w.first;\n    val l = w.second;\n    val p = m.sub.deep.nope;"),
                    [
                        "val a", "val b", "val c", "val d", "val e", "val f", "val g", "val h", "val i",
                        "val j: int", "val l", "val p",
                    ]
                );
            },
        );
    t.case(
            "名前の型: `val` の名前は、型を決めた文より、後ろから。`for` の変数は、`varType`。`catch` の名前は、持たない。後ろに書いた、同じ名前が、先",
            || {
                assert_eq!(
                    typed_run(DECLS, "m: M, ms: M[]", "    val a;\n    val b = a;\n    a = m;\n    val c = a;\n    for (val each of ms) {\n      val d = each;\n      val m = each.id;\n      val e = m;\n    }\n    val f = m;\n    try {\n      nothing(m);\n    } catch (err) {\n      val g = err;\n    }"),
                    [
                        "val a: a.M",
                        "val b",
                        "val c: a.M",
                        "for each: a.M",
                        "val d: a.M",
                        "val m: string",
                        "val e: string",
                        "val f: a.M",
                        "val g",
                    ]
                );
            },
        );
    t.case(
            "`ForStmt.varType`: `of` の値の型が `ArrayType` なら、中の型。ほか（省略できる並び、絞り込んだ並び、並びでない型、型を持たない値）は、代わり。並びのリテラルは、その `type`",
            || {
                assert_eq!(
                    typed_run(&format!("{DECLS}\n  classify Size of M[] {{ Few; Lots; }}"), "m: M, ms: M[], ks: list<M on K.A>, os: M[]?, few: M[] on Size.Few", "    for (val a of ms) { nothing(a); }\n    for (val b of ks) { nothing(b); }\n    for (val c of rows) { nothing(c); }\n    for (val d of m.ids) { nothing(m); }\n    for (val e of os) { nothing(e); }\n    for (val f of few) { nothing(f); }\n    for (val g of m) { nothing(g); }\n    for (val h of nope) { nothing(h); }\n    for (val i of [m]) { nothing(i); }"),
                    [
                        "for a: a.M",
                        "for b: (a.M on a.K[A])",
                        "for c: a.M",
                        "for d: a.Id",
                        format!("for e: {MISSING_TYPE}").as_str(),
                        format!("for f: {MISSING_TYPE}").as_str(),
                        format!("for g: {MISSING_TYPE}").as_str(),
                        format!("for h: {MISSING_TYPE}").as_str(),
                        "for i: a.M",
                    ]
                );
            },
        );
    t.case(
            "受けた例外の値の型: アームの受ける例外の、どれもが持つ、同じ型の引数。型がそろわない引数、ない引数、残りのケースを含むアーム、`by` のない `catch` は、持たない",
            || {
                assert_eq!(
                    typed_run(&format!("{DECLS}\n  exception Deep(id: string, m: M);\n  classify Failure of any exception {{ Soft: any exception as Gone | Lost; One: any exception as Deep; Hard: any exception as else; }}"), "m: M", "    try {\n      nothing(m);\n    } catch (err by Failure) {\n      Soft => { val a = err.id; val b = err.n; val c = err.m; };\n      One => { val d = err.m.sub.v; val e = err.n; };\n      Hard => { val f = err.id; };\n    }\n    try {\n      nothing(m);\n    } catch (err by Failure) {\n      Soft, One => { val g = err.id; val h = err.m; };\n      else => { val i = err.id; };\n    }\n    try {\n      nothing(m);\n    } catch (err by Failure) {\n      One, Hard => { val j = err.id; };\n      Soft => { val l = err.id; };\n    }\n    try {\n      nothing(m);\n    } catch (err) {\n      val p = err.id;\n      match (err by Failure) { One => { val q = err.id; }; else => { val r = err.id; }; };\n    }"),
                    [
                        "Soft =>", "val a: string", "val b", "val c",
                        "One =>", "val d: int", "val e",
                        "Hard =>", "val f",
                        "Soft,One =>", "val g: string", "val h",
                        "Hard =>", "val i",
                        "One,Hard =>", "val j",
                        "Soft =>", "val l: string",
                        "val p",
                        "One =>", "val q: string",
                        "Soft,Hard =>", "val r",
                    ]
                );
            },
        );
    t.case(
            "`??` の型: 左の型（絞り込みの中も）が、省略できる型 `T?` なら、右が `none` か、省略できる型のとき `T?`、ほかは `T`。左が、省略できる型でなければ、代わり",
            || {
                assert_eq!(
                    typed_run(DECLS, "m: M, o: M?, p: M?, h: M? on Opt.Has, ko: nullable<M on K.A>", "    val a = m.n ?? 0;\n    val b = o ?? m;\n    val c = o ?? p;\n    val d = o ?? none;\n    val e = o ?? h;\n    val f = h ?? m;\n    val g = ko ?? m;\n    val i = o ?? p ?? m;\n    val j = o ?? nope;\n    val l = o ?? { id: \"x\" };\n    val q = m ?? o;\n    val r = nope ?? m;\n    val s = m.id ?? \"x\";\n    nothing(o ?? m);\n    val t = [o ?? m];\n    val u = { m: o ?? p };\n    val v = cur ?? alt ?? none;"),
                    [
                        "val a: int", "?? int",
                        "val b: a.M", "?? a.M",
                        "val c: a.M?", "?? a.M?",
                        "val d: a.M?", "?? a.M?",
                        "val e: a.M?", "?? a.M?",
                        "val f: a.M", "?? a.M",
                        "val g: (a.M on a.K[A])", "?? (a.M on a.K[A])",
                        "val i: a.M", "?? a.M", "?? a.M",
                        "val j: a.M", "?? a.M",
                        "val l: a.M", "?? a.M",
                        format!("val q: {MISSING_TYPE}").as_str(), format!("?? {MISSING_TYPE}").as_str(),
                        format!("val r: {MISSING_TYPE}").as_str(), format!("?? {MISSING_TYPE}").as_str(),
                        format!("val s: {MISSING_TYPE}").as_str(), format!("?? {MISSING_TYPE}").as_str(),
                        "?? a.M",
                        "val t: a.M[]", "?? a.M",
                        "val u", "?? a.M?",
                        "val v: a.M?", "?? a.M?", "?? a.M?",
                    ]
                );
            },
        );
    t.case(
            "アームの中の型: `nullable` の `Some` だけのアームは、省略できる型（絞り込みの中も）の、中の型。`None` のアーム、`list` のアーム、省略できない型の対象は、持たない",
            || {
                assert_eq!(
                    typed_run(DECLS, "m: M, o: M?, h: M? on Opt.Has, ms: M[]", "    match (o by nullable) { Some => nothing(m); None => nothing(m); };\n    match (h by nullable) { Some => nothing(m); None => nothing(m); };\n    match (cur by nullable) { Some => nothing(m); None => nothing(m); };\n    match (m.opt by nullable) { Some => nothing(m); None => nothing(m); };\n    match (o by nullable) { Some, None => nothing(m); };\n    match (ms by list) { Empty => nothing(m); HasItems => nothing(m); };\n    match (m by nullable) { Some => nothing(m); None => nothing(m); };\n    match (nope by nullable) { Some => nothing(m); None => nothing(m); };\n    match (o ?? none by nullable) { Some => nothing(m); None => nothing(m); };"),
                    [
                        "Some => a.M", "None =>",
                        "Some => a.M", "None =>",
                        "Some => a.M", "None =>",
                        "Some => a.Sub", "None =>",
                        "Some,None =>",
                        "Empty =>", "HasItems =>",
                        "Some =>", "None =>",
                        "Some =>", "None =>",
                        "?? a.M?", "Some => a.M", "None =>",
                    ]
                );
            },
        );
    t.case(
            "アームの中の型: 値か op を対象にした classify は、`cases` がアームのケースの `CaseType`。`of` は、ケースの `as` の型がそろえば、その型（対象の型が、その部分集合なら、対象の型）。そろわなければ、対象の型。`as` の型が `CaseType` なら、その型。ケースのないアームと、型を持たない対象は、持たない",
            || {
                assert_eq!(
                    typed_run(&format!("{DECLS}\n  classify V of Shape {{ IsM: Shape as M; IsN: Shape as N; }}\n  classify W of Shape {{ IsM: Shape as M; Rest: Shape as else; }}\n  classify Q of M {{ Hot: M as M on K.A; Cold; }}\n  classify S of string {{ P: string as string; R; }}\n  classify F of maybe {{ Hit: maybe as M; Miss: maybe as else; }}"), "m: M, k: M on K.A, o: M? on Opt.Has, p: M?, s: Shape, id: Id", "    match (m by K) { A => nothing(m); B, C => nothing(m); };\n    match (m by K) { A => nothing(m); else => nothing(m); };\n    match (m by K) { A, B, C => nothing(m); };\n    match (k by K) { A => nothing(m); else => nothing(m); };\n    match (p by Opt) { Has => nothing(m); Not => nothing(m); };\n    match (o by Opt) { Has => nothing(m); Not => nothing(m); };\n    match (p by Opt) { Has, Not => nothing(m); };\n    match (s by V) { IsM => nothing(m); IsN => nothing(m); };\n    match (s by W) { IsM => nothing(m); Rest => nothing(m); };\n    match (m by Q) { Hot => nothing(m); Cold => nothing(m); };\n    match (k by Q) { Hot => nothing(m); Cold => nothing(m); };\n    match (id by S) { P => nothing(m); R => nothing(m); };\n    val w = maybe(m);\n    match (w by F) { Hit => nothing(m); Miss => nothing(m); };\n    match (nope by K) { A => nothing(m); else => nothing(m); };\n    match (m by Nope) { A => nothing(m); else => nothing(m); };\n    match (m by K) { A => nothing(m); B, C => nothing(m); else => nothing(m); };\n    match (s by V) { IsM, IsN => nothing(m); };\n    match (5s by K) { A => nothing(m); else => nothing(m); };\n    match (\"x\" by K) { A => nothing(m); else => nothing(m); };"),
                    [
                        "A => (a.M on a.K[A])", "B,C => (a.M on a.K[B,C])",
                        "A => (a.M on a.K[A])", "B,C => (a.M on a.K[B,C])",
                        "A,B,C => (a.M on a.K[A,B,C])",
                        "A =>", "B,C => (a.M on a.K[B,C])",
                        "Has => (a.M on a.Opt[Has])", "Not => (a.M? on a.Opt[Not])",
                        "Has => (a.M on a.Opt[Has])", "Not => (a.M? on a.Opt[Not])",
                        "Has,Not => (a.M? on a.Opt[Has,Not])",
                        "IsM => (a.M on a.V[IsM])", "IsN => (a.N on a.V[IsN])",
                        "IsM => (a.M on a.W[IsM])", "Rest => (a.N on a.W[Rest])",
                        "Hot => (a.M on a.K[A])", "Cold => (a.M on a.Q[Cold])",
                        "Hot =>", "Cold => (a.M on a.Q[Cold])",
                        "P => (a.Id on a.S[P])", "R => (a.Id on a.S[R])",
                        "val w: a.M?",
                        "Hit => (a.M on a.F[Hit])", "Miss => (a.M? on a.F[Miss])",
                        "A =>", "B,C =>",
                        "A =>", " =>",
                        "A => (a.M on a.K[A])", "B,C => (a.M on a.K[B,C])", " =>",
                        "IsM,IsN => (a.Shape on a.V[IsM,IsN])",
                        "A => (duration on a.K[A])", "B,C => (duration on a.K[B,C])",
                        "A => (\"x\" on a.K[A])", "B,C => (\"x\" on a.K[B,C])",
                    ]
                );
            },
        );
    t.case(
            "アームの中の型: 状態の分類は、state ごとに、アームのどのケースも持つ、同じ `as` の型。state の型が、その部分集合なら、持たない。値を対象にした、状態の分類は、持たない",
            || {
                assert_eq!(
                    typed_run(&format!("{DECLS}\n  classify Both of cur, alt {{ Two: cur as M, alt as M; OneOnly: cur as M; Zero; }}\n  classify Kept of one {{ Same: one as M; Other; }}\n  classify Wide of one {{ Any: one as M?; Other; }}"), "m: M", "    match (by Both) { Two => nothing(m); OneOnly => nothing(m); Zero => nothing(m); };\n    match (by Both) { Two, OneOnly => nothing(m); Zero => nothing(m); };\n    match (by Both) { Two => nothing(m); else => nothing(m); };\n    match (by Kept) { Same => nothing(m); Other => nothing(m); };\n    match (by Wide) { Any => nothing(m); Other => nothing(m); };\n    match (cur by Both) { Two => nothing(m); else => nothing(m); };"),
                    [
                        "Two => a.cur: a.M, a.alt: a.M", "OneOnly => a.cur: a.M", "Zero =>",
                        "Two,OneOnly => a.cur: a.M", "Zero =>",
                        "Two => a.cur: a.M, a.alt: a.M", "OneOnly,Zero =>",
                        "Same =>", "Other =>",
                        "Any =>", "Other =>",
                        "Two =>", "OneOnly,Zero =>",
                    ]
                );
            },
        );
    t.case(
            "アームの本体の中の、対象と同じ値と、それより長い値の型は、アームの中の型から。内側のアームが、また絞り込めば、内側の型。別の対象の絞り込みは、残る",
            || {
                assert_eq!(
                    typed_run(DECLS, "m: M, o: M?", "    match (m by K) {\n      A => {\n        val a = m;\n        val b = m.sub;\n        match (m by K) { A => nothing(m); B => { val c = m; }; };\n        val d = m;\n      };\n      else => { val e = m; };\n    };\n    val f = m;\n    match (m.opt by nullable) {\n      Some => {\n        val g = m.opt;\n        val h = m.opt.v;\n        val i = m;\n        match (m by K) { A => { val j = m.opt; val l = m; }; else => nothing(m); };\n      };\n      None => { val p = m.opt; };\n    };\n    match (o by nullable) { Some => { val q = o.id; val r = o ?? m; }; None => nothing(m); };\n    match (by nullable) { Some => nothing(m); None => nothing(m); };\n    match (cur by nullable) { Some => { val s = cur; val t = cur.id; val u = alt; }; None => nothing(m); };\n    match (who by K) { A => { val v = who; }; else => nothing(m); };"),
                    [
                        "A => (a.M on a.K[A])",
                        "val a: (a.M on a.K[A])",
                        "val b: a.Sub",
                        "A =>",
                        "B => (a.M on a.K[B])",
                        "val c: (a.M on a.K[B])",
                        "val d: (a.M on a.K[A])",
                        "B,C => (a.M on a.K[B,C])",
                        "val e: (a.M on a.K[B,C])",
                        "val f: a.M",
                        "Some => a.Sub",
                        "val g: a.Sub",
                        "val h: int",
                        "val i: a.M",
                        "A => (a.M on a.K[A])",
                        "val j: a.Sub",
                        "val l: (a.M on a.K[A])",
                        "B,C => (a.M on a.K[B,C])",
                        "None =>",
                        "val p: a.Sub?",
                        "Some => a.M",
                        "val q: string",
                        format!("val r: {MISSING_TYPE}").as_str(),
                        format!("?? {MISSING_TYPE}").as_str(),
                        "None =>",
                        "Some =>", "None =>",
                        "Some => a.M",
                        "val s: a.M",
                        "val t: string",
                        "val u: a.M?",
                        "None =>",
                        "A => (a.Tok on a.K[A])",
                        "val v: (a.Tok on a.K[A])",
                        "B,C => (a.Tok on a.K[B,C])",
                    ]
                );
            },
        );
    t.case(
            "状態の分類のアームの中では、その state の値の型が、アームの中の型（内側の、同じ分類のアームの、対象の外の型も）。アームの中で宣言した `val` と `for` の変数は、同じ名前で始まる、外の対象の絞り込みを、隠す",
            || {
                assert_eq!(
                    typed_run(&format!("{DECLS}\n  classify Cur of cur {{ Has: cur as M; Not; }}"), "m: M, o: M?, ms: M[]", "    match (by Cur) { Has => { val a = cur; val b = cur.id; match (by Cur) { Has => nothing(m); Not => nothing(m); }; }; Not => { val c = cur; }; };\n    match (o by nullable) {\n      Some => {\n        val d = o;\n        val o = m.n;\n        val e = o;\n        for (val each of ms) { val f = o; }\n      };\n      None => nothing(m);\n    };\n    match (m.opt by nullable) {\n      Some => {\n        for (val m of ms) { val g = m.opt; }\n        val h = m.opt;\n      };\n      None => nothing(m);\n    };"),
                    [
                        "Has => a.cur: a.M",
                        "val a: a.M",
                        "val b: string",
                        "Has =>",
                        "Not =>",
                        "Not =>",
                        "val c: a.M?",
                        "Some => a.M",
                        "val d: a.M",
                        "val o: int?",
                        "val e: int?",
                        "for each: a.M",
                        "val f: int?",
                        "None =>",
                        "Some => a.Sub",
                        "for m: a.M",
                        "val g: a.Sub?",
                        "val h: a.Sub",
                        "None =>",
                    ]
                );
            },
        );
    t.case(
            "型を書かない `val` の名前の型は、型を決めた文より、後ろに書いた値から（中のブロックと、ほかのアームの値も）。前の値は、持たない。`catch` の名前も、外の対象の絞り込みを、隠す。環境の値の `path` も、辿る",
            || {
                assert_eq!(
                    typed_run(&format!("{DECLS}\n  ambient me: M;"), "m: M, ms: M[]", "    val a;\n    val z = a;\n    match (m by K) {\n      A => { a = m; val y = a; };\n      else => { val b = a; };\n    };\n    for (val each of ms) { val c = a; }\n    match (m.opt by nullable) {\n      Some => {\n        try {\n          nothing(m);\n        } catch (m) {\n          val k = m.opt;\n        }\n        val l = m.opt;\n      };\n      None => nothing(m);\n    };\n    val x = me.sub;\n    match (me.opt by nullable) { Some => { val w = me.opt.v; }; None => { val v = me.opt; }; };"),
                    [
                        "val a: (a.M on a.K[A])",
                        "val z",
                        "A => (a.M on a.K[A])",
                        "val y: (a.M on a.K[A])",
                        "B,C => (a.M on a.K[B,C])",
                        "val b: (a.M on a.K[A])",
                        "for each: a.M",
                        "val c: (a.M on a.K[A])",
                        "Some => a.Sub",
                        "val k",
                        "val l: a.Sub",
                        "None =>",
                        "val x: a.Sub",
                        "Some => a.Sub",
                        "val w: int",
                        "None =>",
                        "val v: a.Sub?",
                    ]
                );
            },
        );
    t.case(
            "例外と `decorator fn` の本体: 例外の引数は、その `type`。`decorator fn` の引数は、型が一つの `TypeParam` なら、その型（省略できる引数は、省略できる型）。残りの引数と、ほかの引数は、持たない（値を入れる文があっても）",
            || {
                let got = ir(&format!("namespace a {{\n{DECLS}\n  exception Ex(m: M, o: M?): M {{\n    val a = m;\n    val b = o ?? m;\n    return b;\n  }}\n  decorator fn wrap(next: fn, m: M, o: M?, both: int | float, e: any exception, ...rest: M) {{\n    val c = m;\n    val d = o;\n    val f = both;\n    val g = e;\n    val h = rest;\n    val i = next;\n    both = m;\n    val j = both;\n    next();\n  }}\n}}\n"));
                let exception = exceptions(&got, "a").into_iter().find(|decl| decl.name == "a.Ex");
                let body = exception.and_then(|decl| decl.body.clone()).expect("a body");
                assert_eq!(typings_in(&body.statements), ["val a: a.M", "val b: a.M", "?? a.M"]);
                let decorator = decorators(&got, "a").into_iter().find(|decl| decl.name == "a.wrap");
                let body = decorator.and_then(|decl| decl.body.clone()).expect("a body");
                assert_eq!(
                    typings_in(&body.statements),
                    ["val c: a.M", "val d: a.M?", "val f", "val g", "val h", "val i", "val j"]
                );
            },
        );
}

pub(super) fn analyzer_req67(t: &mut Suite) {
    const DECLS: &str = "  model M { id: string; }\n  model N { id: string; n: int; }\n  model P { id: int; }\n  model Box { s: Shape; so: Shape?; ss: Shape[]; c: Color; t: Txt; inner: M; }\n  scalar Id extends string;\n  union Shape { One: M; Two: N; }\n  union MP { One: M; Two: P; }\n  union Color { Red: \"red\"; Blue: \"blue\"; }\n  union Txt { Short: Id; Long: string; Num: int; }\n  union Deep { One: Box; Two: M; }\n  union Wide { Any: Shape; Other: P; }\n  model Q { id: string; opt: int?; }\n  union MQ { One: M; Two: Q; }\n  union Solo { Only: M; }\n  union Ids { Many: Shape[]; One: M; }\n  union Num { I: int; F: float; }\n  model Hold { ids: Ids; }\n  union HU { A: Hold; B: P; }\n  union Maybe { Has: M?; Not: P; }\n  classify Opt of M? { Present: M? as M; Absent: M? as none; }\n  classify K of M { A; B; }\n  state rows: list<Shape>;\n  state cur: nullable<Shape>;\n  exception Gone(s: Shape, ms: M[]);\n  fn take(s: Shape, so: Shape?, ss: Shape[]): void;\n  fn same(m: M): M;\n  fn nothing(m: M): void;\n  read fn find(s: Shape): M? reads rows;\n  effect fn put(s: Shape): effects rows.post;";
    t.case(
            "アームの型が union なら、等しい型の値だけが、入る: 絞り込んだ型は、絞り込む前の型で比べ、省略できるアームの型は、中の型とも比べる。部分集合の型の値は、入らない",
            || {
                assert_eq!(placed_run(&format!("{DECLS}
  classify KS of Shape {{ X; Y; }}
  union WideO {{ Any: Shape?; Other: P; }}"), "s: Shape, sk: Shape on KS.X, so: Shape?, m: M", "void", "    val a: Wide = sk;\n    val b: WideO = s;\n    val c: WideO = so;\n    val d: WideO = m;\n    val e: Wide = so;\n    val f: Wide = m;"), ["val a -> a.Wide.Any", "val b -> a.WideO.Any", "val c -> a.WideO.Any"]);
            },
        );
    t.case(
            "入るアーム: 受ける側の型（省略できる型なら、中の型）が、アームを持つ union で、値か式の型が、ちょうど一つのアームの型の部分集合なら、そのアーム。どのアームにも入らない値、二つのアームに入る値、型を持たない値、代わりを含む型の値、union の中の union のアームの型の値、`none`、union でない位置は、持たない",
            || {
                assert_eq!(
                    placed_run(DECLS, "m: M, n: N, k: M on K.A, mo: M?, ms: M[], id: Id, s: Shape, x: Nope", "Shape", "    val a: Shape = m;\n    val b: Shape? = n;\n    val c: Shape? = mo;\n    val d: Shape[] = ms;\n    val e: Shape = k;\n    val f: Shape = s;\n    val g: Shape = same(m);\n    val h: Shape? = none;\n    val t1: Txt = \"x\";\n    val t2: Txt = 1;\n    val t3: Txt = id;\n    val c1: Color = \"red\";\n    val c2: Color = Color.Blue;\n    val c3: Color = \"green\";\n    val u: Shape = nope;\n    val v: Shape = nope(m);\n    val w: M = m;\n    val x: Nope = m;\n    val w3: Wide = m;\n    val w4: Wide = s;\n    val s1: Solo = nope;\n    val s2: Solo = nope(m);\n    val s3: Maybe? = none;\n    val s4: Solo = m;\n    val n1: Num = 1;\n    val n2: Num = 1.5;\n    val k1: Solo = x;\n    val k2: Shape = mo ?? m;\n    return m;"),
                    [
                        "val a -> a.Shape.One",
                        "val b -> a.Shape.Two",
                        "val e -> a.Shape.One",
                        "val g -> a.Shape.One",
                        "val t1 -> a.Txt.Long",
                        "val t2 -> a.Txt.Num",
                        "val c1 -> a.Color.Red",
                        "val c2 -> a.Color.Blue",
                        "val w4 -> a.Wide.Any",
                        "val s4 -> a.Solo.Only",
                        "val n2 -> a.Num.F",
                        "val k2 -> a.Shape.One",
                        "return -> a.Shape.One",
                    ]
                );
            },
        );
    t.case(
            "受ける側の型: 値を入れる文は、左の名前の型（型を書いた `val`、引数）。集める文は、左の名前の並びの型の、中の型。型を書かない `val` と、型を持たない名前は、持たない",
            || {
                assert_eq!(
                    placed_run(DECLS, "m: M, n: N, ms: M[], s: Shape", "void", "    val l: Shape;\n    l = n;\n    val j: Shape[];\n    val z;\n    val y;\n    z = m;\n    z = s;\n    for (val each of ms) {\n      j collect each;\n      y collect s;\n      y collect m;\n      l collect m;\n    }\n    val q;\n    q = s;\n    q = m;\n    s = n;\n    nope = m;"),
                    [
                        "l = -> a.Shape.Two",
                        "j collect -> a.Shape.One",
                        "s = -> a.Shape.Two",
                    ]
                );
            },
        );
    t.case(
            "受ける側の型: 呼び出しの引数は、相手（op、read、効果、組み込みの効果、例外）の、同じ名前の引数の型。組み込みの効果は、state の要素の型。相手のない呼び出しと、余った引数は、持たない",
            || {
                assert_eq!(
                    placed_run(DECLS, "m: M, n: N, s: Shape", "void", "    take(m, n, [m, n]);\n    take(s, none, []);\n    find(n);\n    put(m);\n    rows.post(n);\n    cur.put(m);\n    nope(m);\n    take(s, s, [], m);\n    match (m by K) { A => throw Gone(n, [m]); B => take(n, m, []); };"),
                    [
                        "arg s -> a.Shape.One",
                        "arg so -> a.Shape.Two",
                        "[] a.Shape[]",
                        "item -> a.Shape.One",
                        "item -> a.Shape.Two",
                        "[] a.Shape[]",
                        "arg s -> a.Shape.Two",
                        "arg s -> a.Shape.One",
                        "arg value -> a.Shape.Two",
                        "arg value -> a.Shape.One",
                        "[] a.Shape[]",
                        "arg s -> a.Shape.Two",
                        "[] a.M[]",
                        "arg s -> a.Shape.Two",
                        "arg so -> a.Shape.One",
                        "[] a.Shape[]",
                    ]
                );
            },
        );
    t.case(
            "レコード: 入るアームは、項目の名前と値が、ちょうど一つのアームの model に当てはまるもの。項目の受ける側の型は、レコードの model（入るアームがあれば、そのアームの model）の、同じ名前の項目の型。アームの型そのものが union なら、レコードは、入らない。項目と要素は、union に入る",
            || {
                assert_eq!(
                    placed_run(DECLS, "m: M, n: N, id: Id", "void", "    val g: Shape = { id: \"x\" };\n    val h: Shape = { id: \"x\", n: 1 };\n    val a: MP = { id: \"x\" };\n    val b: MP = { id: 1 };\n    val c: MP = { id: nope };\n    val bx: Box = { s: m, so: n, ss: [m, n], c: \"red\", t: id, inner: { id: \"y\" } };\n    val e: Deep = { s: { id: \"x\", n: 1 }, t: \"x\" };\n    val e2: Deep = { s: m, nope: m };\n    val f: Deep = { s: { id: 1 } };\n    val o: Box? = { s: n, nope: m };\n    val r: M? = { id: \"x\" };\n    val w: Wide = { id: 1 };\n    val w2: Wide = { id: \"x\", n: 1 };\n    val x = { s: m, ss: [m] };\n    val y: Shape = { id: \"x\", n: none };\n    val y2: Shape = { id: nope, n: 1 };\n    val y3: MQ = { id: \"x\", opt: none };\n    val y4: Deep = { ss: [{ id: \"x\", n: 1 }] };\n    val y5: Deep = { ss: [{ id: 1 }] };\n    val y6: Shape = { id: [\"x\"], n: 1 };\n    val mb: Maybe = { id: \"x\" };\n    val hu: HU = { ids: [m] };"),
                    [
                        "val h -> a.Shape.Two",
                        "val a -> a.MP.One",
                        "val b -> a.MP.Two",
                        "field s -> a.Shape.One",
                        "field so -> a.Shape.Two",
                        "[] a.Shape[]",
                        "item -> a.Shape.One",
                        "item -> a.Shape.Two",
                        "field c -> a.Color.Red",
                        "val e -> a.Deep.One",
                        "field s -> a.Shape.Two",
                        "field t -> a.Txt.Long",
                        "field s -> a.Shape.Two",
                        "val w -> a.Wide.Other",
                        "[] a.M[]",
                        "val y2 -> a.Shape.Two",
                        "val y3 -> a.MQ.Two",
                        "val y4 -> a.Deep.One",
                        "[] a.Shape[]",
                        "item -> a.Shape.Two",
                        format!("[] {MISSING_TYPE}").as_str(),
                        "[] string[]",
                        "val mb -> a.Maybe.Has",
                        "val hu -> a.HU.A",
                        "field ids -> a.Ids.Many",
                        "[] a.Shape[]",
                        "item -> a.Shape.One",
                    ]
                );
            },
        );
    t.case(
            "`ListAtom.type`: 当てはめる先（入るアームがあれば、そのアームの型）が、並びの型（省略できる型の中も）なら、その型。ほかは、要素の型をそろえた型の並び: 最初の、ほかのどの要素の型も、その部分集合になる型。なければ、絞り込みを外して探す。リテラルは、核の型。`none` があれば、省略できる型。型を持たない要素か、代わりを含む型の要素があれば、そろわない。そろわなければ、代わり",
            || {
                assert_eq!(
                    placed_run(DECLS, "m: M, n: N, k: M on K.A, k2: M on K.B, mo: M?, ms: M[], id: Id, s: Shape, ho: M? on Opt.Present, x: Nope", "void", "    val i1: Ids = [m, n];\n    val i3 = [x, m];\n    val i4 = [m, x];\n    val i5 = [5s, 1s];\n    val a = [m, m];\n    val b = [k, m];\n    val c = [k, k];\n    val c2 = [k, k2];\n    val d = [\"a\", \"b\"];\n    val e = [1, 1.5];\n    val f = [mo, m];\n    val g = [m, none];\n    val h = [mo, none];\n    val i = [[k], [m]];\n    val i2 = [[k], [k2]];\n    val j = [];\n    val l = [none];\n    val o = [{ id: \"x\" }];\n    val o2 = [{ id: \"x\" }, m];\n    val p = [m, n];\n    val p2 = [nope];\n    val q: M[]? = [m];\n    val r: M = [m];\n    val t: unknown = [m];\n    val u: Nope = [m];\n    val v: Shape[] = [s, m, { id: \"x\", n: 1 }];\n    val w: M[][] = [[k], []];\n    val y = [id, \"a\"];\n    val z = [ms, [m]];\n    val z2 = [m, nope];\n    val z3: Shape[]? = [m];\n    val z4 = [ho, none];\n    for (val each of [m, m]) {\n      match ([each] by list) { Empty => nothing(m); HasItems => nothing(m); };\n    }"),
                    [
                        "val i1 -> a.Ids.Many",
                        "[] a.Shape[]",
                        "item -> a.Shape.One",
                        "item -> a.Shape.Two",
                        format!("[] {MISSING_TYPE}").as_str(),
                        format!("[] {MISSING_TYPE}").as_str(),
                        "[] duration[]",
                        "[] a.M[]",
                        "[] a.M[]",
                        "[] (a.M on a.K[A])[]",
                        "[] a.M[]",
                        "[] string[]",
                        format!("[] {MISSING_TYPE}").as_str(),
                        "[] a.M?[]",
                        "[] a.M?[]",
                        "[] a.M?[]",
                        "[] a.M[][]",
                        "[] (a.M on a.K[A])[]",
                        "[] a.M[]",
                        "[] a.M[][]",
                        "[] (a.M on a.K[A])[]",
                        "[] (a.M on a.K[B])[]",
                        format!("[] {MISSING_TYPE}").as_str(),
                        format!("[] {MISSING_TYPE}").as_str(),
                        format!("[] {MISSING_TYPE}").as_str(),
                        format!("[] {MISSING_TYPE}").as_str(),
                        format!("[] {MISSING_TYPE}").as_str(),
                        format!("[] {MISSING_TYPE}").as_str(),
                        "[] a.M[]",
                        "[] a.M[]",
                        "[] a.M[]",
                        "[] a.M[]",
                        "[] a.Shape[]",
                        "item -> a.Shape.One",
                        "item -> a.Shape.Two",
                        "[] a.M[][]",
                        "[] a.M[]",
                        "[] a.M[]",
                        "[] string[]",
                        "[] a.M[][]",
                        "[] a.M[]",
                        format!("[] {MISSING_TYPE}").as_str(),
                        "[] a.Shape[]",
                        "item -> a.Shape.One",
                        "[] a.M?[]",
                        "[] a.M[]",
                        "[] a.M[]",
                    ]
                );
            },
        );
    t.case(
            "`CoalesceAtom.arm`: 右の受ける側の型は、左の、省略できる型の、中の型。左が、省略できる型でなければ、持たない",
            || {
                assert_eq!(
                    placed_run(DECLS, "m: M, n: N, so: Shape?, mlo: M[]?, bo: Box?, s: Shape", "void", "    val f = so ?? m;\n    take(so ?? n, none, []);\n    val l = mlo ?? [m];\n    val t = bo ?? { s: m, inner: m };\n    val u = s ?? m;\n    val v = so ?? s;\n    val w = so ?? none;\n    val x = [m] ?? ms;\n    val c = so ?? so ?? m;"),
                    [
                        "?? -> a.Shape.One",
                        "?? -> a.Shape.Two",
                        "[] a.Shape[]",
                        "[] a.M[]",
                        "field s -> a.Shape.One",
                        "[] a.M[]",
                        "?? -> a.Shape.One",
                    ]
                );
            },
        );
    t.case(
            "`MatchArm.arm`: 値の `match` のアームの本体（値、呼び出し、ブロックの最後の `return` の式）の受ける側の型は、その `match` を書いた位置の型。中の `match` にも、伝わる。`match` の式を書いた文、文の `match`、`none` の本体は、持たない",
            || {
                assert_eq!(
                    placed_run(DECLS, "m: M, n: N", "Shape", "    val q: Shape = match (m by K) { A => m; B => n; };\n    val r: Shape = match (m by K) { A => { nothing(m); return m; }; B => same(m); };\n    val r2: Shape = match (m by K) { A => { return same(m); }; B => n; };\n    val w: Shape? = match (m by K) { A => none; B => n; };\n    val z;\n    z = match (m by K) { A => m; B => m; };\n    val l: Shape;\n    l = match (m by K) { A => n; else => m; };\n    match (m by K) { A => take(m, none, []); B => nothing(m); };\n    return match (m by K) {\n      A => { return match (m by K) { A => m; else => n; }; };\n      B => { id: \"x\", n: 1 };\n    };"),
                    [
                        "A => -> a.Shape.One",
                        "B => -> a.Shape.Two",
                        "A => -> a.Shape.One",
                        "B => -> a.Shape.One",
                        "A => -> a.Shape.One",
                        "B => -> a.Shape.Two",
                        "B => -> a.Shape.Two",
                        "A => -> a.Shape.Two",
                        "B => -> a.Shape.One",
                        "arg s -> a.Shape.One",
                        "[] a.Shape[]",
                        "A => -> a.Shape.One",
                        "B => -> a.Shape.Two",
                        "B => -> a.Shape.Two",
                    ]
                );
            },
        );
    t.case(
            "受ける側の型: `return` は、例外の本体では、その形の model。`decorator fn` の本体では、持たない（`val` と、呼び出しの引数は、持つ。包む相手の呼び出しの引数は、持たない）",
            || {
                let got = ir(&format!("namespace a {{\n{DECLS}\n  exception Ex(m: M): Box {{\n    return {{ s: m }};\n  }}\n  decorator fn wrap(next: fn, m: M) {{\n    val a: Shape = m;\n    take(m, none, []);\n    next(m);\n    return m;\n  }}\n}}\n"));
                let exception = exceptions(&got, "a").into_iter().find(|decl| decl.name == "a.Ex");
                let body = exception.and_then(|decl| decl.body.clone()).expect("a body");
                assert_eq!(placings_in(&body.statements), ["field s -> a.Shape.One"]);
                let decorator = decorators(&got, "a").into_iter().find(|decl| decl.name == "a.wrap");
                let body = decorator.and_then(|decl| decl.body.clone()).expect("a body");
                assert_eq!(
                    placings_in(&body.statements),
                    ["val a -> a.Shape.One", "arg s -> a.Shape.One", "[] a.Shape[]"]
                );
            },
        );
}

pub(super) fn analyzer_req68(t: &mut Suite) {
    const DECLS: &str = "  model M { id: string; }\n  model N { id: string; n: int; }\n  model Box { s: Shape; }\n  scalar Id extends string;\n  union Shape { One: M; Two: N; }\n  classify K of M { A; B; C; }\n  exception Gone;\n  fn nothing(m: M): void;\n  fn same(m: M): M;\n  fn maybe(m: M): M?;\n  fn box(): Box;\n  fn pick(s: Shape): Shape;\n  fn bad(): Nope;\n  state rows: list<M>;\n  read fn first(): M? reads rows;\n  fn fail(): never throws Gone;";
    const PARAMS: &str = "m: M, n: N, mo: M?, k: M on K.B, id: Id, ms: M[], s: Shape, x: Nope";
    // `val` に入れた、値の `match` の、式の型。
    let vals = |body: &str| -> Vec<String> {
        let mut found = typed_run(DECLS, PARAMS, body);
        found.retain(|said| said.starts_with("val "));
        found
    };
    t.case(
            "リテラルかレコードの本体か、そろえた型に当てはまらない並びの本体があれば、型を持つ本体からそろえた型の絞り込みを、外す（並びの中も。省略できる型の中は、外さない）。なければ、絞り込んだまま",
            || {
                assert_eq!({ let mut found = typed_run(DECLS, "m: M, k: M on K.B, ks: list<M on K.B>, ko: nullable<M on K.B>", "    val a = match (m by K) { A => k; else => { id: \"x\" }; };\n    val b = match (m by K) { A => k; else => k; };\n    val c = match (m by K) { A => ks; else => { id: \"x\" }; };\n    val d = match (m by K) { A => ko; else => { id: \"x\" }; };\n    val e = match (m by K) { A => k; else => \"x\"; };\n    val f = match (m by K) { A => k; B => none; C => { id: \"x\" }; };\n    val g = match (m by K) { A => ks; else => []; };\n    val h = match (m by K) { A => ks; else => [{ id: \"x\" }]; };"); found.retain(|said| said.starts_with("val ")); found }, ["val a: a.M", "val b: (a.M on a.K[B])", "val c: a.M[]", "val d: (a.M on a.K[B])?", "val e: a.M", "val f: a.M?", "val g: (a.M on a.K[B])[]", "val h: a.M[]"]);
            },
        );
    t.case(
            "型を持つ本体がなければ、リテラルの核の型が、どれも等しいときだけ。レコードだけなら、持たない",
            || {
                assert_eq!(vals("    val a = match (m by K) { A => 1; else => \"x\"; };\n    val b = match (m by K) { A => 1; B => { id: \"x\" }; C => 2; };\n    val c = match (m by K) { A => { id: \"x\" }; else => none; };"), ["val a", "val b: int", "val c"]);
            },
        );
    t.case(
            "式の型: 型を持つ本体の型をそろえた型。絞り込みは、どれかが残りを含まなければ、外してそろえる。型を持つ本体がなければ、リテラルの核の型（どれも等しいとき）。`none` の本体があれば、省略できる型。決まらなければ、持たない",
            || {
                assert_eq!(
                    vals("    val a = match (m by K) { A => m; else => m; };\n    val b = match (m by K) { A => k; else => same(m); };\n    val c = match (m by K) { A => none; else => same(m); };\n    val d = match (m by K) { A => mo; B => none; C => same(m); };\n    val f = match (m by K) { A => \"a\"; else => \"b\"; };\n    val g = match (m by K) { A => 1; else => 2; };\n    val i = match (m by K) { A => id; else => \"x\"; };\n    val r = match (m by K) { A => \"a\"; else => none; };\n    val s2 = match (m by K) { A => k; B => k; C => k; };\n    val t = match (m by K) { A => 5s; else => 1s; };\n    val u = match (m by K) { A => same(m); else => n; };\n    val w = match (m by K) { A => 1; else => 1.5; };\n    val p = match (m by K) { A => ms; else => ms; };\n    val z = match (m by K) { A => none; else => none; };"),
                    [
                        "val a: a.M",
                        "val b: a.M",
                        "val c: a.M?",
                        "val d: a.M?",
                        "val f: string",
                        "val g: int",
                        "val i: a.Id",
                        "val r: string?",
                        "val s2: (a.M on a.K[B])",
                        "val t: duration",
                        "val u",
                        "val w",
                        "val p: a.M[]",
                        "val z",
                    ]
                );
            },
        );
    t.case(
            "数えない本体: `throw`、`never` の op の呼び出し、`never` のブロック（返らない `match` を返すもの、`throw` で終わるものも）、レコード。数える本体が残らなければ、持たない",
            || {
                assert_eq!(
                    vals("    val a = match (m by K) { A => throw Gone; B => fail(); C => same(m); };\n    val b = match (m by K) { A => { fail(); }; else => same(m); };\n    val c = match (m by K) { A => { id: \"x\" }; else => same(m); };\n    val d = match (m by K) { A => throw Gone; else => fail(); };\n    val e = match (m by K) { A => { id: \"x\" }; else => { id: \"y\" }; };\n    val f = match (m by K) { A => { return fail(); }; else => maybe(m); };\n    val g = match (m by K) { A => { return match (m by K) { A => throw Gone; else => fail(); }; }; else => same(m); };\n    val h = match (m by K) { A => { nothing(m); throw Gone; }; else => same(m); };"),
                    [
                        "val a: a.M",
                        "val b: a.M",
                        "val c: a.M",
                        "val d",
                        "val e",
                        "val f: a.M?",
                        "val g: a.M",
                        "val h: a.M",
                    ]
                );
            },
        );
    t.case(
            "決まらない本体か、値のない本体があれば、そろわない: 決まらない本体は、指す先のない呼び出し、代わりを含む型の値と呼び出し、型を持たない `match` を返すブロック。値のない本体は、`returns` を持たない op の呼び出し、効果の呼び出し、値を持たないブロック。read の呼び出しは、その `returns`。型の決まらない並びは、並びの本体で、型を持つ本体の型にそろえる",
            || {
                assert_eq!(
                    vals("    val a = match (m by K) { A => nothing(m); else => nothing(m); };\n    val b = match (m by K) { A => nothing(m); else => same(m); };\n    val c = match (m by K) { A => nope(m); else => same(m); };\n    val d = match (m by K) { A => x; else => same(m); };\n    val e = match (m by K) { A => { nothing(m); }; else => same(m); };\n    val f = match (m by K) { A => nope; else => same(m); };\n    val g = match (m by K) { A => rows.post(m); else => same(m); };\n    val h = match (m by K) { A => bad(); else => same(m); };\n    val q = match (m by K) { A => []; else => ms; };\n    val q2 = match (m by K) { A => [{ id: \"x\" }]; else => ms; };\n    val v = match (m by K) { A => { return match (m by K) { A => { id: \"x\" }; else => { id: \"y\" }; }; }; else => same(m); };\n    val r = match (m by K) { A => first(); else => first(); };"),
                    [
                        "val a", "val b", "val c", "val d", "val e", "val f", "val g", "val h", "val q: a.M[]", "val q2: a.M[]",
                        "val v", "val r: a.M?",
                    ]
                );
            },
        );
    t.case(
            "ブロックの本体: 最後の `return` の式を、値、呼び出しの本体と同じに数える。式が `match` なら、その式の型（省略できる型の中の絞り込みは、外さないので、そろわないことがある）。本体の値の型は、そのアームの中の型",
            || {
                assert_eq!(
                    vals("    val a = match (m by K) { A => { nothing(m); return same(m); }; else => maybe(m); };\n    val b = match (m by K) { A => { return \"a\"; }; else => \"b\"; };\n    val c = match (m by K) { A => { return none; }; else => same(m); };\n    val d = match (m by K) { A => { return { id: \"x\" }; }; else => same(m); };\n    val e = match (m by K) { A => { return match (m by K) { A => same(m); else => none; }; }; else => same(m); };\n    val f = match (m by K) { A => { return match (m by K) { A => m; else => none; }; }; else => same(m); };\n    val g = match (m by K) { A => { return [m]; }; else => ms; };\n    val h = match (m by K) { A => { val l = n; return l; }; else => n; };\n    val j = match (m by K) { B => m; else => k; };"),
                    [
                        "val a: a.M?",
                        "val b: string",
                        "val c: a.M?",
                        "val d: a.M",
                        "val e: a.M?",
                        "val f",
                        "val g: a.M[]",
                        "val h: a.N",
                        "val l: a.N",
                        "val j: (a.M on a.K[B])",
                    ]
                );
            },
        );
    t.case(
            "受ける側の型を持たない位置の、値の `match`: アームの本体の受ける側の型は、その式の型。レコードは、その model に当てはめ、union の式の型には、本体が入り、並びは、その並びの型になる。式の型を持たなければ、持たない。文の `match` のアームの本体は、受ける側の型を持たない",
            || {
                assert_eq!(
                    placed_run(DECLS, PARAMS, "void", "    val a = match (m by K) { A => { s: m }; else => box(); };\n    val b = match (m by K) { A => s; B => m; C => n; };\n    val c = match (m by K) { A => { val l = n; return l; }; else => s; };\n    val d = match (m by K) { A => { s: m }; else => { s: n }; };\n    val e;\n    e = match (m by K) { A => s; else => { return match (m by K) { A => m; else => { id: \"x\", n: 1 }; }; }; };\n    val f = match (m by K) { A => m; else => n; };\n    val g = match (m by K) { A => { return [m]; }; else => ms; };\n    val h = match (m by K) { A => none; else => s; };\n    match (m by K) { A => pick(s); else => same(m); };"),
                    [
                        "field s -> a.Shape.One",
                        "B => -> a.Shape.One",
                        "C => -> a.Shape.Two",
                        "A => -> a.Shape.Two",
                        "A => -> a.Shape.One",
                        "B,C => -> a.Shape.Two",
                        "[] a.M[]",
                    ]
                );
            },
        );
    t.case(
            "写し直し: アームの中で決めた、外の `val` の型は、決める文より前の値と、前に書いたアームの値には、見えない",
            || {
                assert_eq!(
                    vals("    val x;\n    val y = match (m by K) { A => { val z = x; x = n; return m; }; else => m; };\n    val x2;\n    val y2 = match (m by K) { A => { val z2 = x2; return m; }; B => { x2 = n; return m; }; C => m; };"),
                    ["val x: a.N", "val y: a.M", "val z", "val x2: a.N", "val y2: a.M", "val z2"]
                );
                assert_eq!(
                    placed_run(DECLS, PARAMS, "void", "    val xs;\n    val y = match (m by K) {\n      A => {\n        for (val each of ms) { xs collect { id: \"x\", n: 1 }; xs collect s; }\n        return m;\n      };\n      else => m;\n    };"),
                    [] as [&str; 0]
                );
            },
        );
}
