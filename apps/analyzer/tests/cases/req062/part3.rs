use super::*;

/// 本体の文の、呼び出しの前の適用（文の呼び出し、値の位置の呼び出し、アームの本体の呼び出しの順）。
fn called(statements: &[Statement]) -> Vec<Vec<String>> {
    let mut found = Vec::new();
    for statement in statements {
        match statement {
            Statement::Call(x) => found.push(bound(&x.call.decorators)),
            Statement::Val(x) => {
                if let Some(Expr::Call(x)) = &x.expr {
                    found.push(bound(&x.call.decorators));
                }
            }
            Statement::Return(x) => {
                if let Expr::Call(x) = &x.expr {
                    found.push(bound(&x.call.decorators));
                }
            }
            Statement::Match(x) => {
                for arm in &x.match_.arms {
                    if let ArmBody::Call(x) = &arm.body {
                        found.push(bound(&x.call.decorators));
                    }
                }
            }
            _ => {}
        }
    }
    found
}

pub(super) fn cases(t: &mut Suite) {
    t.case(
        "配線の呼び出しの前の適用は、その呼び出しの `decorators` に、書いた順に入る。付け先の種類は `call` で、値に、op の引数の名前は書けない",
        || {
            let content = "namespace a {\n  model M { id: string; }\n  classify Actor of never { Author; }\n  classify Kind of never { One; Two; }\n  decorator by(actor: any case of never) for call;\n  @repeatable decorator note(text: string) for call;\n  decorator other(value: string) for op, call;\n  fn get(): M;\n  fn send(m: M);\n  fn pick(): void;\n  fn flow(m: M): M {\n    @by(Actor.Author) @note(\"x\") @note(\"y\") send(m);\n    val got = @other(m) get();\n    match (by Kind) {\n      One => @note(\"z\") pick();\n      else => pick();\n    };\n    return get();\n  }\n}\n";
            let got = ir(content);
            assert_eq!(
                called(&body_of(&got, "a.flow")),
                [
                    vec![
                        "a.by(actor: case a.Actor Author)".to_string(),
                        "a.note(text: \"x\")".to_string(),
                        "a.note(text: \"y\")".to_string(),
                    ],
                    vec![format!("a.other(value: ref {MISSING_DECL})")],
                    vec!["a.note(text: \"z\")".to_string()],
                    vec![],
                    vec![],
                ]
            );
            let first = match &body_of(&got, "a.flow")[0] {
                Statement::Call(x) => x.call.clone(),
                _ => panic!("want a call"),
            };
            let spans: Vec<&Span> = first.decorators.iter().map(|applied| &applied.span).collect();
            assert_eq!(
                spans,
                [
                    &span_of(PATH, content, "@by(Actor.Author)"),
                    &span_of(PATH, content, "@note(\"x\")"),
                    &span_of(PATH, content, "@note(\"y\")"),
                ]
            );
            assert_eq!(first.span, span_of(PATH, content, "send(m)"));
        },
    );
}
