package tests

import (
	"regexp"
	"sort"
	"strings"
	"sync"
	"testing"

	"github.com/mew-ton/hozo/main/internal/project"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// このファイルは、本体の規則の持ち主（仕様の名前空間 hozo.diagnostics の、要求の分類のケースと、断り方の例外。
// plugins/language/spec/diagnostics.hozo と plugins/language/spec/diagnostics/ の下。書き方は plugins/language/spec/plugin-requirements.hozo「誤りは、要求に反した例外」）を
// 読む。main/tests/codes_test.go と main/tests/rules_test.go が、ここからエラーコードと重さを引く。

// diagnosticsNamespace は、本体の規則を、要求として持つ名前空間。
const diagnosticsNamespace = "hozo.diagnostics"

// specDiagnostic は、仕様の要求のケース一つ。
type specDiagnostic struct {
	// id はエラーコード: 要求のケースの名前（RES_REQ1）。
	id string
	// class は分類の名前（Rule か Hozoc）。
	class string
	// sev は重さ: "error" / "warning"（そのケースを指す例外の、デコレータ error の重さ）。例外を持たないケース（診断を出さない要求）は "—"。
	sev string
	// retired は、なくした要求（印 prd.retired）か。
	retired bool
}

var (
	specDiagnosticsOnce sync.Once
	specDiagnosticsList []specDiagnostic
	specDiagnosticsErr  string
)

// specDiagnostics は、plugins/language/ の仕様を読んで、hozo.diagnostics の要求の分類のケースを、宣言順に返す。途中で、書き方の決まりを確かめる:
// ケースの名前は <接頭語>_REQ<番号> の形で、分類をまたいで重ならない。例外は、どれも、デコレータ prd.satisfies と error を一つずつ持ち、
// 二つは、同じ要求のケースを指す。一つのケースを指す例外は、一つまで。
func specDiagnostics(t *testing.T) []specDiagnostic {
	t.Helper()
	specDiagnosticsOnce.Do(func() {
		p := project.Load("../../plugins/language", "", nil)
		if p.Sema == nil || p.Sema.Program == nil {
			specDiagnosticsErr = "plugins/language/ の仕様を読めない"
			return
		}
		var problems []string
		sevOf := map[string]string{} // 要求のケースの FQN → 重さ
		for _, ns := range p.Sema.Program.Namespaces {
			if ns.Name != diagnosticsNamespace {
				continue
			}
			for _, d := range ns.Decls {
				e, ok := ir.As[ir.Exception](d)
				if !ok {
					continue
				}
				var refs, errs []string
				sev := "error"
				for _, app := range e.Decorators {
					for _, a := range app.Args {
						values := []ir.ArgValue{a.Value}
						if l, ok := a.Value.(ir.ListValue); ok {
							values = l.Items
						}
						for _, value := range values {
							v, ok := value.(ir.CaseValue)
							if !ok {
								continue
							}
							switch {
							case app.Decorator == "prd.satisfies":
								refs = append(refs, v.Classify+"."+v.Case)
							case app.Decorator == "error" && a.Param == "requirement":
								errs = append(errs, v.Classify+"."+v.Case)
							case app.Decorator == "error" && a.Param == "severity" && v.Case == "Warning":
								sev = "warning"
							}
						}
					}
				}
				if len(refs) != 1 || len(errs) != 1 || refs[0] != errs[0] {
					problems = append(problems, "例外 "+e.Name+" は、@prd.satisfies と @error を一つずつ持ち、同じ要求のケースを指す（今は @prd.satisfies "+strings.Join(refs, ",")+"、@error "+strings.Join(errs, ",")+"）")
					continue
				}
				if _, dup := sevOf[errs[0]]; dup {
					problems = append(problems, errs[0]+" を指す例外が、二つある（"+e.Name+"）")
				}
				sevOf[errs[0]] = sev
			}
		}
		seen := map[string]string{}
		used := map[string]bool{}
		for _, ns := range p.Sema.Program.Namespaces {
			if ns.Name != diagnosticsNamespace {
				continue
			}
			for _, d := range ns.Decls {
				c, ok := ir.As[ir.Classify](d)
				if !ok {
					continue
				}
				class := strings.TrimPrefix(c.Name, diagnosticsNamespace+".")
				for _, cs := range c.Cases {
					sd := specDiagnostic{id: cs.Name, class: class, sev: "—"}
					for _, app := range cs.Decorators {
						sd.retired = sd.retired || app.Decorator == "prd.retired"
					}
					if !requirementNameRE.MatchString(cs.Name) {
						problems = append(problems, class+"."+cs.Name+" は、要求のケースの名前の形（<接頭語>_REQ<番号>）でない")
					}
					if sev, ok := sevOf[c.Name+"."+cs.Name]; ok {
						sd.sev = sev
						used[c.Name+"."+cs.Name] = true
					}
					if sd.retired && sd.sev != "—" {
						problems = append(problems, class+"."+cs.Name+" は、なくした要求（@prd.retired）なのに、それを指す例外がある")
					}
					if prev, dup := seen[sd.id]; dup {
						problems = append(problems, sd.id+" が、二つの分類にある（"+prev+" と "+sd.class+"）")
					}
					seen[sd.id] = sd.class
					specDiagnosticsList = append(specDiagnosticsList, sd)
				}
			}
		}
		for fqn := range sevOf {
			if !used[fqn] {
				problems = append(problems, "例外が指す "+fqn+" は、"+diagnosticsNamespace+" の要求のケースにない")
			}
		}
		if len(specDiagnosticsList) == 0 {
			problems = append(problems, "名前空間 "+diagnosticsNamespace+" から、ケースを一つも拾えなかった")
		}
		sort.Strings(problems)
		specDiagnosticsErr = strings.Join(problems, "\n")
	})
	if specDiagnosticsErr != "" {
		t.Fatal(specDiagnosticsErr)
	}
	return specDiagnosticsList
}

// requirementNameRE は、要求のケースの名前の形（plugins/language/spec/plugin-requirements.hozo「誤りは、要求に反した例外」）。
var requirementNameRE = regexp.MustCompile(`^[A-Z]+_REQ[1-9][0-9]*$`)

// TestDocsHaveNoDiagnosticTables は、文書（docs/）が、診断の条件と重さの表を持たないこと: 持ち主は、仕様のケース
// （決定 LANG_ADR109）で、文書に表を足せば、持ち主が二つになる。
func TestDocsHaveNoDiagnosticTables(t *testing.T) {
	_, noSeverity, withSeverity := docTables(t)
	for _, at := range append(withSeverity, noSeverity...) {
		t.Errorf("docs/%s に、診断の ID の表がある。条件と重さは、plugins/language/spec/diagnostics/ のケースに書く", at)
	}
}
