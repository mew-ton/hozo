use super::*;

pub(super) struct Cases;

pub(super) type Got<T> = Result<T, Error>;
pub(super) type Then<T> = Option<Box<dyn Fn(&Got<T>)>>;

pub(super) fn then<T>(check: impl Fn(&Got<T>) + 'static) -> Then<T> {
    Some(Box::new(check))
}

/// 葉が返した値。誤りなら、落とす。
pub(super) fn value<T>(got: &Got<T>) -> &T {
    match got {
        Ok(value) => value,
        Err(err) => panic!("want a value, got {err}"),
    }
}

/// 仕様 `content` の IR。IR 生成の診断が、ないことも、確かめる。
pub(super) fn program(content: &str) -> Program {
    program_with(content, None, &[])
}

/// 返った誤りが、`wants`（コードと、位置の頭の綴り）であることを確かめる。
pub(super) fn expects(
    content: &'static str,
    wants: &'static [(&'static str, &'static str)],
) -> Then<Vec<LintError>> {
    then(move |got: &Got<Vec<LintError>>| assert_errors(value(got).clone(), content, wants))
}

pub(super) fn name_of(decl: &Decl) -> &str {
    match decl {
        Decl::Model(decl) => &decl.name,
        Decl::Scalar(decl) => &decl.name,
        Decl::Union(decl) => &decl.name,
        Decl::State(decl) => &decl.name,
        Decl::Exception(decl) => &decl.name,
        Decl::Effect(decl) => &decl.name,
        Decl::Read(decl) => &decl.name,
        Decl::Classify(decl) => &decl.name,
        Decl::Decorator(decl) => &decl.name,
        Decl::Op(decl) => &decl.name,
        Decl::Ambient(decl) => &decl.name,
    }
}

/// FQN が `name` の宣言。
pub(super) fn decl(program: &Program, name: &str) -> Decl {
    let mut decls = program.namespaces.iter().flat_map(|each| &each.decls);
    let found = decls.find(|decl| name_of(decl) == name);
    found
        .unwrap_or_else(|| panic!("{name}: no such declaration"))
        .clone()
}

/// FQN が `name` の、種類 `$kind` の宣言を返す関数 `$find`。
macro_rules! finder {
    ($find:ident, $kind:ident) => {
        pub(super) fn $find(program: &Program, name: &str) -> $kind {
            match decl(program, name) {
                Decl::$kind(found) => found,
                _ => panic!("{name}: not the kind {}", stringify!($kind)),
            }
        }
    };
}

finder!(classify, Classify);
finder!(decorator, Decorator);
finder!(state, State);
finder!(effect, Effect);
finder!(exception, Exception);
finder!(op, Op);

/// op `name` の、頭の材料。
pub(super) fn head_of(program: &Program, name: &str) -> Head {
    let cycles = Lint.cycles(program).expect("cycles");
    Lint.op_head(program, &op(program, name), &cycles)
        .expect("opHead")
}

/// op `name` の、本体の材料。
pub(super) fn body_of(program: &Program, name: &str) -> Body {
    Lint.op_body(program, &op(program, name)).expect("opBody")
}

/// 規則 `rule` の誤り。メッセージは、答えた葉の名前 `leaf`。
pub(super) fn answer(rule: &str, leaf: &str) -> LintError {
    LintError {
        message: leaf.to_string(),
        ..error_of(rule)
    }
}

/// 誤りを答えた葉の名前。
pub(super) fn answered(errors: &[LintError]) -> Vec<&str> {
    errors.iter().map(|error| error.message.as_str()).collect()
}

