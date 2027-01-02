package pwgen

import (
	"bytes"
	"fmt"
	"slices"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/ts/tslang"
)

// uses は、フローと、@e2e.before でたどった先のフローの、受け取るフィクスチャ（PLAYWRIGHT_REQ4）。
func (g *generator) uses(pl *plan, befores map[string][]string, flow string) []string {
	actors := map[string]bool{}
	var walk func(f string, seen map[string]bool)
	walk = func(f string, seen map[string]bool) {
		if seen[f] {
			return
		}
		seen[f] = true
		for _, fs := range pl.flows {
			if fs.flow.Name != f {
				continue
			}
			for _, s := range fs.steps {
				actors[s.actor] = true
			}
		}
		for _, b := range befores[f] {
			walk(b, seen)
		}
	}
	walk(flow, map[string]bool{})
	var out []string
	for _, a := range pl.actors {
		if actors[a] {
			out = append(out, fixture(a))
		}
	}
	return out
}

// specFile は、テストのファイルと、テストの対応表の行（file は空）を作る（PLAYWRIGHT_REQ4・5）。
func (g *generator) specFile(pl *plan, befores map[string][]string) (string, []plugin.RequiredTest) {
	var b bytes.Buffer
	b.WriteString(header())
	prepared := map[string]bool{}
	for _, list := range befores {
		for _, f := range list {
			prepared[f] = true
		}
	}
	if len(prepared) > 0 {
		b.WriteString("import { type Fixtures, test } from \"./actors.js\";\n")
	} else {
		b.WriteString("import { test } from \"./actors.js\";\n")
	}
	names := make([]string, 0, len(pl.usecases))
	for n := range pl.usecases {
		names = append(names, last(n))
	}
	slices.Sort(names)
	if len(names) > 0 {
		fmt.Fprintf(&b, "import { %s } from \"./usecases.js\";\n", strings.Join(names, ", "))
	}
	if len(g.seeds) > 0 {
		b.WriteString("import { resetDatabase } from \"./database.js\";\n")
	}
	for _, c := range expected(pl) {
		cls, _ := ir.As[ir.Classify](g.p.Lookup(c))
		fmt.Fprintf(&b, "\nconst %s = {\n", last(c))
		if cls != nil {
			for _, k := range cls.Cases {
				fmt.Fprintf(&b, "  %s: %s,\n", k.Name, tslang.String(c+"."+k.Name))
			}
		}
		b.WriteString("} as const;\n")
	}
	if len(g.seeds) > 0 {
		b.WriteString("\ntest.describe.configure({ mode: \"default\" });\n")
	}
	line := func() int64 { return int64(bytes.Count(b.Bytes(), []byte("\n")) + 1) }
	var tests []plugin.RequiredTest
	for _, fs := range pl.flows {
		fmt.Fprintf(&b, "\ntest(%s, async ({ %s }) => {\n", tslang.String(fs.flow.Name), strings.Join(g.uses(pl, befores, fs.flow.Name), ", "))
		start := line()
		g.flowBody(&b, pl, befores, fs)
		tests = append(tests, plugin.RequiredTest{Name: fs.flow.Name, Lines: plugin.LineRange{Start: start, End: line() - 1}})
		b.WriteString("});\n")
	}
	for _, fs := range pl.flows {
		if !prepared[fs.flow.Name] {
			continue
		}
		uses := g.uses(pl, befores, fs.flow.Name)
		quoted := make([]string, len(uses))
		for i, u := range uses {
			quoted[i] = tslang.String(u)
		}
		fmt.Fprintf(&b, "\nasync function %s({ %s }: Pick<Fixtures, %s>): Promise<void> {\n", last(fs.flow.Name), strings.Join(uses, ", "), strings.Join(quoted, " | "))
		g.flowBody(&b, pl, befores, fs)
		b.WriteString("}\n")
	}
	return b.String(), tests
}

func (g *generator) flowBody(b *bytes.Buffer, pl *plan, befores map[string][]string, fs flowSteps) {
	if len(g.seeds) > 0 && has(fs.flow.Decorators, e2eReset) {
		b.WriteString("  await resetDatabase();\n")
	}
	for _, before := range befores[fs.flow.Name] {
		fmt.Fprintf(b, "  await %s({ %s });\n", last(before), strings.Join(g.uses(pl, befores, before), ", "))
	}
	for _, s := range fs.steps {
		b.WriteString("  ")
		if s.bind != "" {
			b.WriteString("const " + s.bind + " = ")
		}
		args := slices.Clone(s.args)
		if s.with != nil {
			args = append(args, tsRecord(*s.with))
		}
		fmt.Fprintf(b, "await %s.does(%s(%s)", fixture(s.actor), last(s.callee), strings.Join(args, ", "))
		if len(s.expect) > 0 {
			quoted := make([]string, len(s.expect))
			for i, e := range s.expect {
				quoted[i] = last(namespaceOf(e)) + "." + last(e)
			}
			fmt.Fprintf(b, ", { expect: [%s] }", strings.Join(quoted, ", "))
		}
		b.WriteString(");\n")
	}
}

// expected は、フローが @e2e.expect で名指す分類の FQN（辞書順）。テストのファイルは、分類ごとに、ケースの名前からケースの FQN を引く定数を持つ。
func expected(pl *plan) []string {
	var out []string
	for _, fs := range pl.flows {
		for _, s := range fs.steps {
			for _, e := range s.expect {
				out = append(out, namespaceOf(e))
			}
		}
	}
	slices.Sort(out)
	return slices.Compact(out)
}

// tsRecord は、@e2e.with のレコードを、TypeScript のオブジェクトのリテラルにする（項目の名前は、識別子なら、そのまま）。
func tsRecord(r ir.RecordValue) string {
	parts := make([]string, len(r.Fields))
	for i, f := range r.Fields {
		key := f.Name
		if !identifier(key) {
			key = tslang.String(key)
		}
		val, _ := jsonOf(f.Value)
		parts[i] = key + ": " + val
	}
	return "{ " + strings.Join(parts, ", ") + " }"
}

func identifier(s string) bool {
	for i, r := range s {
		if !(r == '_' || r == '$' || (r >= 'a' && r <= 'z') || (r >= 'A' && r <= 'Z') || (i > 0 && r >= '0' && r <= '9')) {
			return false
		}
	}
	return s != ""
}
