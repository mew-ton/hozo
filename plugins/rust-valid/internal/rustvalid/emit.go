package rustvalid

import (
	"errors"
	"fmt"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
	"github.com/mew-ton/hozo/plugins/rust/rustlang"
	"github.com/mew-ton/hozo/plugins/valid/validvocab"
)

// 診断コード（RUSTVALID_REQ7〜RUSTVALID_REQ10）。
const (
	codeValidHome   = "RUSTVALID_REQ7"  // 別の名前空間の確かめる型の置き場の単位が、rust-valid を並べていない
	codeValidUnion  = "RUSTVALID_REQ8"  // union のアームの中に、確かめられない形の、確かめる型がある
	codeValidCustom = "RUSTVALID_REQ9"  // 標準でない valid の制約が付いている
	codeValidOption = "RUSTVALID_REQ10" // [emit.options.rust-valid] に、知らないキーがある
)

const vocabulary = "valid"

// Emit は出力 (U, N) の rust_valid.rs を生成する（配置エラー時はファイルなしで診断のみ返す: RUSTVALID_REQ2）。
func Emit(req *sdk.TranspileRequest) ([]plugin.File, []plugin.Diagnostic, error) {
	view := req.View
	if view == nil || view.Program.Namespace(view.Viewer) == nil {
		viewer := ""
		if view != nil {
			viewer = view.Viewer
		}
		return nil, nil, fmt.Errorf("View に、名前空間 %s の Program がない", viewer)
	}
	g := &generator{view: view, p: &view.Program, ns: view.Program.Namespace(view.Viewer)}
	g.prepare()

	// RUSTVALID_REQ10: オプションは未定義
	var none struct{}
	unknown, err := sdk.Options(req, &none)
	if err != nil {
		g.errorf(codeValidOption, "", "%d 番目の [[emit]] の [emit.options.%s] を読めない: %v", int(view.Config.Index), TranspilerName, err)
	}
	for _, key := range unknown {
		g.errorf(codeValidOption, "", "%d 番目の [[emit]] の [emit.options.%s] に、知らないキー %s がある（%s にオプションはない）",
			int(view.Config.Index), TranspilerName, key, TranspilerName)
	}

	// 配置エラーは基底が RUST_REQ17 / RUST_REQ20 を返すため重ね報告しない
	layout, layoutErr := rustlang.LayoutOf(view)
	if layoutErr != nil {
		if len(rustlang.Errors(layoutErr)) == 0 {
			return nil, nil, fmt.Errorf("名前空間 %s の出力の置き場を求められない: %w", view.Viewer, layoutErr)
		}
		layout = nil
	}
	g.layout = layout

	targets := g.check()
	if g.fatal != nil {
		return nil, nil, g.fatal
	}
	if len(g.errs) > 0 {
		return nil, g.errs, nil
	}
	if layout == nil {
		return nil, nil, nil
	}
	return []plugin.File{{Path: layout.PiggybackFile(TranspilerName), Content: g.render(targets)}}, nil, nil
}

type generator struct {
	view   *ir.View
	p      *ir.Program
	ns     *ir.Namespace    // N
	layout *rustlang.Layout // 置き場を求められなければ nil

	declNS map[string]string // 宣言の FQN → 宣言した名前空間
	vocab  map[string]bool   // valid の語彙のデコレータの FQN（標準のものと、ほかのプラグインの語彙のファイルが足したもの）
	has    map[string]bool   // 確かめる型の scalar、model、union（validvocab.Checked）

	errs  []plugin.Diagnostic
	seen  map[string]bool
	fatal error
}

func (g *generator) errorf(code, at, format string, args ...any) {
	d := plugin.Diagnostic{Code: code, At: ir.Opt(at), Message: fmt.Sprintf(format, args...)}
	key := d.Code + "\x00" + ir.Val(d.At) + "\x00" + d.Message
	if g.seen == nil {
		g.seen = map[string]bool{}
	}
	if g.seen[key] {
		return
	}
	g.seen[key] = true
	g.errs = append(g.errs, d)
}

