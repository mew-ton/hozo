package tests

import (
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/hozotest"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// diagnosticsNamespace は、本体の規則を、要求の分類のケースと、断り方の例外として持つ名前空間。
const diagnosticsNamespace = "hozo.diagnostics"

// ruleClass は、言語と設定の規則の分類。規則の例を持つのは、この分類のケース。
const ruleClass = "Rule"

var requirementNameRE = regexp.MustCompile(`^[A-Z]+_REQ[1-9][0-9]*$`)

type specRequirement struct {
	id      string
	class   string
	retired bool
}

// refs は、デコレータの適用が、引数 param（空なら、どの引数でも）に持つケースの FQN。
func refs(app ir.Application, param string) []string {
	var out []string
	for _, a := range app.Args {
		if param != "" && a.Param != param {
			continue
		}
		values := []ir.ArgValue{a.Value}
		if l, ok := a.Value.(ir.ListValue); ok {
			values = l.Items
		}
		for _, value := range values {
			if v, ok := value.(ir.CaseValue); ok {
				out = append(out, v.Classify+"."+v.Case)
			}
		}
	}
	return out
}

// specRequirements は、言語の仕様から、要求のケースを宣言順に返し、書き方の決まりに反する所を problems に返す:
// ケースの名前は <接頭語>_REQ<番号> で、分類をまたいで重ならない。例外は @prd.satisfies と @error を一つずつ持ち、
// 二つは同じケースを指す。一つのケースを指す例外は一つまでで、なくした要求を指す例外はない。
func specRequirements(t *testing.T) (list []specRequirement, problems []string) {
	t.Helper()
	views := hozotest.Views(t, filepath.Join("..", "plugins", "language"), hozotest.Options{})
	var decls []ir.Decl
	for _, ns := range views[0].Program.Namespaces {
		if ns.Name == diagnosticsNamespace {
			decls = append(decls, ns.Decls...)
		}
	}
	pointed := map[string]bool{}
	for _, d := range decls {
		e, ok := ir.As[ir.Exception](d)
		if !ok {
			continue
		}
		var satisfies, errs []string
		for _, app := range e.Decorators {
			switch app.Decorator {
			case "prd.satisfies":
				satisfies = append(satisfies, refs(app, "")...)
			case "error":
				errs = append(errs, refs(app, "requirement")...)
			}
		}
		if len(satisfies) != 1 || len(errs) != 1 || satisfies[0] != errs[0] {
			problems = append(problems, "例外 "+e.Name+" は、@prd.satisfies と @error を一つずつ持ち、同じ要求のケースを指す（今は @prd.satisfies "+strings.Join(satisfies, ",")+"、@error "+strings.Join(errs, ",")+"）")
			continue
		}
		if pointed[errs[0]] {
			problems = append(problems, errs[0]+" を指す例外が、二つある（"+e.Name+"）")
		}
		pointed[errs[0]] = true
	}
	classOf := map[string]string{}
	used := map[string]bool{}
	for _, d := range decls {
		c, ok := ir.As[ir.Classify](d)
		if !ok {
			continue
		}
		class := strings.TrimPrefix(c.Name, diagnosticsNamespace+".")
		for _, cs := range c.Cases {
			r := specRequirement{id: cs.Name, class: class}
			for _, app := range cs.Decorators {
				r.retired = r.retired || app.Decorator == "prd.retired"
			}
			if !requirementNameRE.MatchString(cs.Name) {
				problems = append(problems, class+"."+cs.Name+" は、要求のケースの名前の形（<接頭語>_REQ<番号>）でない")
			}
			fqn := c.Name + "." + cs.Name
			if pointed[fqn] {
				used[fqn] = true
				if r.retired {
					problems = append(problems, class+"."+cs.Name+" は、なくした要求（@prd.retired）なのに、それを指す例外がある")
				}
			}
			if prev, dup := classOf[r.id]; dup {
				problems = append(problems, r.id+" が、二つの分類にある（"+prev+" と "+class+"）")
			}
			classOf[r.id] = class
			list = append(list, r)
		}
	}
	for fqn := range pointed {
		if !used[fqn] {
			problems = append(problems, "例外が指す "+fqn+" は、"+diagnosticsNamespace+" の要求のケースにない")
		}
	}
	sort.Strings(problems)
	return list, problems
}

// notTestable は、規則の例を持たない規則と、その理由: 診断を出さないか、.hozo と hozo.toml だけでは起こせない。
// 文法で閉じる規則は、構文エラーの例を持つので、ここに入れない。
var notTestable = map[string]string{
	"PAGE_REQ1":   "語彙 browser.page のプラグインが確かめる",
	"PAGE_REQ2":   "語彙 browser.page のプラグインが確かめる",
	"NS_REQ2":     "正規化。診断なし",
	"EFF_REQ1":    "効果の計算。診断なし",
	"THROWS_REQ2": "例外の計算。診断なし。REL_REQ3 の ok の例が確かめる",
	"DEC_REQ9":    "正規化。診断なし",
	"DEC_REQ10":   "例外の計算。診断なし。DOC_REQ1 の external の例が確かめる",
	"BIND_REQ3":   "呼び出しの計算。診断なし。BIND_REQ4 の ok の例が確かめる",
	"CFG_REQ6":    "単位の対象の手続き。診断なし。CFG_REQ4 と CFG_REQ10 の例が確かめる",
	"TYPE_REQ2":   "DEC_REQ1 が断る",
	"MATCH_REQ5":  "WIRE_REQ2 が断る",
	"CFG_REQ1":    "書き出すファイルの衝突は、プラグインの答えでしか起きない",
}

// TestDiagnosticRequirements は、仕様の要求のケースと例外が、書き方の決まりに沿うことを確かめる。
func TestDiagnosticRequirements(t *testing.T) {
	list, problems := specRequirements(t)
	if len(list) == 0 {
		t.Fatal("名前空間 " + diagnosticsNamespace + " から、ケースを一つも拾えなかった")
	}
	for _, p := range problems {
		t.Error(p)
	}
}

// TestRulesCoverSpec は、仕様の分類 Rule の、なくしていないケースのどれにも、規則の例のディレクトリがあること
// （notTestable を除く）と、規則の例のディレクトリの名前が、その分類のケースにあることを確かめる。
func TestRulesCoverSpec(t *testing.T) {
	list, _ := specRequirements(t)
	live, all := map[string]bool{}, map[string]bool{"SYN_REQ3": true} // SYN_REQ3 は、構文エラーの例
	for _, r := range list {
		if r.class != ruleClass {
			continue
		}
		all[r.id] = true
		live[r.id] = !r.retired
	}
	rulesDir := filepath.Join("..", "apps", "lint", "tests", "rules")
	entries, err := os.ReadDir(rulesDir)
	if err != nil {
		t.Fatal(err)
	}
	dirs := map[string]bool{}
	for _, e := range entries {
		if !e.IsDir() || e.Name() == "plugins" {
			continue
		}
		id, _, extra := strings.Cut(e.Name(), ".")
		dirs[id] = true
		if _, err := os.Stat(filepath.Join(rulesDir, id)); extra && err != nil {
			t.Errorf("apps/lint/tests/rules/%s があるのに apps/lint/tests/rules/%s がない", e.Name(), id)
		}
		if !all[id] {
			t.Errorf("apps/lint/tests/rules/%s は、仕様の分類 %s にない規則", e.Name(), ruleClass)
		}
	}
	for id, alive := range live {
		_, excluded := notTestable[id]
		switch {
		case !alive:
		case excluded && dirs[id]:
			t.Errorf("%s は notTestable にあるのに apps/lint/tests/rules/%s がある。どちらかを直す", id, id)
		case !excluded && !dirs[id]:
			t.Errorf("仕様の規則 %s に apps/lint/tests/rules のディレクトリがない", id)
		}
	}
	for id := range notTestable {
		if !live[id] {
			t.Errorf("notTestable の %s は、仕様の分類 %s の、なくしていないケースにない", id, ruleClass)
		}
	}
}
