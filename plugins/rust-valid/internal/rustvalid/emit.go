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

// 診断のコード（plugins/rust-valid/spec/rust-valid.hozo の、デコレータ error の付いた例外が指す要求）。
const (
	codeValidHome   = "RUSTVALID_REQ7"  // 別の名前空間の確かめる型の置き場の単位が、rust-valid を並べていない
	codeValidUnion  = "RUSTVALID_REQ8"  // union のアームの中に、確かめられない形の、確かめる型がある
	codeValidCustom = "RUSTVALID_REQ9"  // 標準でない valid の制約が付いている
	codeValidOption = "RUSTVALID_REQ10" // [emit.options.rust-valid] に、知らないキーがある
)

// vocabulary は、制約のデコレータを持つ語彙の名前空間。
const vocabulary = "valid"

// Emit は、要求の View の出力 (U, N) の rust_valid.rs を作る（Requirement.RUSTVALID_REQ2）。読むのは、要求だけ（ファイルも、環境変数も、
// 読まない）。診断があれば、ファイルは返さない。出力の置き場を求められなければ（基底が RUST_REQ17、RUST_REQ20 で断る設定）、ファイルを返さず、
// 置き場によらない診断だけを返す。戻り値の error は、利用者の仕様の誤りでないもの（View が欠けている、語彙 valid の検査を通っていない）。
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

	// RUSTVALID_REQ10: オプションはない
	var none struct{}
	unknown, err := sdk.Options(req, &none)
	if err != nil {
		g.errorf(codeValidOption, "", "%d 番目の [[emit]] の [emit.options.%s] を読めない: %v", int(view.Config.Index), TranspilerName, err)
	}
	for _, key := range unknown {
		g.errorf(codeValidOption, "", "%d 番目の [[emit]] の [emit.options.%s] に、知らないキー %s がある（%s にオプションはない）",
			int(view.Config.Index), TranspilerName, key, TranspilerName)
	}

	// 置き場。求められなければ、基底が RUST_REQ17、RUST_REQ20 を返すので、重ねて返さない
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

// generator は一つの出力 (U, N) の rust_valid.rs を作る状態。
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

// prepare は、View から、検査と生成の間ずっと使う表を作る。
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

// validated は、宣言 fqn が、確かめる型の scalar か model か（Requirement.RUSTVALID_REQ1: 確かめる型の scalar と model）。
func (g *generator) validated(fqn string) bool {
	switch g.p.Lookup(fqn).(type) {
	case ir.Scalar, ir.Model:
		return g.has[fqn]
	}
	return false
}

// unionValidated は、宣言 fqn が、確かめる型の union か（Requirement.RUSTVALID_REQ1: 確かめる型の union）。
func (g *generator) unionValidated(fqn string) bool {
	_, isUnion := ir.As[ir.Union](g.p.Lookup(fqn))
	return isUnion && g.has[fqn]
}

// checked は、型 t（フィールドの型を、通して見たもの）が、確かめる型（scalar、model、union）への ref か。
func (g *generator) checked(t ir.Type) (string, bool) {
	r, ok := t.(ir.RefType)
	if !ok || !g.has[r.Target] {
		return "", false
	}
	return r.Target, true
}

// target は、確かめるメソッドを出す型一つ: N の scalar か model か union（arms）。checked は、確かめる型か（validated）。
type target struct {
	scalar  *ir.Scalar
	model   *ir.Model
	union   *ir.Union
	checked bool
}

// fqn は、型の FQN。
func (t target) fqn() string {
	switch {
	case t.scalar != nil:
		return t.scalar.Name
	case t.model != nil:
		return t.model.Name
	}
	return t.union.Name
}

// check は、N の scalar、model、union を宣言順に見て、診断（RUSTVALID_REQ7〜RUSTVALID_REQ9）を集め、確かめるメソッドを出す型（基底が
// 型を出すもののすべて。Requirement.RUSTVALID_REQ1）を返す。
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
					continue // View が見る側のために合成した model は、Rust の型にならない（plugins/rust/spec/rust.hozo の Requirement.RUST_REQ1）
				}
			}
			g.checkModel(&x)
			targets = append(targets, target{model: &x, checked: g.has[x.Name]})
		case ir.Union:
			if x.Variant != ir.UnionArms {
				continue // arms でない union は、Rust の型にならない（plugins/rust/spec/rust.hozo の Requirement.RUST_REQ4）
			}
			if g.has[x.Name] {
				g.checkArms(&x, x.Name, "union "+x.Name, true)
			}
			targets = append(targets, target{union: &x, checked: g.has[x.Name]})
		}
	}
	return targets
}

