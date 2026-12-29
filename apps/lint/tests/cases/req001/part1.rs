use super::*;

pub(super) fn cases(t: &mut Suite) {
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
}
