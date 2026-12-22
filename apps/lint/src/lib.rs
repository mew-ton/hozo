//! リンター: IR を読み、規則に反する所を、診断にして返す。

use std::rc::Rc;

use hozo_common::generated::Diagnostic;
use hozo_ir::generated::{Bind, Classify, Decl, Decorator, Effect, Op, Program, State};
use hozo_runtime::Error;

use generated::{
    ClassifiedCalls, DeclaredCalls, DecoratedCalls, LintError, Rule, Setting, SignedCalls,
    StatedCalls,
};

#[rustfmt::skip]
pub mod generated;

mod carried;
mod classified;
mod cycles;
mod declared;
mod decorated;
mod exported;
mod find;
mod naming;
mod repeats;
mod reported;
mod signed;
mod stated;
mod walk;

/// 葉の実装。
pub struct Lint;

impl generated::Leaves for Lint {
    fn valid_naming(&self, program: &Program, unit: &Decl) -> Result<Vec<LintError>, Error> {
        Ok(naming::misnamed(program, unit))
    }

    fn valid_exported(&self, program: &Program, unit: &Decl) -> Result<Vec<LintError>, Error> {
        Ok(exported::unexported(program, unit))
    }

    fn valid_exported_arguments(
        &self,
        program: &Program,
        unit: &Decl,
    ) -> Result<Vec<LintError>, Error> {
        Ok(exported::hidden_arguments(program, unit))
    }

    fn valid_repeats(&self, program: &Program, unit: &Decl) -> Result<Vec<LintError>, Error> {
        Ok(repeats::repeated(program, unit))
    }

    fn valid_carried_calls(&self, program: &Program, unit: &Decl) -> Result<Vec<LintError>, Error> {
        Ok(carried::unfit(program, unit))
    }

    fn declared(
        &self,
        calls: &dyn DeclaredCalls,
        program: &Program,
    ) -> Result<Vec<LintError>, Error> {
        declared::declared(calls, program)
    }

    fn valid_case_names(&self, _: &Program, unit: &Classify) -> Result<Vec<LintError>, Error> {
        Ok(classified::repeated(unit))
    }

    fn valid_case_count(&self, _: &Program, unit: &Classify) -> Result<Vec<LintError>, Error> {
        Ok(classified::empty(unit))
    }

    fn valid_bare_cases(&self, _: &Program, unit: &Classify) -> Result<Vec<LintError>, Error> {
        Ok(classified::typed(unit))
    }

    fn classified(
        &self,
        calls: &dyn ClassifiedCalls,
        program: &Program,
    ) -> Result<Vec<LintError>, Error> {
        classified::classified(calls, program)
    }

    fn valid_net_throws(&self, _: &Program, unit: &Decorator) -> Result<Vec<LintError>, Error> {
        Ok(decorated::cancelled(unit))
    }

    fn valid_no_return(&self, _: &Program, unit: &Decorator) -> Result<Vec<LintError>, Error> {
        Ok(decorated::returned(unit))
    }

    fn valid_body_clauses(&self, _: &Program, unit: &Decorator) -> Result<Vec<LintError>, Error> {
        Ok(decorated::caught_with_body(unit))
    }

    fn valid_hint(&self, _: &Program, unit: &Decorator) -> Result<Vec<LintError>, Error> {
        Ok(decorated::hinted(unit))
    }

    fn valid_decorator_throws_once(
        &self,
        _: &Program,
        unit: &Decorator,
    ) -> Result<Vec<LintError>, Error> {
        Ok(decorated::thrown_twice(unit))
    }

    fn valid_decorator_relation_kind(
        &self,
        _: &Program,
        unit: &Decorator,
    ) -> Result<Vec<LintError>, Error> {
        Ok(decorated::mixed_relations(unit))
    }

    fn decorated(
        &self,
        calls: &dyn DecoratedCalls,
        program: &Program,
    ) -> Result<Vec<LintError>, Error> {
        decorated::decorated(calls, program)
    }

    fn valid_element(&self, _: &Program, unit: &State) -> Result<Vec<LintError>, Error> {
        Ok(stated::optional_element(unit))
    }

    fn valid_target_operation(
        &self,
        program: &Program,
        unit: &Effect,
    ) -> Result<Vec<LintError>, Error> {
        Ok(stated::unshaped(program, unit))
    }

    fn valid_row_form(&self, program: &Program, unit: &Effect) -> Result<Vec<LintError>, Error> {
        Ok(stated::misformed(program, unit))
    }

    fn valid_effect_throws_once(
        &self,
        _: &Program,
        unit: &Effect,
    ) -> Result<Vec<LintError>, Error> {
        Ok(stated::thrown_twice(unit))
    }

    fn valid_bind_shape(&self, program: &Program, unit: &Bind) -> Result<Vec<LintError>, Error> {
        Ok(stated::listed(program, unit))
    }

    fn stated(&self, calls: &dyn StatedCalls, program: &Program) -> Result<Vec<LintError>, Error> {
        stated::stated(calls, program)
    }

    fn valid_carried_effects(&self, program: &Program, unit: &Op) -> Result<Vec<LintError>, Error> {
        Ok(signed::foreign_effects(program, unit))
    }