// unchecked は、制約の使い方の誤り problems（VALID_REQ*）を見つけたとき: 語彙のプラグイン valid の検査を通っていない仕様なので、
// 診断にせず、異常終了にする（plugins/rust-valid/spec/rust-valid.hozo の Requirement の説明）。
func (g *generator) unchecked(problems []validvocab.Problem) {
	if len(problems) > 0 && g.fatal == nil {
		g.fatal = fmt.Errorf("valid の語彙の検査（%s）を通っていない仕様を受け取った: %s", problems[0].Code, problems[0].Message)
	}
}

// scalarConstraints は、scalar s に付いた valid の標準の制約（書かれた順）。
func (g *generator) scalarConstraints(s *ir.Scalar) []validvocab.Constraint {
	cons, problems := validvocab.Scalar(g.p, s)
	g.unchecked(problems)
	return cons
}

// fieldConstraints は、model m のフィールド f に付いた valid の標準の制約（書かれた順）。配列のフィールドに付けた length は、要素の数に掛かる。
func (g *generator) fieldConstraints(m *ir.Model, f *ir.Field) []validvocab.Constraint {
	cons, problems := validvocab.Field(g.p, m, f)
	g.unchecked(problems)
	return cons
}

// checkScalar は scalar s の診断: 自分に付いた、標準でない制約（RUSTVALID_REQ9）と、元の scalar の置き場（RUSTVALID_REQ7）。
func (g *generator) checkScalar(s *ir.Scalar) {
	for i := range s.Decorators {
		g.custom(&s.Decorators[i], s.Name, "scalar "+s.Name)
	}
	g.scalarConstraints(s)
	if base, ok := g.checked(s.Base); ok {
		g.checkHome(base, s.Name, fmt.Sprintf("scalar %s の元の型 %s", s.Name, base))
	}
}

// custom は RUSTVALID_REQ9: app が、標準でない valid の制約なら、at（subject）に付いていることを断る。
func (g *generator) custom(app *ir.Application, at, subject string) {
	if !g.vocab[app.Decorator] || validvocab.Standard(app.Decorator) {
		return
	}
	g.errorf(codeValidCustom, at, "%s に、標準でない %s の制約 @%s が付いている（%s の、標準の五つのほかの制約を確かめる形は、まだない）",
		subject, vocabulary, app.Decorator, vocabulary)
}

// checkModel は model m の診断を、フィールドの順に: フィールドに付いた、標準でない制約（RUSTVALID_REQ9）、フィールドの型
// （RUSTVALID_REQ7、RUSTVALID_REQ8）。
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

// checkArms は、union u の、アームの診断（at は位置、subject はメッセージに書く、その union）: 確かめられない形のアーム（RUSTVALID_REQ8）。
// homes なら、アームの型が、確かめる型の scalar か model への ref のとき、その型の置き場（RUSTVALID_REQ7）も: u が、確かめるメソッドを出す N の
// union のとき（フィールドの型の union のメソッドは、その union の名前空間の出力が持ち、アームの型の確かめを呼ぶのも、その出力）。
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

// validatedIn は、型 t（アームの型）の中（optional、array、インデックスの model の値を通して見たもの。union なら、そのアームも）に、
// 確かめる型の scalar か model があれば、その FQN。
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

// checkHome は RUSTVALID_REQ7: 確かめる型 fqn が別の名前空間 M のものなら、M の型の置き場（main/spec/config.hozo「型の置き場」）の
// 単位が、transpilers に rust-valid を並べていなければならない（その型の確かめるメソッドを出すのは、その単位）。at は診断の位置、what は、その型を
// 使う場所（メッセージ用）。置き場を求められなければ（この出力か、M の型の置き場の設定が、基底の決まりに反する）、確かめない。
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
