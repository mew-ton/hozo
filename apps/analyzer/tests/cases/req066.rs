//! `Requirement.ANALYZER_REQ66` のケース。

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
