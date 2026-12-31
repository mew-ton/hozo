package tsbase

import (
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// goldenFixtures は、出力をゴールデンと比べる入力（testdata/<名前>/）と、それが確かめる要求。
var goldenFixtures = []struct {
	name string
	reqs []string
}{
	{name: "types", reqs: []string{"TS_REQ2", "TS_REQ3", "TS_REQ6", "TS_REQ7"}},
	{name: "unions", reqs: []string{"TS_REQ6", "TS_REQ7"}},
	{name: "browser", reqs: []string{"TS_REQ8", "TS_REQ6", "TS_REQ7", "TS_REQ15"}},
	{name: "ops", reqs: []string{"TS_REQ10", "TS_REQ11", "TS_REQ12", "TS_REQ25"}},
	{name: "wiring", reqs: []string{"TS_REQ13", "TS_REQ14", "TS_REQ15", "TS_REQ16"}},
	{name: "match", reqs: []string{"TS_REQ17", "TS_REQ18"}},
	{name: "classify", reqs: []string{"TS_REQ19", "TS_REQ20", "TS_REQ21"}},
	{name: "entry", reqs: []string{"TS_REQ22"}},
	{name: "seams", reqs: []string{"TS_REQ23"}},
	{name: "wraps", reqs: []string{"TS_REQ24"}},
	{name: "callwraps", reqs: []string{"TS_REQ24", "TS_REQ11"}},
	{name: "tests", reqs: []string{"TS_REQ26", "TS_REQ27", "TS_REQ28", "TS_REQ29"}},
	{name: "seamtests", reqs: []string{"TS_REQ30"}},
	{name: "ambient", reqs: []string{"TS_REQ1", "TS_REQ6", "TS_REQ7", "TS_REQ15"}},
}

func TestGolden(t *testing.T) {
	for _, f := range goldenFixtures {
		t.Run(f.name, func(t *testing.T) {
			files, diags := emitViews(t, loadViews(t, f.name))
			for _, d := range diags {
				t.Errorf("診断 %s（%s）: %s", d.Code, ir.Val(d.At), d.Message)
			}
			compareTree(t, f.name, files)
		})
	}
}
