package rustbase

import (
	"github.com/mew-ton/hozo/plugins/rust/rustlang"

	"fmt"
	"path"
	"path/filepath"
	"slices"
	"sort"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// 仕様を断るエラーコード（TestErrorCodes で仕様と照合する。codeInternal のみ生成器不具合・未実装）。
const (
	codeCollision   = "RUST_REQ16"    // 生成する名前が当たる
	codeModuleName  = "RUST_REQ17"    // 出力先のディレクトリの名前が、Rust のモジュールの名前にならない
	codeOverlap     = "RUST_REQ18"    // 基底のファイルか相乗りのモジュールが、子の名前空間の出力先と重なる
	codeOption      = "RUST_REQ19"    // トランスパイラ rust へのオプションに、知らないキーがある
	codeSourceDir   = "RUST_REQ20"    // 出力先が、source_dir の下にない
	codeLiteralType = "RUST_REQ21"    // 宣言が、リテラルの型を、Rust の形のない位置に使う
	codeNoForm      = "RUST_REQ22"    // 基底が、まだ Rust の形を持たない宣言
	codeNoWord      = "RUST_REQ23"    // Rust の名前を出す位置の名前が、語を持たない
	codeInternal    = "RUST-INTERNAL" // 生成器の不具合と、まだ実装していない形
)

const (
	fileMod      = "mod.rs"
	fileTypes    = "types.rs"
	fileOps      = "ops.rs"
	fileStates   = "states.rs"
	fileClassify = "classify.rs"
	fileWiring   = "wiring.rs"
)

// Emit は View の出力 (U, N) の Rust ファイルを生成する（診断があれば Files は空、パスの辞書順）。
func Emit(req *sdk.TranspileRequest) ([]plugin.File, []plugin.Diagnostic, error) {
	view := req.View
	fillers, err := validateFillers(&view.Config, req.Transpiler)
	if err != nil {
		return nil, nil, err
	}
	e := &emitter{view: view, transpiler: req.Transpiler, fillers: fillers}
	if view.Program.Namespace(view.Viewer) == nil {
		e.errorf(codeInternal, "", "View に、名前空間 %s の Program がない", view.Viewer)
		return nil, e.errs, nil
	}
	e.checkOptions()
	e.checkLayout()
	if len(e.errs) > 0 {
		return nil, e.errs, nil
	}
	e.prepare()
	e.checkNoForm()
	e.checkLiteralTypes()
	e.checkUnimplemented()
	if !e.checkWords() {
		// 語のない名前（RUST_REQ23）は空名になり偽の衝突を起こすため RUST_REQ16 をスキップする
		e.checkNames()
	}
	if len(e.errs) > 0 {
		// 配線本体固有の RUST_REQ22 のみ宣言エラーがあっても追加で検出し、波及エラーは足さない
		declared := e.errs
		e.errs = nil
		e.genWiring()
		for _, d := range e.errs {
			if d.Code == codeNoForm {
				declared = append(declared, d)
			}
		}
		return nil, declared, nil
	}
	files := e.generate()
	if len(e.errs) > 0 {
		return nil, e.errs, nil
	}
	sort.Slice(files, func(i, j int) bool { return files[i].Path < files[j].Path })
	return files, nil, nil
}

type emitter struct {
	view       *ir.View
	transpiler string
	p          *ir.Program
	ns         *ir.Namespace // N
	wordCheck  func(d ir.Decl, what, name string)

	dir        string
	mods       []string
	layout     *rustlang.Layout
	types      *rustlang.Types
	children   *modTree
	piggybacks []string
	fillers    []string

	declNS map[string]string // 宣言の FQN → 宣言した名前空間
	// units は状態単位（宣言順）、unitOf は N の read / effect の FQN → 所属単位。
	units  []*unit
	unitOf map[string]*unit
	// ops は出力対象 op（単位対象 + それらから呼ばれる自名前空間 op: RUST_REQ1）。
	ops    []*ir.Op
	inUnit map[string]bool
	// predicates は Impl::new が受け取る述語分類（match と効果入口検証で使用、FQN 辞書順: RUST_REQ7）。
	predicates []*predicate
	deps       []*dep
	depOf      map[string]*dep
	direct     map[string]map[string]bool
	seamsParam string

	errs        []plugin.Diagnostic
	seen        map[string]bool
	noFormTries map[string]bool
}

// unit は状態単位 `<状態>State`（基底状態または述語状態分類: RUST_REQ7）。
type unit struct {
	state    *ir.State
	classify *ir.Classify
	typeName string // trait の名前
	param    string // Impl::new の引数（= Impl のフィールド）の名前
	reads    []*ir.Read
	effects  []*ir.Effect
	// checks は効果入口検証で使う分類一覧（非空時は Checked<状態>State で包む: RUST_REQ7）。
	checks []unitCheck
}

type dep struct {
	namespace string
	typeName  string   // trait の名前
	param     string   // Impl::new の引数（= Impl のフィールド）の名前
	ops       []*ir.Op // 単位の対象の配線が呼ぶ op（M の宣言順）
}

type predicate struct {
	classify *ir.Classify
	param    string // Impl::new の引数（= Impl のフィールド）の名前
}

type unitCheck struct {
	predicate *predicate
	field     string
}

func (e *emitter) errorf(code, at, format string, args ...any) {
	d := plugin.Diagnostic{Code: code, At: ir.Opt(at), Message: fmt.Sprintf(format, args...)}
	key := d.Code + "\x00" + ir.Val(d.At) + "\x00" + d.Message
	if e.seen == nil {
		e.seen = map[string]bool{}
	}
	if e.seen[key] {
		return
	}
	e.seen[key] = true
	e.errs = append(e.errs, d)
}

// checkOptions は RUST_REQ19（未知オプションキー）を検査する。
func (e *emitter) checkOptions() {
	var keys []string
	for key := range e.view.Config.Options[e.transpiler] {
		if !slices.Contains(rustlang.Options, key) {
			keys = append(keys, key)
		}
	}
	sort.Strings(keys)
	for _, key := range keys {
		e.errorf(codeOption, "", "%d 番目の [[emit]] の、トランスパイラ rust へのオプションに、知らないキー %s がある（あるのは %s）", int(e.view.Config.Index), key, strings.Join(rustlang.Options, "、"))
	}
}

// checkLayout は出力配置を解決し RUST_REQ17 / RUST_REQ18 / RUST_REQ20 を検査する。
func (e *emitter) checkLayout() {
	cfg := e.view.Config
	layout, err := rustlang.LayoutOf(e.view)
	if err != nil {
		for _, le := range rustlang.Errors(err) {
			e.errorf(le.Code, "", "%s", le.Message)
		}
		if layout == nil {
			return
		}
	}
	e.layout = layout
	e.types = rustlang.NewTypes(e.view, layout)
	e.dir = layout.Dir
	e.mods = layout.Modules

	for _, t := range cfg.Transpilers {
		if t == e.transpiler {
			continue
		}
		name := rustlang.PiggybackModule(t)
		e.piggybacks = append(e.piggybacks, name)
		if rustlang.IsBaseOrTestModule(name) || rustlang.IsReservedCrate(name) {
			e.errorf(codeOverlap, "", "%d 番目の [[emit]] のトランスパイラ %s の、相乗りのモジュールの名前 %s が、基底のファイルの名前か、テストのモジュールの名前か、基底のファイルが書くクレートの名前と同じ",
				int(cfg.Index), t, name)
		}
	}
	sort.Strings(e.piggybacks)

	// 同一単位が出力する直近の子孫名前空間を mod.rs に載せる（RUST_REQ2）
	descendants := map[string]string{} // 名前空間 → 出力先
	for name, list := range e.view.Namespaces {
		if !strings.HasPrefix(name, e.view.Viewer+".") {
			continue
		}
		for _, c := range list {
			if int(c.Index) == int(cfg.Index) {
				descendants[name] = path.Clean(filepath.ToSlash(c.Dir))
			}
		}
	}
	var names []string
	for name := range descendants {
		names = append(names, name)
	}
	sort.Strings(names)
	e.children = &modTree{}
	for _, name := range names {
		between := false
		for _, other := range names {
			between = between || strings.HasPrefix(name, other+".")
		}
		if between {
			continue
		}
		rest, under := strings.CutPrefix(descendants[name], e.dir+"/")
		if !under || rest == "" {
			e.errorf(codeInternal, name, "子孫の名前空間 %s の出力先 %s が、名前空間 %s の出力先 %s の下にない（mod.rs に、モジュールを宣言できない）", name, descendants[name], e.view.Viewer, e.dir)
			continue
		}
		segs := strings.Split(rest, "/")
		if rustlang.IsBaseOrTestModule(segs[0]) {
			what := "基底のファイル " + segs[0] + ".rs "
			if segs[0] == rustlang.TestModule {
				what = "テストのモジュール " + segs[0] + " "
			}
			e.errorf(codeOverlap, "", "名前空間 %s の%sが、同じ単位（%d 番目の [[emit]]）が出力する子孫の名前空間 %s の出力先 %s と重なる", e.view.Viewer, what, int(cfg.Index), name, descendants[name])
		}
		for _, pb := range e.piggybacks {
			if pb == segs[0] {
				e.errorf(codeOverlap, "", "名前空間 %s の相乗りのモジュール %s が、同じ単位（%d 番目の [[emit]]）が出力する子孫の名前空間 %s の出力先 %s と重なる", e.view.Viewer, pb, int(cfg.Index), name, descendants[name])
			}
		}
		e.children.add(segs)
	}
}

// modTree は mod.rs の子孫名前空間モジュール宣言木。
type modTree struct {
	kids map[string]*modTree
}

func (t *modTree) add(segs []string) {
	if len(segs) == 0 {
		return
	}
	if t.kids == nil {
		t.kids = map[string]*modTree{}
	}
	k := t.kids[segs[0]]
	if k == nil {
		k = &modTree{}
		t.kids[segs[0]] = k
	}
	k.add(segs[1:])
}

func (t *modTree) render(indent string) string {
	var names []string
	for name := range t.kids {
		names = append(names, name)
	}
	sort.Strings(names)
	var b strings.Builder
	for _, name := range names {
		if k := t.kids[name]; len(k.kids) > 0 {
			b.WriteString(indent + "pub mod " + name + " {\n" + k.render(indent+"    ") + indent + "}\n")
			continue
		}
		b.WriteString(indent + "#[rustfmt::skip]\n" + indent + "pub mod " + name + ";\n")
	}
	return b.String()
}

func (e *emitter) prepare() {
	e.p = &e.view.Program
	e.ns = e.p.Namespace(e.view.Viewer)
	e.declNS = map[string]string{}
	for i := range e.p.Namespaces {
		for _, d := range e.p.Namespaces[i].Decls {
			if d == nil {
				continue
			}
			if _, dup := e.declNS[ir.NameOf(d)]; !dup {
				e.declNS[ir.NameOf(d)] = e.p.Namespaces[i].Name
			}
		}
	}
	files := map[string]bool{}
	for _, f := range e.view.Files {
		files[f] = true
	}
	byOwner := map[string]*unit{}
	for _, d := range e.ns.Decls {
		switch x := d.(type) {
		case ir.State:
			st := x
			u := &unit{state: &st, typeName: rustlang.StateUnitName(st.Name)}
			byOwner[st.Name] = u
			e.units = append(e.units, u)
		case ir.Classify:
			if _, ofStates := x.SubjectStates(); ofStates && x.DecidedBy == ir.DecidedPredicate {
				c := x
				u := &unit{classify: &c, typeName: rustlang.StateUnitName(c.Name)}
				byOwner[c.Name] = u
				e.units = append(e.units, u)
			}
		}
	}
	e.unitOf = map[string]*unit{}
	for _, d := range e.ns.Decls {
		switch x := d.(type) {
		case ir.Read:
			if x.Implicit {
				continue // implicit read fn は、何も出さない（RUST_REQ1）
			}
			if u := byOwner[ir.Val(x.State)]; u != nil && u.state != nil {
				r := x
				u.reads = append(u.reads, &r)
				e.unitOf[x.Name] = u
			} else {
				e.errorf(codeInternal, x.Name, "read %s の読む状態 %s の単位が、名前空間 %s にない（検査を通った IR には来ないはずの形）", x.Name, ir.Val(x.State), e.view.Viewer)
			}
		case ir.Effect:
			if x.Implicit {
				continue // implicit effect fn は、何も出さない
			}
			owner := e.effectUnitOwner(&x)
			if u := byOwner[owner]; u != nil {
				x := x
				u.effects = append(u.effects, &x)
				e.unitOf[x.Name] = u
			} else {
				e.errorf(codeInternal, x.Name, "effect %s の宛先の単位（%s）が、名前空間 %s にない（検査を通った IR には来ないはずの形）", x.Name, owner, e.view.Viewer)
			}
		}
	}
	e.inUnit = map[string]bool{}
	e.depOf = map[string]*dep{}
	e.direct = map[string]map[string]bool{}
	called := map[string]bool{}
	matched := map[string]bool{} // 単位の対象の配線が match に使う分類
	for _, d := range e.ns.Decls {
		if o, ok := ir.As[ir.Op](d); ok && files[o.Span.File] && opEmitted(o) {
			e.inUnit[o.Name] = true
			if o.Body == nil {
				// calls op の calls 要素も配線呼び出しと同様に依存に数える（RUST_REQ7）
				for _, c := range o.Calls {
					switch callee := c.(type) {
					case ir.OpCallee:
						called[callee.Op] = true
					case ir.EffectCallee:
						if x, isDirect := callee.Effect.(ir.DirectEffect); isDirect {
							if e.direct[x.State] == nil {
								e.direct[x.State] = map[string]bool{}
							}
							e.direct[x.State][ir.Text(x.Operation)] = true
						}
					}
				}
			}
			if o.Body != nil {
				ir.WalkStatements(o.Body.Statements, func(st ir.Statement) {
					if x, hasExpr := ir.StatementExpr(st); hasExpr {
						if mx, isMatch := x.(ir.MatchExpr); isMatch {
							matched[mx.Match.Classify] = true
						}
					}
				})
				eachCall(o.Body, func(c *ir.Call) {
					switch callee := c.Callee.(type) {
					case ir.OpCallee:
						called[callee.Op] = true
					case ir.EffectCallee:
						if x, isDirect := callee.Effect.(ir.DirectEffect); isDirect {
							if e.direct[x.State] == nil {
								e.direct[x.State] = map[string]bool{}
							}
							e.direct[x.State][ir.Text(x.Operation)] = true
						}
					}
				})
			}
		}
	}
	for _, d := range e.ns.Decls {
		if o, ok := ir.As[ir.Op](d); ok && opEmitted(o) && (e.inUnit[o.Name] || called[o.Name]) {
			e.ops = append(e.ops, o)
		}
	}
	for fqn := range called {
		if m, known := e.declNS[fqn]; known && m != e.view.Viewer && e.depOf[m] == nil {
			d := &dep{namespace: m}
			d.typeName, _ = rustlang.DepName(m)
			if ns := e.p.Namespace(m); ns != nil {
				for _, decl := range ns.Decls {
					if o, ok := ir.As[ir.Op](decl); ok && called[o.Name] {
						d.ops = append(d.ops, o)
					}
				}
			}
			e.depOf[m] = d
			e.deps = append(e.deps, d)
		}
	}
	sort.Slice(e.deps, func(i, j int) bool { return e.deps[i].namespace < e.deps[j].namespace })
	used := map[string]*predicate{}
	for fqn := range matched {
		if cl, ok := ir.As[ir.Classify](e.lookup(fqn)); ok && cl.DecidedBy == ir.DecidedPredicate && cl.SubjectType() != nil {
			used[cl.Name] = &predicate{classify: cl}
		}
	}
	usedBy := map[*unit]map[string]bool{}
	for _, u := range e.units {
		for _, x := range u.effects {
			for _, p := range x.Params {
				if _, cl := e.checkedParam(p); cl != nil {
					if used[cl.Name] == nil {
						used[cl.Name] = &predicate{classify: cl}
					}
					if usedBy[u] == nil {
						usedBy[u] = map[string]bool{}
					}
					usedBy[u][cl.Name] = true
				}
			}
		}
	}
	var fqns []string
	for fqn := range used {
		fqns = append(fqns, fqn)
	}
	sort.Strings(fqns)
	for _, fqn := range fqns {
		e.predicates = append(e.predicates, used[fqn])
	}
	e.nameParams()
	for _, u := range e.units {
		taken := map[string]bool{"inner": true}
		for _, pr := range e.predicates {
			if !usedBy[u][pr.classify.Name] {
				continue
			}
			field := pr.param
			for taken[field] {
				field += "_"
			}
			taken[field] = true
			u.checks = append(u.checks, unitCheck{predicate: pr, field: field})
		}
	}
}

// checkedParam は効果入口で述語検証が必要な絞り込み引数かを返す（RUST_REQ7）。
func (e *emitter) checkedParam(p ir.OpParam) (ir.CaseType, *ir.Classify) {
	ct, isCase := p.Type.(ir.CaseType)
	if !isCase {
		return ct, nil
	}
	cl, ok := ir.As[ir.Classify](e.lookup(ct.Classify))
	if !ok || cl.DecidedBy != ir.DecidedPredicate || cl.SubjectType() == nil {
		return ct, nil
	}
	return ct, cl
}

func (e *emitter) casesPath(c *ir.Classify, at string) string {
	return e.typePath(c.Name, at) + "Cases"
}

// nameParams は Impl::new 引数・Impl フィールド名を予約語・衝突回避付きで確定する（RUST_REQ7）。
func (e *emitter) nameParams() {
	taken := map[string]bool{}
	if len(e.leaves()) > 0 {
		taken["leaves"] = true
	}
	for _, u := range e.units {
		u.param = rustlang.Ident(short(u.owner()))
		for taken[u.param] {
			u.param += "_"
		}
		taken[u.param] = true
	}
	for _, pr := range e.predicates {
		pr.param = rustlang.Ident(short(pr.classify.Name))
		for taken[pr.param] {
			pr.param += "_"
		}
		taken[pr.param] = true
	}
	for _, d := range e.deps {
		_, d.param = rustlang.DepName(d.namespace)
		for taken[d.param] {
			d.param += "_"
		}
		taken[d.param] = true
	}
	for _, o := range e.ops {
		if len(e.seamsOf(o)) > 0 {
			e.seamsParam = "seams"
			for taken[e.seamsParam] {
				e.seamsParam += "_"
			}
			break
		}
	}
}

type seam struct {
	method     string // Seams のメソッドの名前（<op>_<デコレータ>）
	decorator  string // デコレータの FQN
	transpiler string // 継ぎ目を宣言したトランスパイラの名前
}

func (e *emitter) seamsOf(o *ir.Op) []seam {
	if !e.inUnit[o.Name] {
		return nil
	}
	var out []seam
	for _, app := range o.Decorators {
		transpiler, has := e.view.Config.Seams[app.Decorator]
		if !has {
			continue
		}
		method := rustlang.SeamMethod(o.Name, app.Decorator)
		out = append(out, seam{method: method, decorator: app.Decorator, transpiler: transpiler})
	}
	return out
}

func (u *unit) owner() string {
	if u.classify != nil {
		return u.classify.Name
	}
	return u.state.Name
}

func (u *unit) kind() string {
	if u.classify != nil {
		return "状態の分類"
	}
	return "状態"
}

// effectUnitOwner は効果の宛先となる状態単位の持ち主 FQN を返す（RUST_REQ7）。
func (e *emitter) effectUnitOwner(x *ir.Effect) string {
	switch t := x.Target.(type) {
	case ir.BuiltinTarget:
		return t.State
	case ir.TransitionTarget:
		if c, ok := ir.As[ir.Classify](e.lookup(t.Of)); ok && c.DecidedBy != ir.DecidedPredicate {
			if states, _ := c.SubjectStates(); len(states) == 1 {
				return states[0]
			}
		}
		return t.Of
	}
	return ""
}

func eachCall(w *ir.Wiring, fn func(c *ir.Call)) {
	expr := func(x ir.Expr) {
		switch x := x.(type) {
		case ir.CallExpr:
			fn(&x.Call)
		case ir.MatchExpr:
			for j := range x.Match.Arms {
				if ce, ok := x.Match.Arms[j].Body.(ir.CallExpr); ok {
					fn(&ce.Call)
				}
			}
		}
	}
	ir.WalkStatements(w.Statements, func(st ir.Statement) {
		if x, ok := ir.StatementExpr(st); ok {
			expr(x)
		}
	})
}

// op の実装配置（RUST_REQ7）。
const (
	placeWiring = 1 // 単位の対象の配線: 生成した本体（wiring.rs）
	placeNever  = 2 // never を返す op: 生成した本体（ops.rs）
	placeLeaf   = 3 // 葉と、単位の対象でない配線: Leaves
)

func (e *emitter) place(o *ir.Op) int {
	switch {
	case o.Body != nil && e.inUnit[o.Name]:
		return placeWiring
	case ir.IsNever(o.Returns):
		return placeNever
	}
	return placeLeaf
}

func (e *emitter) leaves() []*ir.Op {
	var out []*ir.Op
	for _, o := range e.ops {
		if e.place(o) == placeLeaf {
			out = append(out, o)
		}
	}
	return out
}

func (e *emitter) lookup(fqn string) ir.Decl { return e.p.Lookup(fqn) }

func (e *emitter) typeName(fqn string) string { return rustlang.TypeName(fqn, e.declNS[fqn]) }

// typeDecl は types.rs に出力する宣言か返す（合成 model・非 arms union 等は除外: RUST_REQ1）。
func (e *emitter) typeDecl(d ir.Decl) bool {
	switch x := d.(type) {
	case ir.Model:
		if x.SynthesizedFrom == nil {
			return true
		}
		_, fromOp := ir.As[ir.Op](e.lookup(ir.Val(x.SynthesizedFrom)))
		return !fromOp
	case ir.Union:
		return x.Variant == ir.UnionArms
	case ir.Scalar, ir.Exception:
		return true
	case ir.Effect:
		return !x.Implicit // implicit effect fn は、何も出さない（Requirement.RUST_REQ1）
	}
	return false
}

// opEmitted は基底が出力する op か返す（@extern と implicit fn は除外: RUST_REQ1）。
func opEmitted(o *ir.Op) bool { return o != nil && o.Extern == nil && !o.Implicit }

// hasCalls は Leaves メソッドが `<Op>Calls` を受け取るか返す（RUST_REQ7）。
func (e *emitter) hasCalls(o *ir.Op) bool {
	return e.inUnit[o.Name] && opEmitted(o) && o.Body == nil && len(o.Calls) > 0
}

func callsTrait(opName string) string { return rustlang.TypeForm(short(opName)) + "Calls" }

// opDecorator は同名オーバーロードから op 付け先のデコレータ宣言を選ぶ。
func (e *emitter) opDecorator(fqn string) (*ir.Decorator, bool) {
	var first *ir.Decorator
	for i := range e.p.Namespaces {
		for _, d := range e.p.Namespaces[i].Decls {
			dec, ok := ir.As[ir.Decorator](d)
			if !ok || dec.Name != fqn {
				continue
			}
			if len(dec.Targets) == 0 {
				return dec, true
			}
			for _, t := range dec.Targets {
				if _, isOp := t.(ir.DecoratorTargetOp); isOp {
					return dec, true
				}
			}
			if first == nil {
				first = dec
			}
		}
	}
	return first, first != nil
}

func (e *emitter) generate() []plugin.File {
	bodies := map[string]string{
		fileTypes:    e.genTypes(),
		fileStates:   e.genStates(),
		fileClassify: e.genClassify(),
		fileOps:      e.genOps(),
		fileWiring:   e.genWiring(),
	}
	var files []plugin.File
	made := map[string]bool{}
	for _, name := range []string{fileClassify, fileOps, fileStates, fileTypes, fileWiring} {
		body := strings.TrimRight(bodies[name], "\n")
		if body == "" {
			continue
		}
		made[strings.TrimSuffix(name, ".rs")] = true
		files = append(files, plugin.File{Path: path.Join(e.dir, name), Content: header() + "\n#![allow(dead_code, unused_imports)]\n\nuse super::*;\n\n" + body + "\n"})
	}
	testkit := e.genTestkit()
	made[rustlang.TestModule] = len(testkit) > 0
	files = append(files, testkit...)
	files = append(files, plugin.File{Path: path.Join(e.dir, fileMod), Content: e.genMod(made)})
	return files
}

const clippyAllow = "#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]"

func header() string {
	return "// Code generated by hozoc rust " + sdk.Version + "; DO NOT EDIT.\n"
}

// genMod は mod.rs（ヘッダ・lint 許容・再公開・testkit・子孫・相乗りモジュール）を生成する（RUST_REQ2）。
func (e *emitter) genMod(made map[string]bool) string {
	sections := []string{header(), clippyAllow + "\n"}
	description := "名前空間 " + e.view.Viewer + "。"
	if b := body(e.ns.Description); b != "" {
		description = b
	}
	sections = append(sections, comment("//!", description, ""))
	var mods, uses string
	for _, name := range rustlang.BaseModules {
		if !made[name] {
			continue
		}
		mods += "#[rustfmt::skip]\nmod " + name + ";\n"
		if name != "wiring" {
			uses += "pub use " + name + "::*;\n"
		}
	}
	var piggybacks string
	for _, name := range e.piggybacks {
		piggybacks += "#[rustfmt::skip]\npub mod " + name + ";\n"
	}
	var testkit string
	if made[rustlang.TestModule] {
		testkit = "#[rustfmt::skip]\npub mod " + rustlang.TestModule + ";\n"
	}
	for _, s := range []string{mods, uses, testkit, e.children.render(""), piggybacks} {
		if s != "" {
			sections = append(sections, s)
		}
	}
	return strings.Join(sections, "\n")
}
