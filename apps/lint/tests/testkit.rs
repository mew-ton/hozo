//! リンターの、葉の単体テスト（`spec/lint.hozo`）。
//!
//! 生成した口（`hozo_lint::generated::testkit`）の、葉ごとのケース（`LeafCases`）を実装する。期待する値は、葉と型の説明から、
//! 手で書く。
//!
//! - 判定の葉には、その規則に反する所を、一つだけ持つ仕様の、単位か材料を渡し、返す誤りが、その一つであることを確かめる。
//!   規則ごとの、細かい条件は、`tests/requirements.rs` と `tests/rules.rs` が確かめる。
//! - 判定の葉に渡す材料（`Head`、`Body`、`Cycle`、`CaughtMatch`、`Disjointed`）は、材料を求める葉で作る。
//! - 段の葉には、判定の葉が、自分の規則の誤り（メッセージは、葉の名前）を答える口を渡し、単位の順に、段の `calls` の順で、判定を
//!   呼ぶこと（`Requirement.LINT_REQ3`）を確かめる。
//! - 段 `targeted` の葉には、同じ答えを返す口と、二つの単位を渡し、単位の順に呼ぶことと、同じ位置の、同じ規則の誤りを、一度だけ
//!   返すこと（`Requirement.LINT_REQ5`）を確かめる。
//! - 分類 `Rule` の例（`RuleExamples`）は、ケースごとに、そのコードの誤り。
//! - 判定の葉が書く、メッセージの文面は、実装が決めるので、比べない。

use std::rc::Rc;

mod common;

use common::{assert_errors, diagnostic_of, emitting, error_of, head, program_with, target};
use hozo_common::generated::{Diagnostic, Severity};
use hozo_ir::generated::{
    CatchMode, Classify, Decl, Decorator, Effect, Exception, Op, Operation, Program, State,
    StateShape,
};
use hozo_lint::generated::testkit::*;
use hozo_lint::generated::{
    Attached, BlockKind, Body, CaughtException, CaughtMatch, Cycle, DirectUse, Disjointed, Head,
    Impl, Leaves, Level, Limits, LintError, NameKind, Setting, StatementKind, UnitKind,
};
use hozo_lint::Lint;
use hozo_runtime::Error;

struct Cases;

type Got<T> = Result<T, Error>;
type Then<T> = Option<Box<dyn Fn(&Got<T>)>>;

fn then<T>(check: impl Fn(&Got<T>) + 'static) -> Then<T> {
    Some(Box::new(check))
}

/// 葉が返した値。誤りなら、落とす。
fn value<T>(got: &Got<T>) -> &T {
    match got {
        Ok(value) => value,
        Err(err) => panic!("want a value, got {err}"),
    }
}

/// 仕様 `content` の IR。IR 生成の診断が、ないことも、確かめる。
fn program(content: &str) -> Program {
    program_with(content, None, &[])
}

/// 返った誤りが、`wants`（コードと、位置の頭の綴り）であることを確かめる。
fn expects(
    content: &'static str,
    wants: &'static [(&'static str, &'static str)],
) -> Then<Vec<LintError>> {
    then(move |got: &Got<Vec<LintError>>| assert_errors(value(got).clone(), content, wants))
}