func (g *generator) prepare() {
	g.declNS, g.vocab = map[string]string{}, map[string]bool{}
	for i := range g.p.Namespaces {
		for _, d := range g.p.Namespaces[i].Decls {
			if d == nil {
				continue
			}
			if _, dup := g.declNS[ir.Base(d).Name]; !dup {
				g.declNS[ir.Base(d).Name] = g.p.Namespaces[i].Name
			}
			if _, ok := ir.As[ir.Decorator](d); ok && g.p.Namespaces[i].Name == vocabulary {
				g.vocab[ir.Base(d).Name] = true
			}
		}
	}
	g.has = validvocab.Checked(g.p)
}

func (g *generator) validated(fqn string) bool {
	switch g.p.Lookup(fqn).(type) {
	case ir.Scalar, ir.Model:
		return g.has[fqn]
	}
	return false
}

func (g *generator) unionValidated(fqn string) bool {
	_, isUnion := ir.As[ir.Union](g.p.Lookup(fqn))
	return isUnion && g.has[fqn]
}

func (g *generator) checked(t ir.Type) (string, bool) {
	r, ok := t.(ir.RefType)
	if !ok || !g.has[r.Target] {
		return "", false
	}
	return r.Target, true
}

// target は rust_valid_validate を生成する型（scalar / model / arms union）。
type target struct {
	scalar  *ir.Scalar
	model   *ir.Model
	union   *ir.Union
	checked bool
}

func (t target) fqn() string {
	switch {
	case t.scalar != nil:
		return t.scalar.Name
	case t.model != nil:
		return t.model.Name
	}
	return t.union.Name
}

// check は N の宣言を検査して（RUSTVALID_REQ7〜9）メソッド生成対象を返す（RUSTVALID_REQ1）。
func (g *generator) check() []target {
	var targets []target
	for _, d := range g.ns.Decls {
		switch x := d.(type) {
		case ir.Scalar:
			g.checkScalar(&x)
			targets = append(targets, target{scalar: &x, checked: g.has[x.Name]})
		case ir.Model:
			if x.SynthesizedFrom != nil {
				if _, isOp := ir.As[ir.Op](g.p.Lookup(ir.Val(x.SynthesizedFrom))); isOp {
					continue // View が見る側のために合成した model は、Rust の型にならない（RUST_REQ1）
				}
			}
			g.checkModel(&x)
			targets = append(targets, target{model: &x, checked: g.has[x.Name]})
		case ir.Union:
			if x.Variant != ir.UnionArms {
				continue // arms でない union は、Rust の型にならない（RUST_REQ4）
			}
			if g.has[x.Name] {
				g.checkArms(&x, x.Name, "union "+x.Name, true)
			}
			targets = append(targets, target{union: &x, checked: g.has[x.Name]})
		}
	}
	return targets
}

// unchecked は語彙検査（VALID_REQ*）未通過の仕様を受け取った際に異常終了とする。
func (g *generator) unchecked(problems []validvocab.Problem) {
	if len(problems) > 0 && g.fatal == nil {
		g.fatal = fmt.Errorf("valid の語彙の検査（%s）を通っていない仕様を受け取った: %s", problems[0].Code, problems[0].Message)
	}
}

func (g *generator) scalarConstraints(s *ir.Scalar) []validvocab.Constraint {
	cons, problems := validvocab.Scalar(g.p, s)
	g.unchecked(problems)
	return cons
}

func (g *generator) fieldConstraints(m *ir.Model, f *ir.Field) []validvocab.Constraint {
	cons, problems := validvocab.Field(g.p, m, f)
	g.unchecked(problems)
	return cons
}

// checkScalar は非標準制約（RUSTVALID_REQ9）と親 scalar 置き場（RUSTVALID_REQ7）を検査する。
func (g *generator) checkScalar(s *ir.Scalar) {
	for i := range s.Decorators {
		g.custom(&s.Decorators[i], s.Name, "scalar "+s.Name)
	}
	g.scalarConstraints(s)
	if base, ok := g.checked(s.Base); ok {
		g.checkHome(base, s.Name, fmt.Sprintf("scalar %s の元の型 %s", s.Name, base))
	}
}