/// 判定の葉 `$cases` のケース: 仕様 `$content` の IR `$program` から、引数 `$field` を作り、返す誤りが、`$wants` であることを
/// 確かめる。
macro_rules! case {
    ($cases:ident, $case:ident, $content:expr, $wants:expr, |$program:ident| { $($field:ident $(: $value:expr)?),* }) => {
        impl $cases for Cases {
            fn ok(&self) -> $case {
                const CONTENT: &str = $content;
                let $program = program(CONTENT);
                $case {
                    $($field $(: $value)?,)*
                    then: expects(CONTENT, $wants),
                }
            }
        }
    };
}

/// 判定の葉が、どれも、自分の規則の誤り一つ（メッセージは、葉の名前）を答える口と、そのにせもの。
pub(super) fn answering() -> (Rc<LeavesFake>, Impl) {
    let fakes = Fakes::default();
    let told = &fakes.leaves;
    told.valid_supported
        .returns(vec![answer("CFG_REQ2", "validSupported")]);
    told.valid_interpreted
        .returns(vec![answer("CFG_REQ19", "validInterpreted")]);
    told.valid_naming
        .returns(vec![answer("NAME_REQ1", "validNaming")]);
    told.valid_exported
        .returns(vec![answer("NS_REQ6", "validExported")]);
    told.valid_exported_arguments
        .returns(vec![answer("NS_REQ4", "validExportedArguments")]);
    told.valid_repeats
        .returns(vec![answer("DEC_REQ13", "validRepeats")]);
    told.valid_carried_calls
        .returns(vec![answer("DEC_REQ28", "validCarriedCalls")]);
    told.valid_case_names
        .returns(vec![answer("CLS_REQ1", "validCaseNames")]);
    told.valid_case_count
        .returns(vec![answer("CLS_REQ2", "validCaseCount")]);
    told.valid_bare_cases
        .returns(vec![answer("CLS_REQ9", "validBareCases")]);
    told.valid_net_throws
        .returns(vec![answer("DEC_REQ6", "validNetThrows")]);
    told.valid_no_return
        .returns(vec![answer("DEC_REQ17", "validNoReturn")]);
    told.valid_body_clauses
        .returns(vec![answer("DEC_REQ18", "validBodyClauses")]);
    told.valid_hint
        .returns(vec![answer("DEC_REQ22", "validHint")]);
    told.valid_decorator_throws_once
        .returns(vec![answer("REL_REQ1", "validDecoratorThrowsOnce")]);
    told.valid_decorator_relation_kind
        .returns(vec![answer("REL_REQ4", "validDecoratorRelationKind")]);
    told.valid_element
        .returns(vec![answer("STATE_REQ3", "validElement")]);
    told.valid_target_operation
        .returns(vec![answer("STATE_REQ1", "validTargetOperation")]);
    told.valid_row_form
        .returns(vec![answer("STATE_REQ8", "validRowForm")]);
    told.valid_effect_throws_once
        .returns(vec![answer("REL_REQ1", "validEffectThrowsOnce")]);
    told.valid_bind_shape
        .returns(vec![answer("BIND_REQ6", "validBindShape")]);
    told.valid_carried_effects
        .returns(vec![answer("STATE_REQ2", "validCarriedEffects")]);
    told.valid_carried_reads
        .returns(vec![answer("READS_REQ1", "validCarriedReads")]);
    told.valid_effect_operations
        .returns(vec![answer("STATE_REQ1", "validEffectOperations")]);
    told.valid_declared_effects
        .returns(vec![answer("EFF_REQ2", "validDeclaredEffects")]);
    told.valid_declared_reads
        .returns(vec![answer("READS_REQ2", "validDeclaredReads")]);
    told.valid_throws_once
        .returns(vec![answer("REL_REQ1", "validThrowsOnce")]);
    told.valid_relation_holder
        .returns(vec![answer("REL_REQ2", "validRelationHolder")]);
    told.valid_relation_kind
        .returns(vec![answer("REL_REQ4", "validRelationKind")]);
    told.valid_ignores
        .returns(vec![answer("DEC_REQ4", "validIgnores")]);
    told.valid_recovery
        .returns(vec![answer("DEC_REQ5", "validRecovery")]);
    told.valid_catches
        .returns(vec![answer("DEC_REQ14", "validCatches")]);
    told.valid_single_catch
        .returns(vec![answer("DEC_REQ29", "validSingleCatch")]);
    told.valid_decorator_reach
        .returns(vec![answer("DEC_REQ20", "validDecoratorReach")]);
    told.valid_never_wrap
        .returns(vec![answer("DEC_REQ21", "validNeverWrap")]);
    told.valid_value_wrap
        .returns(vec![answer("DEC_REQ23", "validValueWrap")]);
    told.valid_returns
        .returns(vec![answer("WIRE_REQ3", "validReturns")]);
    told.valid_val_names
        .returns(vec![answer("WIRE_REQ4", "validValNames")]);
    told.valid_val_count
        .returns(vec![answer("WIRE_REQ6", "validValCount")]);
    told.valid_acyclic
        .returns(vec![answer("WIRE_REQ7", "validAcyclic")]);
    told.valid_vals_read
        .returns(vec![answer("WIRE_REQ8", "validValsRead")]);
    told.valid_never_place
        .returns(vec![answer("WIRE_REQ9", "validNeverPlace")]);
    told.valid_assigned_reads
        .returns(vec![answer("WIRE_REQ10", "validAssignedReads")]);
    told.valid_assign_targets
        .returns(vec![answer("WIRE_REQ11", "validAssignTargets")]);
    told.valid_empty_vals
        .returns(vec![answer("WIRE_REQ12", "validEmptyVals")]);
    told.valid_return_blocks
        .returns(vec![answer("WIRE_REQ13", "validReturnBlocks")]);
    told.valid_collect_targets
        .returns(vec![answer("WIRE_REQ14", "validCollectTargets")]);
    told.valid_exception_body
        .returns(vec![answer("WIRE_REQ17", "validExceptionBody")]);
    told.valid_exception_matches
        .returns(vec![answer("WIRE_REQ21", "validExceptionMatches")]);
    told.valid_nesting
        .returns(vec![answer("WIRE_REQ18", "validNesting")]);
    told.valid_extern_calls
        .returns(vec![answer("WIRE_REQ20", "validExternCalls")]);
    told.valid_exported_calls
        .returns(vec![answer("NS_REQ4", "validExportedCalls")]);
    told.valid_own_calls
        .returns(vec![answer("NS_REQ5", "validOwnCalls")]);
    told.valid_operations
        .returns(vec![answer("STATE_REQ1", "validOperations")]);
    told.valid_list_writes
        .returns(vec![answer("STATE_REQ6", "validListWrites")]);
    told.valid_caught_cases
        .returns(vec![answer("MATCH_REQ9", "validCaughtCases")]);
    told.valid_disjoint_throws
        .returns(vec![answer("DISJ_REQ1", "validDisjointThrows")]);
    told.valid_disjoint_reads
        .returns(vec![answer("DISJ_REQ2", "validDisjointReads")]);
    told.valid_disjoint_rows
        .returns(vec![answer("DISJ_REQ3", "validDisjointRows")]);
    (fakes.leaves.clone(), new_ops(&fakes, Rc::new(Lint)))
}

/// 受けた例外を、分類で分ける `match` を持つ仕様。例外 `Broken` は、分類の、どのケースにも当たらない。
pub(super) const CAUGHT: &str = concat!(
    "namespace a {\n",
    "  exception Failed;\n",
    "  exception Broken;\n",
    "  classify Failure of any exception {\n",
    "    Soft: any exception as Failed;\n",
    "  }\n",
    "  fn send(): throws Failed, Broken;\n",
    "  fn note();\n",
    "  fn f() {\n",
    "    try {\n",
    "      send();\n",
    "    } catch (e by Failure) {\n",
    "      Soft => note();\n",
    "    }\n",
    "  }\n",
    "}\n",
);