fn name_of(decl: &Decl) -> &str {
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
fn decl(program: &Program, name: &str) -> Decl {
    let mut decls = program.namespaces.iter().flat_map(|each| &each.decls);
    let found = decls.find(|decl| name_of(decl) == name);
    found
        .unwrap_or_else(|| panic!("{name}: no such declaration"))
        .clone()
}

/// FQN が `name` の、種類 `$kind` の宣言を返す関数 `$find`。
macro_rules! finder {
    ($find:ident, $kind:ident) => {
        fn $find(program: &Program, name: &str) -> $kind {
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
fn head_of(program: &Program, name: &str) -> Head {
    let cycles = Lint.cycles(program).expect("cycles");
    Lint.op_head(program, &op(program, name), &cycles)
        .expect("opHead")
}

/// op `name` の、本体の材料。
fn body_of(program: &Program, name: &str) -> Body {
    Lint.op_body(program, &op(program, name)).expect("opBody")
}

/// 規則 `rule` の誤り。メッセージは、答えた葉の名前 `leaf`。
fn answer(rule: &str, leaf: &str) -> LintError {
    LintError {
        message: leaf.to_string(),
        ..error_of(rule)
    }
}

/// 誤りを答えた葉の名前。
fn answered(errors: &[LintError]) -> Vec<&str> {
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
fn answering() -> (Rc<LeavesFake>, Impl) {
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
const CAUGHT: &str = concat!(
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

/// 例外を出しうるアームと、効果を持つアームの `disjoint` を持つ仕様。
const DISJOINT: &str = concat!(
    "namespace a {\n",
    "  model Order { id: string; }\n",
    "  state orders: list<Order>;\n",
    "  effect fn touch(order: Order): effects orders.put;\n",
    "  exception Failed;\n",
    "  fn soft(): throws Failed;\n",
    "  fn f(a: Order) {\n",
    "    disjoint {\n",
    "      soft();\n",
    "      touch(a);\n",
    "    }\n",
    "  }\n",
    "}\n",
);

// ---- 判定の葉 ----

case!(
    ValidNamingCases,
    ValidNamingCase,
    concat!(
        "namespace a {\n",
        "  model low { id: string; }\n",
        "}\n",
    ),
    &[("NAME_REQ1", "model low")],
    |program| { unit: decl(&program, "a.low"), program }
);

case!(
    ValidExportedCases,
    ValidExportedCase,
    concat!(
        "namespace a {\n",
        "  model Hidden { id: string; }\n",
        "  export fn f(): Hidden;\n",
        "}\n",
    ),
    &[("NS_REQ6", "model Hidden")],
    |program| { unit: decl(&program, "a.f"), program }
);

case!(
    ValidExportedArgumentsCases,
    ValidExportedArgumentsCase,
    concat!(
        "namespace a {\n",
        "  decorator fn fallback(target: any op);\n",
        "  @fallback(b.hidden)\n",
        "  fn f();\n",
        "}\n",
        "namespace b {\n",
        "  fn hidden();\n",
        "}\n",
    ),
    &[("NS_REQ4", "@fallback")],
    |program| { unit: decl(&program, "a.f"), program }
);

case!(
    ValidRepeatsCases,
    ValidRepeatsCase,
    concat!(
        "namespace a {\n",
        "  decorator fn once();\n",
        "  @once @once /* 二つ目 */\n",
        "  fn f();\n",
        "}\n",
    ),
    &[("DEC_REQ13", "@once /* 二つ目 */")],
    |program| { unit: decl(&program, "a.f"), program }
);

case!(
    ValidCarriedCallsCases,
    ValidCarriedCallsCase,
    concat!(
        "namespace a {\n",
        "  model M { id: string; }\n",
        "  exception Full;\n",
        "  state rows: list<M>;\n",
        "  state logs: list<M>;\n",
        "  effect fn log(): throws Full effects logs.post;\n",
        "  decorator logged for read fn, effect fn: implicit calls log;\n",
        "  @logged\n",
        "  read fn all(): M[] reads rows;\n",
        "}\n",
    ),
    &[("DEC_REQ28", "@logged")],
    |program| { unit: decl(&program, "a.all"), program }
);

case!(
    ValidCaseNamesCases,
    ValidCaseNamesCase,
    concat!(
        "namespace a {\n",
        "  exception Failed;\n",
        "  classify Why of any exception {\n",
        "    Soft: any exception as Failed;\n",
        "    Left: any exception as else;\n",
        "    Again: any exception as else;\n",
        "  }\n",
        "}\n",
    ),
    &[("CLS_REQ1", "Again")],
    |program| { unit: classify(&program, "a.Why") }
);

case!(
    ValidCaseCountCases,
    ValidCaseCountCase,
    concat!(
        "namespace a {\n",
        "  model M { id: string; }\n",
        "  classify Empty of M { }\n",
        "}\n",
    ),
    &[("CLS_REQ2", "classify Empty")],
    |program| { unit: classify(&program, "a.Empty") }
);

case!(
    ValidBareCasesCases,
    ValidBareCasesCase,
    concat!(
        "namespace a {\n",
        "  model M { id: string; }\n",
        "  classify Actor of never {\n",
        "    One: M as M;\n",
        "    Bare;\n",
        "  }\n",
        "}\n",
    ),
    &[("CLS_REQ9", "M as M")],
    |program| { unit: classify(&program, "a.Actor") }
);

case!(
    ValidNetThrowsCases,
    ValidNetThrowsCase,
    concat!(
        "namespace a {\n",
        "  exception E;\n",
        "  decorator fn both(): catches E recovers throws E;\n",
        "}\n",
    ),
    &[("DEC_REQ6", "decorator fn both")],
    |program| { unit: decorator(&program, "a.both") }
);

case!(
    ValidNoReturnCases,
    ValidNoReturnCase,
    concat!(
        "namespace a {\n",
        "  fn label(): string;\n",
        "  decorator fn d(next: fn) {\n",
        "    next();\n",
        "    return label();\n",
        "  }\n",
        "}\n",
    ),
    &[("DEC_REQ17", "return label")],
    |program| { unit: decorator(&program, "a.d") }
);

case!(
    ValidBodyClausesCases,
    ValidBodyClausesCase,
    concat!(
        "namespace a {\n",
        "  exception E;\n",
        "  decorator fn bodied(next: fn): catches E recovers {\n",
        "    next();\n",
        "  }\n",
        "}\n",
    ),
    &[("DEC_REQ18", "decorator fn bodied")],
    |program| { unit: decorator(&program, "a.bodied") }
);

case!(
    ValidHintCases,
    ValidHintCase,
    concat!(
        "namespace a {\n",
        "  exception E;\n",
        "  @hint decorator fn thrower(): throws E;\n",
        "}\n",
    ),
    &[("DEC_REQ22", "@hint")],
    |program| { unit: decorator(&program, "a.thrower") }
);

case!(
    ValidDecoratorThrowsOnceCases,
    ValidDecoratorThrowsOnceCase,
    concat!(
        "namespace a {\n",
        "  exception E;\n",
        "  decorator fn d(): throws E, E;\n",
        "}\n",
    ),
    &[("REL_REQ1", "decorator fn d")],
    |program| { unit: decorator(&program, "a.d") }
);

case!(
    ValidDecoratorRelationKindCases,
    ValidDecoratorRelationKindCase,
    concat!(
        "namespace a {\n",
        "  exception E;\n",
        "  decorator fn d(): throws E keeps effects prevents effects;\n",
        "}\n",
    ),
    &[("REL_REQ4", "decorator fn d")],
    |program| { unit: decorator(&program, "a.d") }
);

case!(
    ValidElementCases,
    ValidElementCase,
    concat!(
        "namespace a {\n",
        "  model M { id: string; }\n",
        "  state many: M?[];\n",
        "}\n",
    ),
    &[("STATE_REQ3", "state many")],
    |program| { unit: state(&program, "a.many") }
);

case!(
    ValidTargetOperationCases,
    ValidTargetOperationCase,
    concat!(
        "namespace a {\n",
        "  state s: single<string>;\n",
        "  effect fn post(): effects s.post;\n",
        "}\n",
    ),
    &[("STATE_REQ1", "effect fn post")],
    |program| { unit: effect(&program, "a.post"), program }
);

case!(
    ValidRowFormCases,
    ValidRowFormCase,
    concat!(
        "namespace a {\n",
        "  model Order { id: string; }\n",
        "  state orders: list<Order>;\n",
        "  classify Life of Order? { Open: Order? as Order; Absent: Order? as none; }\n",
        "  effect fn c(row: Order on Life.Absent): effects orders.put;\n",
        "}\n",
    ),
    &[("STATE_REQ8", "row: Order")],
    |program| { unit: effect(&program, "a.c"), program }
);

case!(
    ValidEffectThrowsOnceCases,
    ValidEffectThrowsOnceCase,
    concat!(
        "namespace a {\n",
        "  state rows: list<string>;\n",
        "  exception E;\n",
        "  effect fn add(x: string): throws E, E effects rows.post;\n",
        "}\n",
    ),
    &[("REL_REQ1", "effect fn add")],
    |program| { unit: effect(&program, "a.add") }
);

case!(
    ValidBindShapeCases,
    ValidBindShapeCase,
    concat!(
        "namespace a {\n",
        "  state items: list<string>;\n",
        "  bind items to a.*;\n",
        "}\n",
    ),
    &[("BIND_REQ6", "bind items")],
    |program| { unit: program.binds[0].clone(), program }
);

case!(
    ValidCarriedEffectsCases,
    ValidCarriedEffectsCase,
    concat!(
        "namespace a {\n",
        "  state s: single<string>;\n",
        "  effect fn e(): effects s.put;\n",
        "  decorator fn doing(...targets: any effect): effects targets;\n",
        "}\n",
        "namespace b {\n",
        "  @a.doing(a.e)\n",
        "  fn far();\n",
        "}\n",
    ),
    &[("STATE_REQ2", "@a.doing")],
    |program| { head: head_of(&program, "b.far") }
);

case!(
    ValidCarriedReadsCases,
    ValidCarriedReadsCase,
    concat!(
        "namespace a {\n",
        "  decorator fn from(...tables: any state): reads tables;\n",
        "  @from(b.users)\n",
        "  fn k(): string[];\n",
        "}\n",
        "namespace b {\n",
        "  state users: list<string>;\n",
        "}\n",
    ),
    &[("READS_REQ1", "@from")],
    |program| { head: head_of(&program, "a.k") }
);

case!(
    ValidEffectOperationsCases,
    ValidEffectOperationsCase,
    concat!(
        "namespace a {\n",
        "  state s: single<string>;\n",
        "  fn f(x: string): effects s.post {\n",
        "    s.put(x);\n",
        "  }\n",
        "}\n",
    ),
    &[("STATE_REQ1", "fn f")],
    |program| { head: head_of(&program, "a.f") }
);

case!(
    ValidDeclaredEffectsCases,
    ValidDeclaredEffectsCase,
    concat!(
        "namespace a {\n",
        "  state s: list<string>;\n",
        "  effect fn e(x: string): effects s.post;\n",
        "  effect fn f(x: string): effects s.post;\n",
        "  fn twice(x: string): effects e, f {\n",
        "    e(x);\n",
        "  }\n",
        "}\n",
    ),
    &[("EFF_REQ2", "fn twice")],
    |program| { head: head_of(&program, "a.twice") }
);

case!(
    ValidDeclaredReadsCases,
    ValidDeclaredReadsCase,
    concat!(
        "namespace a {\n",
        "  state users: list<string>;\n",
        "  state token: nullable<string>;\n",
        "  read fn byId(id: string): string? reads users;\n",
        "  fn some(id: string): string? reads users, token {\n",
        "    return byId(id);\n",
        "  }\n",
        "}\n",
    ),
    &[("READS_REQ2", "fn some")],
    |program| { head: head_of(&program, "a.some") }
);

case!(
    ValidThrowsOnceCases,
    ValidThrowsOnceCase,
    concat!(
        "namespace a {\n",
        "  exception E;\n",
        "  fn f(): throws E, E;\n",
        "}\n",
    ),
    &[("REL_REQ1", "fn f")],
    |program| { head: head_of(&program, "a.f") }
);

case!(
    ValidRelationHolderCases,
    ValidRelationHolderCase,
    concat!(
        "namespace a {\n",
        "  exception E;\n",
        "  fn bare(): throws E prevents effects;\n",
        "}\n",
    ),
    &[("REL_REQ2", "fn bare")],
    |program| { head: head_of(&program, "a.bare") }
);

case!(
    ValidRelationKindCases,
    ValidRelationKindCase,
    concat!(
        "namespace a {\n",
        "  exception E;\n",
        "  fn f(): throws E prevents effects keeps effects;\n",
        "}\n",
    ),
    &[("REL_REQ4", "fn f")],
    |program| { head: head_of(&program, "a.f") }
);

case!(
    ValidIgnoresCases,
    ValidIgnoresCase,
    concat!(
        "namespace a {\n",
        "  exception E;\n",
        "  decorator fn quiet(): catches E ignores;\n",
        "  fn leaf(): string throws E;\n",
        "  @quiet\n",
        "  fn f(): string {\n",
        "    return leaf();\n",
        "  }\n",
        "}\n",
    ),
    &[("DEC_REQ4", "@quiet")],
    |program| { head: head_of(&program, "a.f") }
);

case!(
    ValidRecoveryCases,
    ValidRecoveryCase,
    concat!(
        "namespace a {\n",
        "  state s: list<string>;\n",
        "  effect fn e(): effects s.post;\n",
        "  exception E;\n",
        "  decorator fn recoverE(): catches E recovers;\n",
        "  decorator fn doing(...targets: any effect): effects targets;\n",
        "  @doing(e)\n",
        "  fn unsure(): throws E;\n",
        "  @recoverE\n",
        "  fn f() {\n",
        "    unsure();\n",
        "  }\n",
        "}\n",
    ),
    &[("DEC_REQ5", "@recoverE")],
    |program| { head: head_of(&program, "a.f") }
);

case!(
    ValidCatchesCases,
    ValidCatchesCase,
    concat!(
        "namespace a {\n",
        "  exception E;\n",
        "  decorator fn catching(): catches E recovers;\n",
        "  fn note();\n",
        "  @catching\n",
        "  fn f() {\n",
        "    note();\n",
        "  }\n",
        "}\n",
    ),
    &[("DEC_REQ14", "@catching")],
    |program| { head: head_of(&program, "a.f") }
);

case!(
    ValidSingleCatchCases,
    ValidSingleCatchCase,
    concat!(
        "namespace a {\n",
        "  exception E;\n",
        "  decorator fn one(): catches E recovers;\n",
        "  decorator fn two(): catches E recovers;\n",
        "  fn leaf(): throws E;\n",
        "  @one\n",
        "  @two\n",
        "  fn f() {\n",
        "    leaf();\n",
        "  }\n",
        "}\n",
    ),
    &[("DEC_REQ29", "@two")],
    |program| { head: head_of(&program, "a.f") }
);

case!(
    ValidDecoratorReachCases,
    ValidDecoratorReachCase,
    concat!(
        "namespace a {\n",
        "  fn hidden();\n",
        "  decorator fn many(next: fn) {\n",
        "    hidden();\n",
        "    next();\n",
        "  }\n",
        "}\n",
        "namespace b {\n",
        "  @a.many\n",
        "  fn f();\n",
        "}\n",
    ),
    &[("DEC_REQ20", "@a.many")],
    |program| { head: head_of(&program, "b.f") }
);

case!(
    ValidNeverWrapCases,
    ValidNeverWrapCase,
    concat!(
        "namespace a {\n",
        "  exception Denied;\n",
        "  fn record();\n",
        "  decorator fn after(next: fn) {\n",
        "    next();\n",
        "    record();\n",
        "  }\n",
        "  @after\n",
        "  fn f(): never throws Denied;\n",
        "}\n",
    ),
    &[("DEC_REQ21", "@after")],
    |program| { head: head_of(&program, "a.f") }
);

case!(
    ValidValueWrapCases,
    ValidValueWrapCase,
    concat!(
        "namespace a {\n",
        "  exception Failed;\n",
        "  fn note();\n",
        "  decorator fn swallow(next: fn) {\n",
        "    try {\n",
        "      next();\n",
        "    } catch (e) {\n",
        "      note();\n",
        "    }\n",
        "  }\n",
        "  @swallow\n",
        "  fn f(): string throws Failed;\n",
        "}\n",
    ),
    &[("DEC_REQ23", "@swallow")],
    |program| { head: head_of(&program, "a.f") }
);

case!(
    ValidReturnsCases,
    ValidReturnsCase,
    concat!(
        "namespace a {\n",
        "  fn leaf(): string;\n",
        "  fn f() {\n",
        "    return leaf();\n",
        "  }\n",
        "}\n",
    ),
    &[("WIRE_REQ3", "return leaf")],
    |program| { body: body_of(&program, "a.f") }
);

case!(
    ValidValNamesCases,
    ValidValNamesCase,
    concat!(
        "namespace a {\n",
        "  fn leaf(): string;\n",
        "  fn take(x: string);\n",
        "  fn f(p: string) {\n",
        "    val p = leaf();\n",
        "    take(p);\n",
        "  }\n",
        "}\n",
    ),
    &[("WIRE_REQ4", "val p")],
    |program| { body: body_of(&program, "a.f") }
);

case!(
    ValidValCountCases,
    ValidValCountCase,
    concat!(
        "namespace a {\n",
        "  fn leaf(): string;\n",
        "  fn take(x: string);\n",
        "  fn f() {\n",
        "    val one = leaf();\n",
        "    val two = leaf();\n",
        "    take(one);\n",
        "    take(two);\n",
        "  }\n",
        "}\n",
    ),
    &[("WIRE_REQ6", "fn f")],
    |program| { body: body_of(&program, "a.f"), limits: Limits { max_bindings: 1, max_nesting: 9 } }
);

case!(
    ValidAcyclicCases,
    ValidAcyclicCase,
    concat!(
        "namespace a {\n",
        "  fn alone() {\n",
        "    alone();\n",
        "  }\n",
        "}\n",
    ),
    &[("WIRE_REQ7", "fn alone")],
    |program| { found: Lint.cycles(&program).expect("cycles"), unit: op(&program, "a.alone") }
);

case!(
    ValidValsReadCases,
    ValidValsReadCase,
    concat!(
        "namespace a {\n",
        "  fn leaf(): string;\n",
        "  fn f() {\n",
        "    val unused = leaf();\n",
        "  }\n",
        "}\n",
    ),
    &[("WIRE_REQ8", "val unused")],
    |program| { body: body_of(&program, "a.f") }
);

case!(
    ValidNeverPlaceCases,
    ValidNeverPlaceCase,
    concat!(
        "namespace a {\n",
        "  fn take(x: string);\n",
        "  exception X;\n",
        "  fn fail(): never throws X;\n",
        "  fn f(): throws X {\n",
        "    fail();\n",
        "    take(\"a\");\n",
        "  }\n",
        "}\n",
    ),
    &[("WIRE_REQ9", "fail();")],
    |program| { body: body_of(&program, "a.f") }
);

case!(
    ValidAssignedReadsCases,
    ValidAssignedReadsCase,
    concat!(
        "namespace a {\n",
        "  fn leaf(): string;\n",
        "  fn take(x: string);\n",
        "  fn f() {\n",
        "    val late: string;\n",
        "    take(late);\n",
        "    late = leaf();\n",
        "  }\n",
        "}\n",
    ),
    &[("WIRE_REQ10", "late);")],
    |program| { body: body_of(&program, "a.f") }
);

case!(
    ValidAssignTargetsCases,
    ValidAssignTargetsCase,
    concat!(
        "namespace a {\n",
        "  fn leaf(): string;\n",
        "  fn take(x: string);\n",
        "  fn f() {\n",
        "    val twice = leaf();\n",
        "    twice = leaf();\n",
        "    take(twice);\n",
        "  }\n",
        "}\n",
    ),
    &[("WIRE_REQ11", "twice = leaf();\n    take")],
    |program| { body: body_of(&program, "a.f") }
);

case!(
    ValidEmptyValsCases,
    ValidEmptyValsCase,
    concat!(
        "namespace a {\n",
        "  fn f() {\n",
        "    val late: string;\n",
        "  }\n",
        "}\n",
    ),
    &[("WIRE_REQ12", "val late")],
    |program| { body: body_of(&program, "a.f") }
);

case!(
    ValidReturnBlocksCases,
    ValidReturnBlocksCase,
    concat!(
        "namespace a {\n",
        "  fn leaf(): string;\n",
        "  fn f(xs: string[]): string {\n",
        "    for (val item of xs) {\n",
        "      return item;\n",
        "    }\n",
        "    return leaf();\n",
        "  }\n",
        "}\n",
    ),
    &[("WIRE_REQ13", "return item")],
    |program| { body: body_of(&program, "a.f") }
);

case!(
    ValidCollectTargetsCases,
    ValidCollectTargetsCase,
    concat!(
        "namespace a {\n",
        "  fn leaf(): string;\n",
        "  fn takeAll(xs: string[]);\n",
        "  fn f() {\n",
        "    val all: string[];\n",
        "    all collect leaf();\n",
        "    takeAll(all);\n",
        "  }\n",
        "}\n",
    ),
    &[("WIRE_REQ14", "all collect")],
    |program| { body: body_of(&program, "a.f") }
);

case!(
    ValidExceptionBodyCases,
    ValidExceptionBodyCase,
    concat!(
        "namespace a {\n",
        "  model Body { note: string; }\n",
        "  fn take(x: string);\n",
        "  exception Forbidden(note: string, items: string[]): Body {\n",
        "    for (val item of items) {\n",
        "      take(item);\n",
        "    }\n",
        "    return { note: note };\n",
        "  }\n",
        "}\n",
    ),
    &[("WIRE_REQ17", "for (val item")],
    |program| { body: Lint.exception_body(&program, &exception(&program, "a.Forbidden")).expect("exceptionBody") }
);

case!(
    ValidExceptionMatchesCases,
    ValidExceptionMatchesCase,
    concat!(
        "namespace a {\n",
        "  model Body { size: int; }\n",
        "  classify Kind of string { A; Other; }\n",
        "  exception Judged(note: string, items: string[]): Body {\n",
        "    val many = match (items by list) { Empty => 0; HasItems => 1; };\n",
        "    val size = match (note by Kind) { A => many; else => 1; };\n",
        "    match (items by list) {\n",
        "      Empty => { val inner = match (note by Kind) { A => 2; else => 3; }; };\n",
        "      HasItems => { for (val item of items) { val deep = match (item by Kind) { A => 4; else => 5; }; } };\n",
        "    }\n",
        "    return { size: size };\n",
        "  }\n",
        "}\n",
    ),
    &[
        ("WIRE_REQ21", "match (note by Kind) { A => many"),
        ("WIRE_REQ21", "match (note by Kind) { A => 2"),
    ],
    |program| { body: Lint.exception_body(&program, &exception(&program, "a.Judged")).expect("exceptionBody") }
);

case!(
    ValidNestingCases,
    ValidNestingCase,
    concat!(
        "namespace a {\n",
        "  fn take(x: string);\n",
        "  fn f(xs: string[]) {\n",
        "    for (val x of xs) {\n",
        "      for (val y of xs) {\n",
        "        take(y);\n",
        "      }\n",
        "      take(x);\n",
        "    }\n",
        "  }\n",
        "}\n",
    ),
    &[("WIRE_REQ18", "fn f")],
    |program| { body: body_of(&program, "a.f"), limits: Limits { max_bindings: 9, max_nesting: 1 } }
);

case!(
    ValidExternCallsCases,
    ValidExternCallsCase,
    concat!(
        "namespace a {\n",
        "  @extern(\"legacy.go:Find\")\n",
        "  fn legacy();\n",
        "  fn f() {\n",
        "    legacy();\n",
        "  }\n",
        "}\n",
    ),
    &[("WIRE_REQ20", "legacy();\n  }")],
    |program| { body: body_of(&program, "a.f") }
);

case!(
    ValidExportedCallsCases,
    ValidExportedCallsCase,
    concat!(
        "namespace a {\n",
        "  fn f() {\n",
        "    b.hidden();\n",
        "  }\n",
        "}\n",
        "namespace b {\n",
        "  fn hidden();\n",
        "}\n",
    ),
    &[("NS_REQ4", "b.hidden")],
    |program| { body: body_of(&program, "a.f") }
);

case!(
    ValidOwnCallsCases,
    ValidOwnCallsCase,
    concat!(
        "namespace a {\n",
        "  fn f(x: string) {\n",
        "    b.add(x);\n",
        "  }\n",
        "}\n",
        "namespace b {\n",
        "  state rows: list<string>;\n",
        "  effect fn add(x: string): effects rows.post;\n",
        "}\n",
    ),
    &[("NS_REQ5", "b.add")],
    |program| { body: body_of(&program, "a.f") }
);

case!(
    ValidOperationsCases,
    ValidOperationsCase,
    concat!(
        "namespace a {\n",
        "  state one: single<string>;\n",
        "  fn f(x: string) {\n",
        "    one.post(x);\n",
        "  }\n",
        "}\n",
    ),
    &[("STATE_REQ1", "one.post")],
    |program| { body: body_of(&program, "a.f") }
);

case!(
    ValidListWritesCases,
    ValidListWritesCase,
    concat!(
        "namespace a {\n",
        "  state own: list<string>;\n",
        "  fn f(x: string) {\n",
        "    own.put(x);\n",
        "  }\n",
        "}\n",
    ),
    &[("STATE_REQ6", "own.put")],
    |program| { body: body_of(&program, "a.f") }
);

case!(
    ValidCaughtCasesCases,
    ValidCaughtCasesCase,
    CAUGHT,
    &[("MATCH_REQ9", "catch (e")],
    |program| { found: Lint.caught_matches(&program, &op(&program, "a.f")).expect("caughtMatches") }
);

case!(
    ValidDisjointThrowsCases,
    ValidDisjointThrowsCase,
    DISJOINT,
    &[("DISJ_REQ1", "disjoint {")],
    |program| { found: Lint.disjoints(&program, &op(&program, "a.f")).expect("disjoints") }
);

case!(
    ValidDisjointReadsCases,
    ValidDisjointReadsCase,
    concat!(
        "namespace a {\n",
        "  model Order { id: string; }\n",
        "  state orders: list<Order>;\n",
        "  effect fn touch(order: Order): effects orders.put;\n",
        "  read fn all(): Order[] reads orders;\n",
        "  fn takeAll(xs: Order[]);\n",
        "  fn f(a: Order) {\n",
        "    disjoint {\n",
        "      touch(a);\n",
        "      {\n",
        "        val xs = all();\n",
        "        takeAll(xs);\n",
        "      }\n",
        "    }\n",
        "  }\n",
        "}\n",
    ),
    &[("DISJ_REQ2", "disjoint {")],
    |program| { found: Lint.disjoints(&program, &op(&program, "a.f")).expect("disjoints") }
);

case!(
    ValidDisjointRowsCases,
    ValidDisjointRowsCase,
    concat!(
        "namespace a {\n",
        "  model Order { id: string; }\n",
        "  state orders: list<Order>;\n",
        "  effect fn touch(order: Order): effects orders.put;\n",
        "  fn f(a: Order) {\n",
        "    disjoint {\n",
        "      touch(a);\n",
        "      touch(a);\n",
        "    }\n",
        "  }\n",
        "}\n",
    ),
    &[("DISJ_REQ3", "disjoint {")],
    |program| { found: Lint.disjoints(&program, &op(&program, "a.f")).expect("disjoints") }
);

// ---- 材料を求める葉 ----

impl OpHeadCases for Cases {
    fn ok(&self) -> OpHeadCase {
        const CONTENT: &str = concat!(
            "namespace a {\n",
            "  state s: single<string>;\n",
            "  state l: list<string>;\n",
            "  effect fn put(x: string): effects s.put;\n",
            "  read fn first(): string? reads l;\n",
            "  exception E;\n",
            "  decorator fn quiet(): catches E ignores;\n",
            "  decorator fn doing(...targets: any effect): effects targets;\n",
            "  fn leaf(): throws E;\n",
            "  @quiet\n",
            "  @doing(put)\n",
            "  fn f(x: string): string? reads first effects s.put {\n",
            "    leaf();\n",
            "    s.put(x);\n",
            "    return first();\n",
            "  }\n",
            "}\n",
        );
        let program = program(CONTENT);
        OpHeadCase {
            unit: op(&program, "a.f"),
            found: Lint.cycles(&program).expect("cycles"),
            program,
            then: then(|got: &Got<Head>| {
                let material = value(got);
                assert_eq!(material.unit.name, "a.f");
                assert_eq!(material.namespace, "a");
                assert!(!material.partial);
                assert!(material.inferring);
                let direct = DirectUse {
                    state: "a.s".to_string(),
                    shape: StateShape::Single,
                    operation: Operation::Put,
                };
                assert_eq!(material.direct, vec![direct]);
                assert_eq!(material.reads, vec!["a.l"]);
                assert_eq!(material.applied.len(), 2, "{:?}", material.applied);
                let quiet = &material.applied[0];
                assert_eq!(quiet.span.start, head(CONTENT, "@quiet"));
                assert_eq!(quiet.text, "@quiet");
                assert_eq!(quiet.decorator, "a.quiet");
                assert!(quiet.effects.is_empty() && quiet.halts.is_empty());
                assert!(quiet.reads.is_empty() && quiet.unreachable.is_empty());
                let caught = CaughtException {
                    mode: CatchMode::Ignores,
                    exception: "a.E".to_string(),
                };
                assert_eq!(quiet.catches, vec![caught]);
                assert!(quiet.ignoring);
                assert!(!quiet.trailing && !quiet.quiet);
                let doing = &material.applied[1];
                assert_eq!(doing.decorator, "a.doing");
                let owners: Vec<&str> = doing
                    .effects
                    .iter()
                    .map(|effect| effect.namespace.as_str())
                    .collect();
                assert_eq!(owners, ["a"]);
                assert!(doing.catches.is_empty() && !doing.ignoring);
            }),
        }
    }
}

/// いちばん外のブロックの、文の種類。
fn statements(body: &Body) -> Vec<StatementKind> {
    assert_eq!(body.blocks.len(), 1, "{:?}", body.blocks);
    assert_eq!(body.blocks[0].kind, BlockKind::Outer);
    let statements = body.blocks[0].statements.iter();
    statements.map(|each| each.kind.clone()).collect()
}

impl OpBodyCases for Cases {
    fn ok(&self) -> OpBodyCase {
        const CONTENT: &str = concat!(
            "namespace a {\n",
            "  fn leaf(): string;\n",
            "  fn take(x: string);\n",
            "  fn f(p: string): string {\n",
            "    val x = leaf();\n",
            "    take(p);\n",
            "    return x;\n",
            "  }\n",
            "}\n",
        );
        let program = program(CONTENT);
        OpBodyCase {
            unit: op(&program, "a.f"),
            program,
            then: then(|got: &Got<Body>| {
                let body = value(got);
                assert_eq!(body.unit, UnitKind::Op);
                assert_eq!(body.name, "a.f");
                assert_eq!(body.span.start, head(CONTENT, "fn f"));
                assert!(body.valued && !body.extern_);
                let kinds = [
                    StatementKind::Val,
                    StatementKind::Call,
                    StatementKind::Return,
                ];
                assert_eq!(statements(body), kinds);
                assert_eq!(body.declared.len(), 1, "{:?}", body.declared);
                assert_eq!(body.declared[0].name, "x");
                assert_eq!(body.declared[0].kind, NameKind::Val);
                assert_eq!(body.declared[0].shadows, None);
                assert_eq!(body.vals.len(), 1, "{:?}", body.vals);
                assert_eq!(body.vals[0].name, "x");
                assert!(!body.vals[0].empty && body.vals[0].read);
                assert!(body.entries.is_empty() && body.early_reads.is_empty());
                assert_eq!(body.calls.len(), 2, "{:?}", body.calls);
                assert!(body.calls.iter().all(|call| !call.foreign));
                assert!(body.arm_throws.is_empty());
                assert_eq!(body.nesting, 0);
            }),
        }
    }
}

impl ExceptionBodyCases for Cases {
    fn ok(&self) -> ExceptionBodyCase {
        let program = program(concat!(
            "namespace a {\n",
            "  model Body { note: string; }\n",
            "  exception Early(note: string): Body {\n",
            "    return { note: note };\n",
            "  }\n",
            "}\n",
        ));
        ExceptionBodyCase {
            unit: exception(&program, "a.Early"),
            program,
            then: then(|got: &Got<Body>| {
                let body = value(got);
                assert_eq!(body.unit, UnitKind::Exception);
                assert_eq!(body.name, "a.Early");
                assert!(body.valued);
                assert_eq!(statements(body), [StatementKind::Return]);
            }),
        }
    }
}

impl DecoratorBodyCases for Cases {
    fn ok(&self) -> DecoratorBodyCase {
        let program = program(concat!(
            "namespace a {\n",
            "  fn note();\n",
            "  decorator fn around(next: fn) {\n",
            "    note();\n",
            "    next();\n",
            "  }\n",
            "}\n",
        ));
        DecoratorBodyCase {
            unit: decorator(&program, "a.around"),
            program,
            then: then(|got: &Got<Body>| {
                let body = value(got);
                assert_eq!(body.unit, UnitKind::Decorator);
                assert_eq!(body.name, "a.around");
                assert!(!body.valued);
                assert_eq!(statements(body), [StatementKind::Call, StatementKind::Call]);
                assert_eq!(body.calls.len(), 1, "{:?}", body.calls);
            }),
        }
    }
}

impl CyclesCases for Cases {
    fn ok(&self) -> CyclesCase {
        CyclesCase {
            program: program(concat!(
                "namespace a {\n",
                "  fn leaf();\n",
                "  fn first() {\n",
                "    second();\n",
                "  }\n",
                "  fn second() {\n",
                "    first();\n",
                "    leaf();\n",
                "  }\n",
                "  fn alone() {\n",
                "    alone();\n",
                "  }\n",
                "}\n",
            )),
            then: then(|got: &Got<Vec<Cycle>>| {
                let mut found: Vec<Vec<String>> =
                    value(got).iter().map(|cycle| cycle.ops.clone()).collect();
                found.sort();
                assert_eq!(found, [vec!["a.alone"], vec!["a.first", "a.second"]]);
            }),
        }
    }
}

impl CaughtMatchesCases for Cases {
    fn ok(&self) -> CaughtMatchesCase {
        let program = program(CAUGHT);
        CaughtMatchesCase {
            unit: op(&program, "a.f"),
            program,
            then: then(|got: &Got<Vec<CaughtMatch>>| {
                let found = value(got);
                assert_eq!(found.len(), 1, "{found:?}");
                assert_eq!(found[0].classify, "a.Failure");
                assert_eq!(found[0].unclassified, ["a.Broken"]);
            }),
        }
    }
}

impl DisjointsCases for Cases {
    fn ok(&self) -> DisjointsCase {
        let program = program(DISJOINT);
        DisjointsCase {
            unit: op(&program, "a.f"),
            program,
            then: then(|got: &Got<Vec<Disjointed>>| {
                let found = value(got);
                assert_eq!(found.len(), 1, "{found:?}");
                assert_eq!(found[0].span.start, head(DISJOINT, "disjoint {"));
                assert_eq!(found[0].loop_, None);
                let arms = &found[0].arms;
                assert_eq!(arms.len(), 2, "{arms:?}");
                assert!(arms[0].throwing && !arms[0].effectful);
                assert!(arms[0].written.is_empty());
                assert!(!arms[1].throwing && arms[1].effectful);
                assert_eq!(arms[1].written.len(), 1, "{:?}", arms[1].written);
                assert_eq!(arms[1].written[0].state, "a.orders");
                assert!(arms[1].written[0].listed);
                assert_eq!(arms[1].written[0].writes.len(), 1);
                assert!(arms[1].written[0].writes[0].row.is_some());
            }),
        }
    }
}

// ---- 段の葉 ----

/// 段 `declared` の、宣言一つの判定。
const DECLARED: &[&str] = &[
    "validNaming",
    "validExported",
    "validExportedArguments",
    "validRepeats",
    "validCarriedCalls",
];

/// 段 `classified` の、分類一つの判定。
const CLASSIFIED: &[&str] = &["validCaseNames", "validCaseCount", "validBareCases"];

/// 段 `decorated` の、デコレータ一つの判定。
const DECORATED: &[&str] = &[
    "validNetThrows",
    "validNoReturn",
    "validBodyClauses",
    "validHint",
    "validDecoratorThrowsOnce",
    "validDecoratorRelationKind",
];

/// 段 `stated` の、効果一つの判定。
const STATED_EFFECT: &[&str] = &[
    "validTargetOperation",
    "validRowForm",
    "validEffectThrowsOnce",
];

/// 段 `signed` の、op 一つの判定。
const SIGNED: &[&str] = &[
    "validCarriedEffects",
    "validCarriedReads",
    "validEffectOperations",
    "validDeclaredEffects",
    "validDeclaredReads",
    "validThrowsOnce",
    "validRelationHolder",
    "validRelationKind",
    "validIgnores",
    "validRecovery",
    "validCatches",
    "validSingleCatch",
    "validDecoratorReach",
    "validNeverWrap",
    "validValueWrap",
];

/// 段 `wired` の、op 一つの判定。
const WIRED_OP: &[&str] = &[
    "validReturns",
    "validValNames",
    "validValCount",
    "validAcyclic",
    "validValsRead",
    "validNeverPlace",
    "validAssignedReads",
    "validAssignTargets",
    "validEmptyVals",
    "validReturnBlocks",
    "validCollectTargets",
    "validNesting",
    "validExternCalls",
    "validExportedCalls",
    "validOwnCalls",
    "validOperations",
    "validListWrites",
];

/// 段 `wired` の、例外一つの判定。
const WIRED_EXCEPTION: &[&str] = &[
    "validReturns",
    "validValNames",
    "validValsRead",
    "validAssignedReads",
    "validAssignTargets",
    "validEmptyVals",
    "validReturnBlocks",
    "validExceptionBody",
    "validExceptionMatches",
];

/// 段 `wired` の、本体を持つ `decorator fn` 一つの判定。
const WIRED_DECORATOR: &[&str] = &[
    "validReturns",
    "validValNames",
    "validValsRead",
    "validNeverPlace",
    "validAssignedReads",
    "validAssignTargets",
    "validEmptyVals",
    "validReturnBlocks",
    "validCollectTargets",
    "validNesting",
    "validExportedCalls",
    "validOwnCalls",
    "validOperations",
    "validListWrites",
];

/// 段 `branched` の、op 一つの判定。
const BRANCHED: &[&str] = &[
    "validCaughtCases",
    "validDisjointThrows",
    "validDisjointReads",
    "validDisjointRows",
];

impl DeclaredCases for Cases {
    fn ok(&self) -> DeclaredCase {
        let (told, ops) = answering();
        DeclaredCase {
            calls: Box::new(ops),
            program: program(concat!(
                "namespace a {\n",
                "  model M { id: string; }\n",
                "  fn f();\n",
                "}\n",
                "namespace b {\n",
                "  fn g();\n",
                "}\n",
            )),
            then: then(move |got: &Got<Vec<LintError>>| {
                assert_eq!(
                    answered(value(got)),
                    [DECLARED, DECLARED, DECLARED].concat()
                );
                let asked = told.valid_naming.calls();
                let units: Vec<&str> = asked.iter().map(|(_, unit)| name_of(unit)).collect();
                assert_eq!(units, ["a.M", "a.f", "b.g"]);
            }),
        }
    }
}

impl ClassifiedCases for Cases {
    fn ok(&self) -> ClassifiedCase {
        let (told, ops) = answering();
        ClassifiedCase {
            calls: Box::new(ops),
            program: program(concat!(
                "namespace a {\n",
                "  model M { id: string; }\n",
                "  classify K of M { One; }\n",
                "  classify L of M { Two; }\n",
                "}\n",
            )),
            then: then(move |got: &Got<Vec<LintError>>| {
                assert_eq!(answered(value(got)), [CLASSIFIED, CLASSIFIED].concat());
                let asked = told.valid_case_names.calls();
                let units: Vec<&str> = asked.iter().map(|(unit,)| unit.name.as_str()).collect();
                assert_eq!(units, ["a.K", "a.L"]);
            }),
        }
    }
}

impl DecoratedCases for Cases {
    fn ok(&self) -> DecoratedCase {
        let (told, ops) = answering();
        DecoratedCase {
            calls: Box::new(ops),
            program: program(concat!(
                "namespace a {\n",
                "  fn f();\n",
                "  decorator fn d();\n",
                "  decorator fn e();\n",
                "}\n",
            )),
            then: then(move |got: &Got<Vec<LintError>>| {
                assert_eq!(answered(value(got)), [DECORATED, DECORATED].concat());
                let asked = told.valid_net_throws.calls();
                let units: Vec<&str> = asked.iter().map(|(unit,)| unit.name.as_str()).collect();
                assert_eq!(units, ["a.d", "a.e"]);
            }),
        }
    }
}

impl StatedCases for Cases {
    fn ok(&self) -> StatedCase {
        let (told, ops) = answering();
        StatedCase {
            calls: Box::new(ops),
            program: program(concat!(
                "namespace a {\n",
                "  state s: single<string>;\n",
                "  bind s to a.*;\n",
                "  effect fn put(x: string): effects s.put;\n",
                "  state l: list<string>;\n",
                "}\n",
            )),
            then: then(move |got: &Got<Vec<LintError>>| {
                let want = [
                    &["validElement"],
                    STATED_EFFECT,
                    &["validElement"],
                    &["validBindShape"],
                ];
                assert_eq!(answered(value(got)), want.concat());
                let asked = told.valid_element.calls();
                let states: Vec<&str> = asked.iter().map(|(unit,)| unit.name.as_str()).collect();
                assert_eq!(states, ["a.s", "a.l"]);
                let asked = told.valid_row_form.calls();
                let effects: Vec<&str> = asked.iter().map(|(_, unit)| unit.name.as_str()).collect();
                assert_eq!(effects, ["a.put"]);
                let asked = told.valid_bind_shape.calls();
                let binds: Vec<&str> = asked.iter().map(|(_, unit)| unit.state.as_str()).collect();
                assert_eq!(binds, ["a.s"]);
            }),
        }
    }
}

impl SignedCases for Cases {
    fn ok(&self) -> SignedCase {
        let (told, ops) = answering();
        SignedCase {
            calls: Box::new(ops),
            program: program(concat!(
                "namespace a {\n",
                "  model M { id: string; }\n",
                "  fn f();\n",
                "  fn g();\n",
                "}\n",
            )),
            then: then(move |got: &Got<Vec<LintError>>| {
                assert_eq!(answered(value(got)), [SIGNED, SIGNED].concat());
                let asked = told.valid_ignores.calls();
                let units: Vec<&str> = asked
                    .iter()
                    .map(|(head,)| head.unit.name.as_str())
                    .collect();
                assert_eq!(units, ["a.f", "a.g"]);
            }),
        }
    }
}

impl WiredCases for Cases {
    fn ok(&self) -> WiredCase {
        let (told, ops) = answering();
        WiredCase {
            calls: Box::new(ops),
            program: program(concat!(
                "namespace a {\n",
                "  model Body { note: string; }\n",
                "  fn f();\n",
                "  exception Plain(note: string): Body {\n",
                "    return { note: note };\n",
                "  }\n",
                "  decorator fn bare();\n",
                "  decorator fn around(next: fn) {\n",
                "    next();\n",
                "  }\n",
                "  exception Bodiless;\n",
                "}\n",
            )),
            limits: Limits {
                max_bindings: 5,
                max_nesting: 3,
            },
            then: then(move |got: &Got<Vec<LintError>>| {
                let want = [WIRED_OP, WIRED_EXCEPTION, WIRED_DECORATOR, WIRED_EXCEPTION];
                assert_eq!(answered(value(got)), want.concat());
                let asked = told.valid_returns.calls();
                let units: Vec<&str> = asked.iter().map(|(body,)| body.name.as_str()).collect();
                assert_eq!(units, ["a.f", "a.Plain", "a.around", "a.Bodiless"]);
                let limits = Limits {
                    max_bindings: 5,
                    max_nesting: 3,
                };
                let counted = told.valid_val_count.calls();
                assert!(counted.iter().all(|(_, given)| *given == limits));
                let nested = told.valid_nesting.calls();
                assert!(nested.iter().all(|(_, given)| *given == limits));
            }),
        }
    }
}

impl BranchedCases for Cases {
    fn ok(&self) -> BranchedCase {
        let (told, ops) = answering();
        BranchedCase {
            calls: Box::new(ops),
            program: program(concat!(
                "namespace a {\n",
                "  model M { id: string; }\n",
                "  fn f();\n",
                "  fn g();\n",
                "}\n",
            )),
            then: then(move |got: &Got<Vec<LintError>>| {
                assert_eq!(answered(value(got)), [BRANCHED, BRANCHED].concat());
                let asked = told.caught_matches.calls();
                let units: Vec<&str> = asked.iter().map(|(_, unit)| unit.name.as_str()).collect();
                assert_eq!(units, ["a.f", "a.g"]);
            }),
        }
    }
}

// ---- 段 `targeted` ----

/// 名前空間 `a` の宣言、フィールド、ケース、op に、本体のない、`@hint` でないデコレータを、一つずつ付けた仕様。
const TARGETED: &str = concat!(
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
fn attached(program: &Program) -> Vec<Attached> {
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

impl LeafCases for Cases {
    fn attachments(&self) -> &dyn AttachmentsCases {
        self
    }
    fn valid_supported(&self) -> &dyn ValidSupportedCases {
        self
    }
    fn valid_interpreted(&self) -> &dyn ValidInterpretedCases {
        self
    }
    fn targeted(&self) -> &dyn TargetedCases {
        self
    }
    fn valid_naming(&self) -> &dyn ValidNamingCases {
        self
    }
    fn valid_exported(&self) -> &dyn ValidExportedCases {
        self
    }
    fn valid_exported_arguments(&self) -> &dyn ValidExportedArgumentsCases {
        self
    }
    fn valid_repeats(&self) -> &dyn ValidRepeatsCases {
        self
    }
    fn valid_carried_calls(&self) -> &dyn ValidCarriedCallsCases {
        self
    }
    fn declared(&self) -> &dyn DeclaredCases {
        self
    }
    fn valid_case_names(&self) -> &dyn ValidCaseNamesCases {
        self
    }
    fn valid_case_count(&self) -> &dyn ValidCaseCountCases {
        self
    }
    fn valid_bare_cases(&self) -> &dyn ValidBareCasesCases {
        self
    }
    fn classified(&self) -> &dyn ClassifiedCases {
        self
    }
    fn valid_net_throws(&self) -> &dyn ValidNetThrowsCases {
        self
    }
    fn valid_no_return(&self) -> &dyn ValidNoReturnCases {
        self
    }
    fn valid_body_clauses(&self) -> &dyn ValidBodyClausesCases {
        self
    }
    fn valid_hint(&self) -> &dyn ValidHintCases {
        self
    }
    fn valid_decorator_throws_once(&self) -> &dyn ValidDecoratorThrowsOnceCases {
        self
    }
    fn valid_decorator_relation_kind(&self) -> &dyn ValidDecoratorRelationKindCases {
        self
    }
    fn decorated(&self) -> &dyn DecoratedCases {
        self
    }
    fn valid_element(&self) -> &dyn ValidElementCases {
        self
    }
    fn valid_target_operation(&self) -> &dyn ValidTargetOperationCases {
        self
    }
    fn valid_row_form(&self) -> &dyn ValidRowFormCases {
        self
    }
    fn valid_effect_throws_once(&self) -> &dyn ValidEffectThrowsOnceCases {
        self
    }
    fn valid_bind_shape(&self) -> &dyn ValidBindShapeCases {
        self
    }
    fn stated(&self) -> &dyn StatedCases {
        self
    }
    fn op_head(&self) -> &dyn OpHeadCases {
        self
    }
    fn valid_carried_effects(&self) -> &dyn ValidCarriedEffectsCases {
        self
    }
    fn valid_carried_reads(&self) -> &dyn ValidCarriedReadsCases {
        self
    }
    fn valid_effect_operations(&self) -> &dyn ValidEffectOperationsCases {
        self
    }
    fn valid_declared_effects(&self) -> &dyn ValidDeclaredEffectsCases {
        self
    }
    fn valid_declared_reads(&self) -> &dyn ValidDeclaredReadsCases {
        self
    }
    fn valid_throws_once(&self) -> &dyn ValidThrowsOnceCases {
        self
    }
    fn valid_relation_holder(&self) -> &dyn ValidRelationHolderCases {
        self
    }
    fn valid_relation_kind(&self) -> &dyn ValidRelationKindCases {
        self
    }
    fn valid_ignores(&self) -> &dyn ValidIgnoresCases {
        self
    }
    fn valid_recovery(&self) -> &dyn ValidRecoveryCases {
        self
    }
    fn valid_catches(&self) -> &dyn ValidCatchesCases {
        self
    }
    fn valid_single_catch(&self) -> &dyn ValidSingleCatchCases {
        self
    }
    fn valid_decorator_reach(&self) -> &dyn ValidDecoratorReachCases {
        self
    }
    fn valid_never_wrap(&self) -> &dyn ValidNeverWrapCases {
        self
    }
    fn valid_value_wrap(&self) -> &dyn ValidValueWrapCases {
        self
    }
    fn signed(&self) -> &dyn SignedCases {
        self
    }
    fn op_body(&self) -> &dyn OpBodyCases {
        self
    }
    fn exception_body(&self) -> &dyn ExceptionBodyCases {
        self
    }
    fn decorator_body(&self) -> &dyn DecoratorBodyCases {
        self
    }
    fn cycles(&self) -> &dyn CyclesCases {
        self
    }
    fn valid_returns(&self) -> &dyn ValidReturnsCases {
        self
    }
    fn valid_val_names(&self) -> &dyn ValidValNamesCases {
        self
    }
    fn valid_val_count(&self) -> &dyn ValidValCountCases {
        self
    }
    fn valid_acyclic(&self) -> &dyn ValidAcyclicCases {
        self
    }
    fn valid_vals_read(&self) -> &dyn ValidValsReadCases {
        self
    }
    fn valid_never_place(&self) -> &dyn ValidNeverPlaceCases {
        self
    }
    fn valid_assigned_reads(&self) -> &dyn ValidAssignedReadsCases {
        self
    }
    fn valid_assign_targets(&self) -> &dyn ValidAssignTargetsCases {
        self
    }
    fn valid_empty_vals(&self) -> &dyn ValidEmptyValsCases {
        self
    }
    fn valid_return_blocks(&self) -> &dyn ValidReturnBlocksCases {
        self
    }
    fn valid_collect_targets(&self) -> &dyn ValidCollectTargetsCases {
        self
    }
    fn valid_exception_body(&self) -> &dyn ValidExceptionBodyCases {
        self
    }
    fn valid_exception_matches(&self) -> &dyn ValidExceptionMatchesCases {
        self
    }
    fn valid_nesting(&self) -> &dyn ValidNestingCases {
        self
    }
    fn valid_extern_calls(&self) -> &dyn ValidExternCallsCases {
        self
    }
    fn valid_exported_calls(&self) -> &dyn ValidExportedCallsCases {
        self
    }
    fn valid_own_calls(&self) -> &dyn ValidOwnCallsCases {
        self
    }
    fn valid_operations(&self) -> &dyn ValidOperationsCases {
        self
    }
    fn valid_list_writes(&self) -> &dyn ValidListWritesCases {
        self
    }
    fn wired(&self) -> &dyn WiredCases {
        self
    }
    fn caught_matches(&self) -> &dyn CaughtMatchesCases {
        self
    }
    fn disjoints(&self) -> &dyn DisjointsCases {
        self
    }
    fn valid_caught_cases(&self) -> &dyn ValidCaughtCasesCases {
        self
    }
    fn valid_disjoint_throws(&self) -> &dyn ValidDisjointThrowsCases {
        self
    }
    fn valid_disjoint_reads(&self) -> &dyn ValidDisjointReadsCases {
        self
    }
    fn valid_disjoint_rows(&self) -> &dyn ValidDisjointRowsCases {
        self
    }
    fn branched(&self) -> &dyn BranchedCases {
        self
    }
    fn reported(&self) -> &dyn ReportedCases {
        self
    }
}

#[test]
fn leaves() {
    run_leaves(&Lint, &Cases);
}

impl RuleExamples for Cases {
    fn name_req1(&self) -> LintError {
        error_of("NAME_REQ1")
    }
    fn ns_req6(&self) -> LintError {
        error_of("NS_REQ6")
    }
    fn ns_req4(&self) -> LintError {
        error_of("NS_REQ4")
    }
    fn dec_req13(&self) -> LintError {
        error_of("DEC_REQ13")
    }
    fn dec_req28(&self) -> LintError {
        error_of("DEC_REQ28")
    }
    fn cls_req1(&self) -> LintError {
        error_of("CLS_REQ1")
    }
    fn cls_req2(&self) -> LintError {
        error_of("CLS_REQ2")
    }
    fn cls_req9(&self) -> LintError {
        error_of("CLS_REQ9")
    }
    fn dec_req6(&self) -> LintError {
        error_of("DEC_REQ6")
    }
    fn dec_req17(&self) -> LintError {
        error_of("DEC_REQ17")
    }
    fn dec_req18(&self) -> LintError {
        error_of("DEC_REQ18")
    }
    fn dec_req22(&self) -> LintError {
        error_of("DEC_REQ22")
    }
    fn rel_req1(&self) -> LintError {
        error_of("REL_REQ1")
    }
    fn rel_req4(&self) -> LintError {
        error_of("REL_REQ4")
    }
    fn state_req3(&self) -> LintError {
        error_of("STATE_REQ3")
    }
    fn state_req1(&self) -> LintError {
        error_of("STATE_REQ1")
    }
    fn state_req8(&self) -> LintError {
        error_of("STATE_REQ8")
    }
    fn bind_req6(&self) -> LintError {
        error_of("BIND_REQ6")
    }
    fn state_req2(&self) -> LintError {
        error_of("STATE_REQ2")
    }
    fn reads_req1(&self) -> LintError {
        error_of("READS_REQ1")
    }
    fn eff_req2(&self) -> LintError {
        error_of("EFF_REQ2")
    }
    fn reads_req2(&self) -> LintError {
        error_of("READS_REQ2")
    }
    fn rel_req2(&self) -> LintError {
        error_of("REL_REQ2")
    }
    fn dec_req4(&self) -> LintError {
        error_of("DEC_REQ4")
    }
    fn dec_req5(&self) -> LintError {
        error_of("DEC_REQ5")
    }
    fn dec_req14(&self) -> LintError {
        error_of("DEC_REQ14")
    }
    fn dec_req29(&self) -> LintError {
        error_of("DEC_REQ29")
    }
    fn dec_req20(&self) -> LintError {
        error_of("DEC_REQ20")
    }
    fn dec_req21(&self) -> LintError {
        error_of("DEC_REQ21")
    }
    fn dec_req23(&self) -> LintError {
        error_of("DEC_REQ23")
    }
    fn wire_req3(&self) -> LintError {
        error_of("WIRE_REQ3")
    }
    fn wire_req4(&self) -> LintError {
        error_of("WIRE_REQ4")
    }
    fn wire_req6(&self) -> LintError {
        error_of("WIRE_REQ6")
    }
    fn wire_req7(&self) -> LintError {
        error_of("WIRE_REQ7")
    }
    fn wire_req8(&self) -> LintError {
        error_of("WIRE_REQ8")
    }
    fn wire_req9(&self) -> LintError {
        error_of("WIRE_REQ9")
    }
    fn wire_req10(&self) -> LintError {
        error_of("WIRE_REQ10")
    }
    fn wire_req11(&self) -> LintError {
        error_of("WIRE_REQ11")
    }
    fn wire_req12(&self) -> LintError {
        error_of("WIRE_REQ12")
    }
    fn wire_req13(&self) -> LintError {
        error_of("WIRE_REQ13")
    }
    fn wire_req14(&self) -> LintError {
        error_of("WIRE_REQ14")
    }
    fn wire_req17(&self) -> LintError {
        error_of("WIRE_REQ17")
    }
    fn wire_req18(&self) -> LintError {
        error_of("WIRE_REQ18")
    }
    fn wire_req20(&self) -> LintError {
        error_of("WIRE_REQ20")
    }
    fn wire_req21(&self) -> LintError {
        error_of("WIRE_REQ21")
    }
    fn ns_req5(&self) -> LintError {
        error_of("NS_REQ5")
    }
    fn state_req6(&self) -> LintError {
        error_of("STATE_REQ6")
    }
    fn match_req9(&self) -> LintError {
        error_of("MATCH_REQ9")
    }
    fn disj_req1(&self) -> LintError {
        error_of("DISJ_REQ1")
    }
    fn disj_req2(&self) -> LintError {
        error_of("DISJ_REQ2")
    }
    fn disj_req3(&self) -> LintError {
        error_of("DISJ_REQ3")
    }
    fn cfg_req2(&self) -> LintError {
        error_of("CFG_REQ2")
    }
    fn cfg_req19(&self) -> LintError {
        error_of("CFG_REQ19")
    }
}

#[test]
fn rules() {
    run_rule(&Lint, &Cases);
}
