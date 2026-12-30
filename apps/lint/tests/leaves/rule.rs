use super::*;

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
    fn dec_req30(&self) -> LintError {
        error_of("DEC_REQ30")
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
