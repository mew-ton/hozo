use super::*;

/// op `trees` が返す、型の式の木（`plugins/language/spec/grammar.hozo`「型」）。木の形の持ち主は、`Tree` を実装する型（決定 ANALYZER_ADR16）。
#[test]
fn type_trees() {
    let mut suite = Suite::new();
    let t = &mut suite;
    t.case(
        "Type: 頭、後ろの印、絞り込みを持つ、型 TypeExpr",
        || {
            let source = "state s: Order[]? on Stage.Open;";
            let want = type_expr(
                TypePrefix::Named(token(source, "Order", 0)),
                vec![token(source, "[", 0), token(source, "?", 0)],
                vec![token(source, "Stage.Open", 0)],
            );
            assert_eq!(type_of(source), want);
        },
    );
    for core in [
        "string", "boolean", "int", "float", "datetime", "date", "time", "duration", "unknown",
    ] {
        t.case(&format!("CoreType は、アーム Named: {core}"), || {
            let source = format!("state s: {core};");
            let want = plain(TypePrefix::Named(token(&source, core, 0)));
            assert_eq!(type_of(&source), want);
        });
    }
    t.case("QualifiedName は、アーム Named", || {
        let source = "state s: Order;";
        let want = plain(TypePrefix::Named(token(source, "Order", 0)));
        assert_eq!(type_of(source), want);
    });
    t.case(
        "修飾した名前は、字句一つで、要素に分けない",
        || {
            let source = "state s: shop.orders.Order;";
            let want = plain(TypePrefix::Named(token(source, "shop.orders.Order", 0)));
            assert_eq!(type_of(source), want);
        },
    );
    for value in ["\"error\"", "0", "-1", "1.5", "true", "false"] {
        t.case(
            &format!("LiteralType は、アーム Literal: {value}"),
            || {
                let source = format!("state s: {value};");
                let want = plain(TypePrefix::Literal(token(&source, value, 0)));
                assert_eq!(type_of(&source), want);
            },
        );
    }
    for shape in ["list", "nullable", "single"] {
        t.case(&format!("形の語は、アーム Shaped: {shape}"), || {
            let source = format!("state s: {shape}<Order>;");
            let inner = plain(TypePrefix::Named(token(&source, "Order", 0)));
            let want = plain(shaped(token(&source, shape, 0), inner));
            assert_eq!(type_of(&source), want);
        });
    }
    t.case("形の語の中の型も、TypeExpr", || {
        let source = "state s: list<nullable<Order>[]>?;";
        let innermost = plain(TypePrefix::Named(token(source, "Order", 0)));
        let inner = type_expr(
            shaped(token(source, "nullable", 0), innermost),
            vec![token(source, "[", 0)],
            vec![],
        );
        let want = type_expr(
            shaped(token(source, "list", 0), inner),
            vec![token(source, "?", 0)],
            vec![],
        );
        assert_eq!(type_of(source), want);
    });
    t.case(
        "形の語の中の型も、TypeExpr: リテラルの型",
        || {
            let source = "state s: list<\"a\">;";
            let inner = plain(TypePrefix::Literal(token(source, "\"a\"", 0)));
            let want = plain(shaped(token(source, "list", 0), inner));
            assert_eq!(type_of(source), want);
        },
    );
    t.case("後ろの印は、書いた順: []?", || {
        let source = "state s: string[]?;";
        let want = type_expr(
            TypePrefix::Named(token(source, "string", 0)),
            vec![token(source, "[", 0), token(source, "?", 0)],
            vec![],
        );
        assert_eq!(type_of(source), want);
    });
    t.case("後ろの印は、書いた順: ?[]", || {
        let source = "state s: string?[];";
        let want = type_expr(
            TypePrefix::Named(token(source, "string", 0)),
            vec![token(source, "?", 0), token(source, "[", 0)],
            vec![],
        );
        assert_eq!(type_of(source), want);
    });
    t.case(
        "間を空けない二つの ? は、字句一つ: ??",
        || {
            let source = "state s: string??;";
            let want = type_expr(
                TypePrefix::Named(token(source, "string", 0)),
                vec![token(source, "??", 0)],
                vec![],
            );
            assert_eq!(type_of(source), want);
        },
    );
    t.case(
        "形の語の中の型の絞り込みは、中の型の cases",
        || {
            let source = "state s: list<Order on Stage.Open>;";
            let inner = type_expr(
                TypePrefix::Named(token(source, "Order", 0)),
                vec![],
                vec![token(source, "Stage.Open", 0)],
            );
            let want = plain(shaped(token(source, "list", 0), inner));
            assert_eq!(type_of(source), want);
        },
    );
    t.case("[] 一つにつき、「[」の字句", || {
        let source = "state s: string[][];";
        let want = type_expr(
            TypePrefix::Named(token(source, "string", 0)),
            vec![token(source, "[", 0), token(source, "[", 1)],
            vec![],
        );
        assert_eq!(type_of(source), want);
    });
    t.case("絞り込みのケースは、書いた順", || {
        let source = "state s: Order on Stage.Accepted | Stage.Shipped | Stage.Done;";
        let want = type_expr(
            TypePrefix::Named(token(source, "Order", 0)),
            vec![],
            vec![
                token(source, "Stage.Accepted", 0),
                token(source, "Stage.Shipped", 0),
                token(source, "Stage.Done", 0),
            ],
        );
        assert_eq!(type_of(source), want);
    });
    t.case(
        "on を書いていなければ、ケースは、空",
        || {
            assert!(type_of("state s: Order[];").cases.is_empty());
        },
    );
    for word in ["void", "never"] {
        t.case(&format!("{word} は、TypeExpr にならない"), || {
            let source = format!("state s: {word};");
            assert_diagnostics(&source, &[at(SYN, word)]);
            assert_trees(&source, &[]);
        });
    }
    suite.finish();
}
