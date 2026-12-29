use super::*;

/// 名前空間 `a` の宣言、フィールド、ケース、op に、本体のない、`@hint` でないデコレータを、一つずつ付けた仕様。
pub(super) const TARGETED: &str = concat!(
    "namespace a {\n",
    "  decorator mark for model;\n",
    "  decorator label for field;\n",
    "  decorator tag for case of never;\n",
    "  decorator fn wrap();\n",
    "  @mark\n",
    "  model M {\n",
    "    @label\n",
    "    id: string;\n",
    "  }\n",
    "  classify Role of never {\n",
    "    @tag\n",
    "    Admin;\n",
    "    Member;\n",
    "  }\n",
    "  @wrap\n",
    "  fn f(): M;\n",
    "}\n",
);

/// 名前空間 `a` の単位一つの、対象の宣言に付けたデコレータ。
pub(super) fn attached(program: &Program) -> Vec<Attached> {
    let all = emitting(vec![target("a", &[])], &[]);
    Lint.attachments(program, &all.targets[0], &all)
        .expect("attachments")
}

impl AttachmentsCases for Cases {
    fn ok(&self) -> AttachmentsCase {
        let all = emitting(vec![target("a", &[])], &[]);
        AttachmentsCase {
            program: program(TARGETED),
            unit: all.targets[0].clone(),
            emitting: all,
            then: then(|got: &Got<Vec<Attached>>| {
                let found: Vec<(&str, &str)> = value(got)
                    .iter()
                    .map(|each| (each.application.decorator.as_str(), each.holder.as_str()))
                    .collect();
                let want = [
                    ("a.mark", "a.M"),
                    ("a.label", "a.M.id"),
                    ("a.tag", "a.Role.Admin"),
                    ("a.wrap", "a.f"),
                ];
                assert_eq!(found, want);
            }),
        }
    }
}

case!(
    ValidSupportedCases,
    ValidSupportedCase,
    TARGETED,
    &[("CFG_REQ2", "@label"), ("CFG_REQ2", "@wrap")],
    |program| { found: attached(&program), unit: target("a", &["a.wrap", "a.label", "a.absent"]) }
);

case!(
    ValidInterpretedCases,
    ValidInterpretedCase,
    TARGETED,
    &[("CFG_REQ19", "@mark"), ("CFG_REQ19", "@tag")],
    |program| {
        found: attached(&program),
        interpreted: vec!["a.label".to_string(), "a.wrap".to_string()],
        program
    }
);

impl TargetedCases for Cases {
    fn ok(&self) -> TargetedCase {
        let (told, ops) = answering();
        TargetedCase {
            calls: Box::new(ops),
            program: program(TARGETED),
            emitting: emitting(vec![target("a", &[]), target("b", &[])], &[]),
            then: then(move |got: &Got<Vec<LintError>>| {
                // 二つ目の単位の答えは、同じ位置の、同じ規則なので、返さない。
                assert_eq!(answered(value(got)), ["validSupported", "validInterpreted"]);
                let asked = told.attachments.calls();
                let units: Vec<&str> = asked
                    .iter()
                    .map(|(_, unit, _)| unit.namespace.as_str())
                    .collect();
                assert_eq!(units, ["a", "b"]);
            }),
        }
    }
}

// ---- 診断 ----

impl ReportedCases for Cases {
    fn ok(&self) -> ReportedCase {
        let off = Setting {
            key: "naming".to_string(),
            level: Level::Off,
        };
        ReportedCase {
            errors: vec![error_of("NAME_REQ1"), error_of("NS_REQ6")],
            settings: vec![off],
            then: then(|got: &Got<Vec<Diagnostic>>| {
                let kept = diagnostic_of("NS_REQ6", Severity::Error);
                assert_eq!(*value(got), vec![kept]);
            }),
        }
    }
}
