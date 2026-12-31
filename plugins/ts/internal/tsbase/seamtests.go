package tsbase

import (
	"slices"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/ts/tslang"
)

// seamTest は、テストを作るシーム一つ（TS_REQ30）: 付けた op と、デコレータ。
type seamTest struct {
	op  *ir.Op
	app ir.Application
	dec *ir.Decorator
}

// seamTests は、Seams のメソッドの並びの、テストを作るシームと、対象のデコレータの FQN（最初に出てくる順）。
func (e *emitter) seamTests(m *opsModel) ([]seamTest, []string) {
	var out []seamTest
	var decorators []string
	seen := map[string]bool{}
	for _, o := range m.ops {
		for _, l := range e.layers(o) {
			if l.dec != nil {
				continue
			}
			d, _ := ir.As[ir.Decorator](e.p.Lookup(l.app.Decorator))
			if !seen[d.Name] {
				seen[d.Name] = true
				decorators = append(decorators, d.Name)
			}
			if !isNever(o) {
				out = append(out, seamTest{op: o, app: l.app, dec: d})
			}
		}
	}
	return out, decorators
}

// seamResults は、デコレータ d の結果（契約 language.contracts.Base.DecoratorTests の「結果」）: 正常と、throws の例外（引数の名前で書いたものを除く）。
func (e *emitter) seamResults(d *ir.Decorator) []leafResult {
	var clause ir.ThrowsClause
	for _, c := range d.Throws {
		for _, x := range c.Exceptions {
			if !strings.HasPrefix(x, "$param:") {
				clause.Exceptions = append(clause.Exceptions, x)
			}
		}
	}
	return e.leafResults(&ir.Op{Throws: []ir.ThrowsClause{clause}})
}

// calledTimes は、例外 x の結果で、中身が呼ばれる回数（"0" か "1"。見ないなら空）: x の節の関係が prevents effects か、keeps effects か
// （一つの節が両方を持つ宣言は、言語の検査が断る）。
func calledTimes(d *ir.Decorator, x string) string {
	for _, c := range d.Throws {
		if !slices.Contains(c.Exceptions, x) {
			continue
		}
		for _, r := range c.Relations {
			switch r.Kind.(type) {
			case ir.RelationKindPrevents:
				return "0"
			case ir.RelationKindKeeps:
				return "1"
			}
		}
	}
	return ""
}

type seamCatch struct {
	exception string
	mode      ir.CatchMode
}

// argTargets は、デコレータの引数の値が渡した例外。
func argTargets(v ir.ArgValue) []string {
	switch x := v.(type) {
	case ir.RefValue:
		return []string{x.Target}
	case ir.RefsValue:
		return x.Targets
	case ir.ListValue:
		var out []string
		for _, item := range x.Items {
			out = append(out, argTargets(item)...)
		}
		return out
	}
	return nil
}

// seamCatches は、シーム s の受ける例外と、適用の引数を当てた後の、デコレータの throws の例外（契約の「受けるケース」）。
func (e *emitter) seamCatches(s seamTest) ([]seamCatch, []string) {
	var catches []seamCatch
	var throws []string
	seenCatch, seenThrow := map[string]bool{}, map[string]bool{}
	for _, app := range s.op.Decorators {
		if app.Decorator != s.app.Decorator {
			continue
		}
		subst := func(name string) []string {
			param, ok := strings.CutPrefix(name, "$param:")
			if !ok {
				return []string{name}
			}
			for _, a := range app.Args {
				if a.Param == param {
					return argTargets(a.Value)
				}
			}
			return nil
		}
		for _, c := range s.dec.Catches {
			for _, raw := range c.Exceptions {
				for _, x := range subst(raw) {
					if !seenCatch[x] {
						seenCatch[x] = true
						catches = append(catches, seamCatch{exception: x, mode: c.Mode})
					}
				}
			}
		}
		for _, c := range s.dec.Throws {
			for _, raw := range c.Exceptions {
				for _, x := range subst(raw) {
					if !seenThrow[x] {
						seenThrow[x] = true
						throws = append(throws, x)
					}
				}
			}
		}
	}
	return catches, throws
}

// zero は、型 t の零値の式（Types.TS_REQ7 の zero()）。
func (e *emitter) zero(t ir.Type, at string) string { return e.codec(t, at) + ".zero()" }

// newException は、例外 x の値を作る式: 省略可能でない引数ごとに、その型の零値。
func (e *emitter) newException(x, at string) string {
	ex, _ := ir.As[ir.Exception](e.p.Lookup(x))
	var args []string
	for _, p := range ex.Params {
		if _, optional := p.Type.(ir.OptionalType); optional {
			continue
		}
		prop := p.Name
		if errorProps[prop] {
			prop += "_"
		}
		args = append(args, prop+": "+e.zero(p.Type, at))
	}
	if len(args) == 0 {
		return "new " + e.ref(x, at) + "()"
	}
	return "new " + e.ref(x, at) + "({ " + strings.Join(args, ", ") + " })"
}

