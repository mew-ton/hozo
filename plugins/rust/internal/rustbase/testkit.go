package rustbase

import (
	"github.com/mew-ton/hozo/plugins/rust/rustlang"

	"sort"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

const (
	fileTestLeaves   = "leaves.rs"
	fileTestClassify = "classify.rs"
	fileTestSeams    = "seams.rs"
	fileTestFakes    = "fakes.rs"
)

type testResult struct {
	name, method, exception string
}

// testResults は OK と throws 例外（未登録例外・`$param:` 除く）のテスト結果一覧を返す（RUST_REQ12）。
func (e *emitter) testResults(clauses []ir.ThrowsClause, withOK bool) []testResult {
	var out []testResult
	if withOK {
		out = append(out, testResult{name: "OK"})
	}
	seen := map[string]bool{}
	count := map[string]int{}
	if withOK {
		count["OK"] = 1
	}
	for _, c := range clauses {
		for _, x := range c.Exceptions {
			if strings.HasPrefix(x, "$param:") || seen[x] || e.lookup(x) == nil {
				continue
			}
			seen[x] = true
			name := e.typeName(x)
			count[name]++
			out = append(out, testResult{name: name, exception: x})
		}
	}
	for i := range out {
		if out[i].exception != "" && count[out[i].name] > 1 {
			prefix := ""
			for _, seg := range strings.Split(e.declNS[out[i].exception], ".") {
				prefix += rustlang.TypeForm(seg)
			}
			out[i].name = prefix + out[i].name
		}
		out[i].method = rustlang.Ident(out[i].name)
	}
	return out
}

type leafTest struct {
	op      *ir.Op
	method  string // Leaves のメソッドの名前（= LeafCases のメソッドの名前）
	typ     string // <Op>
	results []testResult
	fields  []string // <Op>Case の、引数ごとのフィールドの名前（Op.params の順）
	refined *ir.Classify
	ct      ir.CaseType
}

func (e *emitter) refinedReturn(o *ir.Op) (ir.CaseType, *ir.Classify) {
	ct, isCase := o.Returns.(ir.CaseType)
	if !isCase {
		return ct, nil
	}
	cl, ok := ir.As[ir.Classify](e.lookup(ct.Classify))
	if !ok || cl.DecidedBy != ir.DecidedPredicate || cl.SubjectType() == nil {
		return ct, nil
	}
	return ct, cl
}

func (e *emitter) leafTests() []leafTest {
	var out []leafTest
	for _, o := range e.leaves() {
		lt := leafTest{op: o, method: rustlang.Ident(short(o.Name)), typ: rustlang.TypeForm(short(o.Name)), results: e.testResults(o.Throws, true)}
		for _, p := range o.Params {
			field := rustlang.Ident(p.Name)
			if field == "then" {
				field += "_"
			}
			lt.fields = append(lt.fields, field)
		}
		lt.ct, lt.refined = e.refinedReturn(o)
		out = append(out, lt)
	}
	return out
}

type leafPredicate struct {
	classify *ir.Classify
	param    string
}

// leafPredicates は run_leaves が受け取る戻り値検証用の述語分類引数一覧を返す。
func (e *emitter) leafPredicates(tests []leafTest) []leafPredicate {
	seen := map[string]*ir.Classify{}
	var fqns []string
	for _, lt := range tests {
		if lt.refined != nil && seen[lt.refined.Name] == nil {
			seen[lt.refined.Name] = lt.refined
			fqns = append(fqns, lt.refined.Name)
		}
	}
	sort.Strings(fqns)
	taken := map[string]bool{"leaves": true, "c": true, "s": true, "k": true, "got": true, "v": true}
	var out []leafPredicate
	for _, fqn := range fqns {
		param := rustlang.Ident(short(fqn))
		for taken[param] {
			param += "_"
		}
		taken[param] = true
		out = append(out, leafPredicate{classify: seen[fqn], param: param})
	}
	return out
}

func (e *emitter) classifyTests() []*ir.Classify {
	var out []*ir.Classify
	for _, c := range e.predicateClassifies() {
		if _, ofStates := c.SubjectStates(); !ofStates && c.SubjectType() != nil {
			out = append(out, c)
		}
	}
	return out
}

func runName(c *ir.Classify) string {
	return "run_" + strings.TrimPrefix(rustlang.ClassifyFunc(c.Name), "classify_")
}

type seamCatch struct {
	exception string
	mode      ir.CatchMode
	name      string // ラベルの <例外の名前>
}

type seamTest struct {
	op      *ir.Op
	seam    seam
	dec     *ir.Decorator
	results []testResult
	catches []seamCatch
	throws  []string // デコレータが投げうる例外（受けるケースの確かめ）
}

type seamTestSet struct {
	tests      []seamTest
	decorators []string            // 対象のデコレータの FQN（最初に出てくる継ぎ目の順）
	calls      []*ir.Op            // <Op>Call を持つ op（宣言順）
	callFields map[string][]string // op の FQN → <Op>Call の、引数ごとのフィールドの名前
	caught     []string            // 人が値を書く、受けさせる例外の FQN（最初に出てくる継ぎ目の順）
}

func hasValue(o *ir.Op) bool { return o.Returns != nil && !ir.IsNever(o.Returns) }

func (e *emitter) seamTests() *seamTestSet {
	set := &seamTestSet{callFields: map[string][]string{}}
	seenDec, seenCaught, seenCall := map[string]bool{}, map[string]bool{}, map[string]bool{}
	for _, o := range e.ops {
		if ir.IsNever(o.Returns) {
			continue
		}
		for _, sm := range e.seamsOf(o) {
			d, ok := e.opDecorator(sm.decorator)
			if !ok {
				e.errorf(codeInternal, sm.decorator, "継ぎ目のデコレータ %s が Program にない（生成器の不具合）", sm.decorator)
				continue
			}
			st := seamTest{op: o, seam: sm, dec: d, results: e.testResults(d.Throws, true)}
			st.catches, st.throws = e.seamCatches(o, sm.decorator, d)
			set.tests = append(set.tests, st)
			if !seenDec[sm.decorator] {
				seenDec[sm.decorator] = true
				set.decorators = append(set.decorators, sm.decorator)
			}
			if !seenCall[o.Name] {
				seenCall[o.Name] = true
				var fields []string
				for _, p := range o.Params {
					field := rustlang.Ident(p.Name)
					if field == "returns" {
						field += "_"
					}
					fields = append(fields, field)
				}
				set.callFields[o.Name] = fields
				if len(fields) > 0 || hasValue(o) {
					set.calls = append(set.calls, o)
				}
			}
			for _, c := range st.catches {
				if x, ok := ir.As[ir.Exception](e.lookup(c.exception)); ok && len(x.Params) > 0 && !seenCaught[c.exception] {
					seenCaught[c.exception] = true
					set.caught = append(set.caught, c.exception)
				}
			}
		}
	}
	return set
}

func seamRelation(d *ir.Decorator, x string) string {
	prevents, keeps := false, false
	for _, c := range d.Throws {
		for _, y := range c.Exceptions {
			if y != x {
				continue
			}
			for _, r := range c.Relations {
				switch r.Kind {
				case ir.Prevents:
					prevents = true
				case ir.Keeps:
					keeps = true
				}
			}
		}
	}
	switch {
	case prevents && !keeps:
		return "prevents"
	case keeps && !prevents:
		return "keeps"
	}
	return ""
}

func argTargets(v ir.ArgValue) []string {
	var out []string
	switch x := v.(type) {
	case ir.RefValue:
		if !strings.HasPrefix(x.Target, "$param:") {
			out = append(out, x.Target)
		}
	case ir.RefsValue:
		for _, t := range x.Targets {
			if !strings.HasPrefix(t, "$param:") {
				out = append(out, t)
			}
		}
	case ir.ListValue:
		for _, item := range x.Items {
			out = append(out, argTargets(item)...)
		}
	}
	return out
}
