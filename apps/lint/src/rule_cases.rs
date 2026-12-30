use super::*;

/// 誤りのコードが、規則のケース名か。
pub(super) fn coded(error: &LintError, rule: Rule) -> Result<bool, Error> {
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
    fn dec_req30(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::DecReq30)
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
    fn wire_req3(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::WireReq3)
    }
    fn wire_req4(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::WireReq4)
    }
    fn wire_req6(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::WireReq6)
    }
    fn wire_req7(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::WireReq7)
    }
    fn wire_req8(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::WireReq8)
    }
    fn wire_req9(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::WireReq9)
    }
    fn wire_req10(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::WireReq10)
    }
    fn wire_req11(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::WireReq11)
    }
    fn wire_req12(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::WireReq12)
    }
    fn wire_req13(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::WireReq13)
    }
    fn wire_req14(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::WireReq14)
    }
    fn wire_req17(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::WireReq17)
    }
    fn wire_req18(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::WireReq18)
    }
    fn wire_req20(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::WireReq20)
    }
    fn wire_req21(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::WireReq21)
    }
    fn ns_req5(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::NsReq5)
    }
    fn state_req6(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::StateReq6)
    }
    fn match_req9(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::MatchReq9)
    }
    fn disj_req1(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::DisjReq1)
    }
    fn disj_req2(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::DisjReq2)
    }
    fn disj_req3(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::DisjReq3)
    }
    fn cfg_req2(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::CfgReq2)
    }
    fn cfg_req19(&self, v: &LintError) -> Result<bool, Error> {
        coded(v, Rule::CfgReq19)
    }
}

/// 誤り一つ。
pub(super) fn error(rule: Rule, at: &hozo_ir::generated::Span, message: String) -> LintError {
    LintError {
        code: rule.name().to_string(),
        at: at.clone(),
        message,
    }
}