func (g *generator) custom(app *ir.Application, at, subject string) {
	if !g.vocab[app.Decorator] || validvocab.Standard(app.Decorator) {
		return
	}
	g.errorf(codeValidCustom, at, "%s に、標準でない %s の制約 @%s が付いている（%s の、標準の五つのほかの制約を確かめる形は、まだない）",
		subject, vocabulary, app.Decorator, vocabulary)
}

// checkModel はフィールドの制約と型を検査する（RUSTVALID_REQ7〜9）。
func (g *generator) checkModel(m *ir.Model) {
	for i := range m.Fields {
		f := &m.Fields[i]
		subject := fmt.Sprintf("model %s のフィールド %s", m.Name, f.Name)
		for j := range f.Decorators {
			g.custom(&f.Decorators[j], m.Name, subject)
		}
		g.fieldConstraints(m, f)
		r, isRef := validvocab.Through(g.p, f.Type).(ir.RefType)
		if !isRef {
			continue
		}
		if fqn, ok := g.checked(r); ok {
			g.checkHome(fqn, m.Name, fmt.Sprintf("%s の型 %s", subject, fqn))
		}
		if u, ok := ir.As[ir.Union](g.p.Lookup(r.Target)); ok && u.Variant == ir.UnionArms {
			g.checkArms(u, m.Name, fmt.Sprintf("%s の型 union %s", subject, u.Name), false)
		}
	}
}

// checkArms は union アームの検証可否（RUSTVALID_REQ8）と、自名前空間 union 時はアーム型の置き場（RUSTVALID_REQ7）を検査する。
func (g *generator) checkArms(u *ir.Union, at, subject string, homes bool) {
	for _, a := range u.Arms {
		if r, isRef := a.Type.(ir.RefType); isRef && g.validated(r.Target) {
			if homes {
				g.checkHome(r.Target, at, fmt.Sprintf("union %s のアーム %s の型 %s", u.Name, a.Name, r.Target))
			}
			continue
		}
		if fqn, found := g.validatedIn(a.Type, map[string]bool{u.Name: true}); found {
			g.errorf(codeValidUnion, at, "%s のアーム %s の型 %s の中に、確かめる型 %s がある（アームの型が、確かめる型の scalar か model への ref でないとき、確かめる形は、まだない）",
				subject, a.Name, fmt.Sprint(a.Type), fqn)
		}
	}
}

func (g *generator) validatedIn(t ir.Type, visited map[string]bool) (string, bool) {
	r, ok := validvocab.Through(g.p, t).(ir.RefType)
	if !ok {
		return "", false
	}
	if g.validated(r.Target) {
		return r.Target, true
	}
	if inner, ok := ir.As[ir.Union](g.p.Lookup(r.Target)); ok && inner.Variant == ir.UnionArms && !visited[inner.Name] {
		visited[inner.Name] = true
		for _, a := range inner.Arms {
			if fqn, found := g.validatedIn(a.Type, visited); found {
				return fqn, true
			}
		}
	}
	return "", false
}

// checkHome は検証対象となる他名前空間型の置き場単位に rust-valid があるか検査する（RUSTVALID_REQ7）。
func (g *generator) checkHome(fqn, at, what string) {
	m := g.declNS[fqn]
	if m == g.view.Viewer || g.layout == nil {
		return
	}
	home, err := rustlang.HomeOf(g.view, m)
	if err != nil {
		if errors.Is(err, rustlang.ErrNoHome) && g.fatal == nil {
			g.fatal = fmt.Errorf("名前空間 %s の型の置き場がない（CFG_REQ15 が通したはずのもの）: %w", m, err)
		}
		return
	}
	for _, t := range home.Config.Transpilers {
		if t == TranspilerName {
			return
		}
	}
	g.errorf(codeValidHome, at, "%s は確かめる型だが、名前空間 %s の型の置き場の単位（%d 番目の [[emit]]）が、transpilers に %s を並べていない（その型の制約を確かめるメソッドを出すのは、その単位）",
		what, m, int(home.Config.Index), TranspilerName)
}
