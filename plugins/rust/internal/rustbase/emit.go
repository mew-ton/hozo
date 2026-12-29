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
