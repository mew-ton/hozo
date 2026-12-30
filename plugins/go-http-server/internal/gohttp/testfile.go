package gohttp

import (
	"fmt"
	"sort"
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/go/golang"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// TestFileName はテストパッケージに出力するファイル名（GO_REQ2）。
const TestFileName = "http.go"

// テストパッケージに足す固定公開識別子（GOHTTP_REQ4）。
const (
	casesName = "HTTPCases" // 入口のケースのまとめ。入口ごとの口は <Op>HTTPCases、ケース一つは <Op>HTTPCase
	runName   = "RunHTTP"   // 走らせる関数
)

// testBodyNames はテスト http.go 内で固定使用するため import 名から除外する識別子。
var testBodyNames = []string{"t", "c", "k", "f", "cases", "send", "force", "call", "res", "got", "method", "path"}

type group struct {
	name, exception string
	status          bool
	code            int64
	sources         []source
}

type source struct {
	golang.ThrowSource
	made   bool
	method string
}

type entry struct {
	op     *ir.Op
	routes []*route
	hasOK  bool // 正常のケースがある（never を返す op には、ない）
	hasBad bool // op を呼ぶ前の失敗のケースがある
	groups []group
	caught []caught
}

type caught struct {
	name string
	source
}

type humanCase struct{ name, comment string }

func (e *entry) human() []humanCase {
	var out []humanCase
	if e.hasOK {
		out = append(out, humanCase{"OK", "OK は、正常に終わるケース: 成功の応答。"})
	}
	if e.hasBad {
		out = append(out, humanCase{"BadRequest", "BadRequest は、op を呼ぶ前に、要求を断るケース: 400 と http.BadRequest。"})
	}
	for _, g := range e.groups {
		what := "500（@http.status を持たない例外は、中身を出さない）"
		if g.status {
			what = strconv.FormatInt(g.code, 10)
		}
		for _, s := range g.sources {
			if s.made {
				continue
			}
			if s.Kind == ir.SourceUnknown {
				out = append(out, humanCase{s.method, s.method + " は、例外 " + g.exception + " を投げるケース: " + what + "。"})
				continue
			}
			out = append(out, humanCase{s.method, s.method + " は、例外 " + g.exception + " を、" + s.Label + " が投げるケース: " + what + "。"})
		}
	}
	for _, c := range e.caught {
		if !c.made {
			out = append(out, humanCase{c.method, c.method + " は、" + c.Label + " が投げた例外 " + c.Exception + " を、流れの中で受けて、正常に終わるケース: 成功の応答。"})
		}
	}
	return out
}

func (e *entry) method() string { return golang.MethodName(e.op.Name) }

func (e *entry) model() *ir.Model { return e.routes[0].model }

func (e *entry) inputs() []input { return e.routes[0].inputs }

func (e *entry) hasValue() bool { return e.op.Returns != nil && !ir.IsNever(e.op.Returns) }

func (g *generator) entries(routes []route) []entry {
	var out []entry
	for i := range routes {
		r := &routes[i]
		if n := len(out); n > 0 && out[n-1].op == r.op {
			out[n-1].routes = append(out[n-1].routes, r)
			continue
		}
		out = append(out, entry{op: r.op, routes: []*route{r}})
	}
	for i := range out {
		g.tests(&out[i])
	}
	return out
}

// tests は入口 e に必要なケース（正常・前段失敗・各例外発生元・捕捉経路）を構築する（GOHTTP_REQ4）。
func (g *generator) tests(e *entry) {
	count := map[string]int{}
	if !ir.IsNever(e.op.Returns) {
		e.hasOK = true
		count["OK"]++
	}
	for _, in := range e.inputs() {
		if in.place == inBody || in.required {
			e.hasBad = true
			count["BadRequest"]++
			break
		}
	}
	sources := golang.ThrowSources(g.view, g.kit, e.op.Name)
	seen := map[string]bool{}
	for _, fqn := range e.op.Signature.Exceptions {
		x, ok := ir.As[ir.Exception](g.p.Lookup(fqn))
		if !ok || seen[fqn] {
			continue
		}
		seen[fqn] = true
		gr := group{name: golang.TypeName(fqn, g.declNS[fqn]), exception: fqn}
		gr.code, gr.status = statusOf(x)
		for _, s := range sources {
			if s.Exception == fqn {
				// 自動生成できるのは正常ケースが存在し、差し替え手順があるなら Fakes があるときのみ
				made := s.Made && e.hasOK && (len(s.Steps) == 0 || g.kit.HasFakes())
				gr.sources = append(gr.sources, source{ThrowSource: s, made: made})
			}
		}
		count[gr.name]++
		e.groups = append(e.groups, gr)
	}
	for i := range e.groups {
		gr := &e.groups[i]
		if count[gr.name] > 1 {
			var prefix string
			for _, seg := range strings.Split(g.declNS[gr.exception], ".") {
				prefix += golang.Capitalize(seg)
			}
			gr.name = prefix + gr.name
		}
		for j := range gr.sources {
			gr.sources[j].method = gr.name + gr.sources[j].Ident
		}
	}
	if e.hasOK {
		list := golang.CaughtSources(g.view, g.kit, e.op.Name)
		names := map[string]string{} // 例外の名前 → FQN（当たるかを見る）
		clash := map[string]bool{}
		for _, s := range list {
			name := golang.TypeName(s.Exception, g.declNS[s.Exception])
			if prev, ok := names[name]; ok && prev != s.Exception {
				clash[name] = true
			}
			names[name] = s.Exception
		}
		for _, s := range list {
			name := golang.TypeName(s.Exception, g.declNS[s.Exception])
			if clash[name] {
				var prefix string
				for _, seg := range strings.Split(g.declNS[s.Exception], ".") {
					prefix += golang.Capitalize(seg)
				}
				name = prefix + name
			}
			made := s.Made && (len(s.Steps) == 0 || g.kit.HasFakes())
			e.caught = append(e.caught, caught{name: name, source: source{ThrowSource: s, made: made, method: "Caught" + name + s.Ident}})
		}
		// 同一例外名の出どころを初出順のグループにまとめる
		first := map[string]int{}
		for i, c := range e.caught {
			if _, ok := first[c.name]; !ok {
				first[c.name] = i
			}
		}
		sort.SliceStable(e.caught, func(i, j int) bool { return first[e.caught[i].name] < first[e.caught[j].name] })
	}
}

func statusOf(x *ir.Exception) (int64, bool) {
	for i := range x.Decorators {
		app := &x.Decorators[i]
		if app.Decorator != httpStatus {
			continue
		}
		if l, ok := argLiteral(app, "code"); ok {
			if n, ok := l.(ir.IntLiteral); ok {
				return n.Value, true
			}
		}
	}
	return 0, false
}

// inputField は `<Op>HTTPCase` の入力フィールド名を返す（Given / Request / Then 衝突時は `_` 付与）。
func inputField(e *entry) string {
	name := golang.FieldName(e.op.Params[0].Name)
	switch name {
	case "Given", "Request", "Then":
		return name + "_"
	}
	return name
}

// checkTestNames はテストパッケージの公開識別子・メソッド名衝突を検査する（GOHTTP_REQ14）。
func (g *generator) checkTestNames(entries []entry) {
	type owner struct{ what, decl string }
	taken := map[string]owner{}
	for _, n := range golang.PublicTestNames(g.view) {
		if _, dup := taken[n.Name]; !dup {
			taken[n.Name] = owner{"基底 go の、" + n.What, n.Decl}
		}
	}
	add := func(name, what, decl string) {
		prev, dup := taken[name]
		if !dup {
			taken[name] = owner{what, decl}
			return
		}
		at := decl
		if at == "" {
			at = prev.decl
		}
		g.errorf(codeHTTPTestName, at, "%s が、%s と当たる（どちらも、テストのパッケージの名前 %s。直すのは仕様の名前）", what, prev.what, name)
	}
	add(casesName, TranspilerName+" の、入口のケースのまとめ "+casesName, "")
	add(runName, TranspilerName+" の、入口のケースを走らせる "+runName, "")
	for i := range entries {
		e := &entries[i]
		m := e.method()
		add(m+casesName, TranspilerName+" の、op "+e.op.Name+" のケースの口 "+m+casesName, e.op.Name)
		add(m+"HTTPCase", TranspilerName+" の、op "+e.op.Name+" のケース "+m+"HTTPCase", e.op.Name)
		groups := map[string]string{}
		for _, gr := range e.groups {
			if prev, dup := groups[gr.name]; dup {
				g.errorf(codeHTTPTestName, e.op.Name, "op %s の、例外 %s の名前 %s が、例外 %s の名前と当たる（名前空間を前に付けても、同じ名前。直すのは仕様の名前）",
					e.op.Name, gr.exception, gr.name, prev)
				continue
			}
			groups[gr.name] = gr.exception
		}
		methods := map[string]bool{}
		for _, h := range e.human() {
			if methods[h.name] {
				g.errorf(codeHTTPTestName, e.op.Name, "op %s のケースの口 %s%s の、メソッドの名前 %s が、二つのケースで当たる（直すのは仕様の名前）",
					e.op.Name, m, casesName, h.name)
				continue
			}
			methods[h.name] = true
		}
	}
}

// checkTestDir はテストパッケージのディレクトリ衝突を検査する（基底が GO_REQ18 を出す場合は重複報告しない: GOHTTP_REQ15）。
func (g *generator) checkTestDir(entries []entry) {
	if g.layout == nil || len(golang.PublicTestNames(g.view)) > 0 {
		return
	}
	child := g.view.Viewer + "." + g.layout.TestName
	for _, c := range g.view.Namespaces[child] {
		if int(c.Index) != int(g.view.Config.Index) {
			continue
		}
		g.errorf(codeHTTPTestDir, entries[0].op.Name, "名前空間 %s は、インテグレーションテストの口を、テストのパッケージ %s に置くが、同じ単位（%d 番目の [[emit]]）が出力する子の名前空間 %s の出力先と重なる",
			g.view.Viewer, g.layout.TestDir, int(c.Index), child)
		return
	}
}

type testFile struct {
	g  *generator
	im *golang.Imports
	// renamed は固定名パッケージが別名化された際の記録（生成器不具合検出用）。
	renamed []string
}

func (f *testFile) use(path string) string {
	want := helperPackages[path]
	if got := f.im.Add(path, want); got != want {
		f.renamed = append(f.renamed, fmt.Sprintf("%s が %s になった", path, got))
	}
	return want
}