func (e *emitter) seamCases(decorators []string) string {
	var b strings.Builder
	b.WriteString("export interface " + tslang.SeamCasesIface + " {\n")
	for _, fqn := range decorators {
		d, _ := ir.As[ir.Decorator](e.p.Lookup(fqn))
		b.WriteString("  " + tslang.String(fqn) + ": {\n")
		for _, r := range e.seamResults(d) {
			b.WriteString("    " + r.name + ": () => " + tslang.SeamsIface + ";\n")
		}
		b.WriteString("  };\n")
	}
	return b.String() + "}\n"
}

// seamCall は、シーム s を、結果 result のケースの実装で、零値の引数と、フェイクの中身 body（中の文の並び）と一緒に呼ぶ式。ind は、式の行の字下げ。
func (e *emitter) seamCall(s seamTest, result string, body []string, ind string) string {
	head := "c[" + tslang.String(s.app.Decorator) + "]." + result + "()." + tslang.SeamMethod(s.op.Name, s.app.Decorator) + "("
	for _, p := range s.op.Params {
		head += e.zero(p.Type, s.op.Name) + ", "
	}
	if e.async[s.op.Name] {
		head += "async "
	}
	head += "() => {\n"
	for _, st := range body {
		head += ind + "  " + st + "\n"
	}
	return head + ind + "}"
}

func (e *emitter) runSeams(seams []seamTest) string {
	var b strings.Builder
	b.WriteString("export function " + tslang.RunSeamsFunc + "(c: " + tslang.SeamCasesIface + "): void {\n")
	for _, s := range seams {
		body := []string{"calls++;"}
		if s.op.Returns != nil {
			body = append(body, "return "+e.zero(s.op.Returns, s.op.Name)+";")
		}
		b.WriteString("  describe(" + tslang.String(s.op.Name+"@"+s.app.Decorator) + ", () => {\n")
		for _, r := range e.seamResults(s.dec) {
			b.WriteString("    test(" + tslang.String(r.name) + ", async () => {\n      let calls = 0;\n")
			call := e.seamCall(s, r.name, body, "      ")
			if r.exception == "" {
				b.WriteString("      await " + call + ");\n      $rt.expectCalls(1, calls);\n")
			} else {
				b.WriteString("      await $rt.expectThrown(" + tslang.String(r.exception) + ", " + e.ref(r.exception, s.op.Name) + ", () => " + call + "));\n")
				if n := calledTimes(s.dec, r.exception); n != "" {
					b.WriteString("      $rt.expectCalls(" + n + ", calls);\n")
				}
			}
			b.WriteString("    });\n")
		}
		b.WriteString(e.catchTests(s))
		b.WriteString("  });\n")
	}
	return b.String() + "}\n"
}

// catchTests は、シーム s の受けるケース（なければ空。TS_REQ30 の「受けるケース」）。
func (e *emitter) catchTests(s seamTest) string {
	catches, throws := e.seamCatches(s)
	if len(catches) == 0 {
		return ""
	}
	var clause ir.ThrowsClause
	for _, c := range catches {
		clause.Exceptions = append(clause.Exceptions, c.exception)
	}
	names := e.leafResults(&ir.Op{Throws: []ir.ThrowsClause{clause}})[1:]
	var b strings.Builder
	b.WriteString("    describe(\"catches\", () => {\n")
	for i, c := range catches {
		x := c.exception
		call := e.seamCall(s, "OK", []string{"calls++;", "throw " + e.newException(x, s.op.Name) + ";"}, "        ")
		b.WriteString("      test(" + tslang.String(names[i].name) + ", async () => {\n        let calls = 0;\n")
		_, recovers := c.mode.(ir.CatchModeRecovers)
		if _, ignores := c.mode.(ir.CatchModeIgnores); ignores || (recovers && len(throws) == 0) {
			b.WriteString("        await " + call + ");\n")
		} else {
			b.WriteString("        const got = await $rt.thrownBy(() => " + call + "));\n")
			if !slices.Contains(throws, x) {
				b.WriteString("        $rt.expectNotCaught(" + tslang.String(x) + ", " + e.ref(x, s.op.Name) + ", got);\n")
			}
			if recovers {
				want := make([]string, len(throws))
				for j, y := range throws {
					want[j] = "[" + tslang.String(y) + ", " + e.ref(y, s.op.Name) + "]"
				}
				b.WriteString("        $rt.expectAmong([" + strings.Join(want, ", ") + "], got);\n")
			}
		}
		b.WriteString("        $rt.expectCalls(1, calls);\n      });\n")
	}
	return b.String() + "    });\n"
}