    fn valid_carried_reads(&self, program: &Program, unit: &Op) -> Result<Vec<LintError>, Error> {
        Ok(signed::foreign_reads(program, unit))
    }

    fn valid_effect_operations(
        &self,
        program: &Program,
        unit: &Op,
    ) -> Result<Vec<LintError>, Error> {
        Ok(signed::unshaped(program, unit))
    }

    fn valid_declared_effects(
        &self,
        program: &Program,
        unit: &Op,
    ) -> Result<Vec<LintError>, Error> {
        Ok(signed::extra_effects(program, unit))
    }

    fn valid_declared_reads(&self, program: &Program, unit: &Op) -> Result<Vec<LintError>, Error> {
        Ok(signed::extra_reads(program, unit))
    }

    fn valid_throws_once(&self, _: &Program, unit: &Op) -> Result<Vec<LintError>, Error> {
        Ok(signed::thrown_twice(unit))
    }

    fn valid_relation_holder(&self, _: &Program, unit: &Op) -> Result<Vec<LintError>, Error> {
        Ok(signed::unrelated(unit))
    }

    fn valid_relation_kind(&self, _: &Program, unit: &Op) -> Result<Vec<LintError>, Error> {
        Ok(signed::mixed_relations(unit))
    }

    fn valid_ignores(&self, program: &Program, unit: &Op) -> Result<Vec<LintError>, Error> {
        Ok(signed::ignoring(program, unit))
    }

    fn valid_recovery(&self, program: &Program, unit: &Op) -> Result<Vec<LintError>, Error> {
        Ok(signed::unknown_recovery(program, unit))
    }

    fn valid_catches(&self, program: &Program, unit: &Op) -> Result<Vec<LintError>, Error> {
        Ok(signed::unthrown(program, unit))
    }

    fn valid_single_catch(&self, program: &Program, unit: &Op) -> Result<Vec<LintError>, Error> {
        Ok(signed::caught_again(program, unit))
    }

    fn valid_decorator_reach(&self, program: &Program, unit: &Op) -> Result<Vec<LintError>, Error> {
        Ok(signed::unreachable(program, unit))
    }

    fn valid_never_wrap(&self, program: &Program, unit: &Op) -> Result<Vec<LintError>, Error> {
        Ok(signed::wrapped_never(program, unit))
    }

    fn valid_value_wrap(&self, program: &Program, unit: &Op) -> Result<Vec<LintError>, Error> {
        Ok(signed::wrapped_value(program, unit))
    }

    fn signed(&self, calls: &dyn SignedCalls, program: &Program) -> Result<Vec<LintError>, Error> {
        signed::signed(calls, program)
    }

    fn reported(
        &self,
        errors: &Vec<LintError>,
        settings: &Vec<Setting>,
    ) -> Result<Vec<Diagnostic>, Error> {
        Ok(reported::reported(errors, settings))
    }
}

/// 誤りのコードが、規則のケース名か。
fn coded(error: &LintError, rule: Rule) -> Result<bool, Error> {
    Ok(error.code == rule.name())
}

impl generated::RuleCases for Lint {
    fn name_req1(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::NameReq1)
    }
    fn ns_req6(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::NsReq6)
    }
    fn ns_req4(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::NsReq4)
    }
    fn dec_req13(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::DecReq13)
    }
    fn dec_req28(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::DecReq28)
    }
    fn cls_req1(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::ClsReq1)
    }
    fn cls_req2(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::ClsReq2)
    }
    fn cls_req9(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::ClsReq9)
    }
    fn dec_req6(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::DecReq6)
    }
    fn dec_req17(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::DecReq17)
    }
    fn dec_req18(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::DecReq18)
    }
    fn dec_req22(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::DecReq22)
    }
    fn rel_req1(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::RelReq1)
    }
    fn rel_req4(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::RelReq4)
    }
    fn state_req3(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::StateReq3)
    }
    fn state_req1(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::StateReq1)
    }
    fn state_req8(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::StateReq8)
    }
    fn bind_req6(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::BindReq6)
    }
    fn state_req2(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::StateReq2)
    }
    fn reads_req1(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::ReadsReq1)
    }
    fn eff_req2(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::EffReq2)
    }
    fn reads_req2(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::ReadsReq2)
    }
    fn rel_req2(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::RelReq2)
    }
    fn dec_req4(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::DecReq4)
    }
    fn dec_req5(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::DecReq5)
    }
    fn dec_req14(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::DecReq14)
    }
    fn dec_req29(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::DecReq29)
    }
    fn dec_req20(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::DecReq20)
    }
    fn dec_req21(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::DecReq21)
    }
    fn dec_req23(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::DecReq23)
    }
}

/// 誤り一つ。
fn error(rule: Rule, at: &hozo_ir::generated::Span, message: String) -> LintError {
    LintError {
        code: rule.name().to_string(),
        at: at.clone(),
        message,
    }
}

/// 葉の実装を持たせた、この名前空間の op。
pub fn ops() -> generated::Impl {
    generated::Impl::new(Rc::new(Lint))
}
