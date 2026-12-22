//! リンター: IR を読み、規則に反する所を、診断にして返す。

use std::rc::Rc;

use hozo_common::generated::Diagnostic;
use hozo_ir::generated::{Bind, Classify, Decl, Decorator, Effect, Program, State};
use hozo_runtime::Error;

use generated::{
    ClassifiedCalls, DeclaredCalls, DecoratedCalls, LintError, Rule, Setting, StatedCalls,
};

#[rustfmt::skip]
pub mod generated;

mod carried;
mod classified;
mod declared;
mod decorated;
mod exported;
mod find;
mod naming;
mod repeats;
mod reported;
mod stated;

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
