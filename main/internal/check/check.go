package check

import (
	"fmt"
	"strings"

	"github.com/mew-ton/hozo/main/internal/config"
	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/main/internal/source"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// Locator は IR の Span（ファイルのパスと行・列。plugins/language/spec/ir-spec.hozo「Program」）を
// 診断の Span（バイトのオフセット。main/spec/diagnostics.hozo「位置」）に直す。
// 直せなければ false を返す。
type Locator func(ir.Span) (source.Span, bool)

// FileSetLocator は fs の中身から行・列をオフセットに戻す Locator（戻すのは source.FileSet.Offset）。
// Span.File と同じパスのファイルが fs になければ false。
func FileSetLocator(fs *source.FileSet) Locator {
	ids := map[string]source.FileID{}
	for i := 0; i < fs.Len(); i++ {
		id := source.FileID(i)
		if p := fs.Path(id); p != "" {
			if _, ok := ids[p]; !ok {
				ids[p] = id
			}
		}
	}
	return func(s ir.Span) (source.Span, bool) {
		id, ok := ids[s.File]
		if !ok {
			return source.Span{}, false
		}
		start := fs.Offset(id, source.Pos{Line: int(s.Start.Line), Col: int(s.Start.Col)})
		end := fs.Offset(id, source.Pos{Line: int(s.End.Line), Col: int(s.End.Col)})
		if end < start {
			end = start
		}
		return source.Span{File: id, Start: start, End: end}, true
	}
}

// Checker は検査の設定。零値は位置を直さず（Span は nil で、File に IR のファイルを置く）に検査する。
type Checker struct {
	// Locate は IR の Span を診断の Span にする。nil なら診断は Span を持たず、File だけを持つ。
	Locate Locator
	// Outer は、別のプロジェクトから読んだ op（Op.Project がある）の、その op の名前空間の外から見た署名（FQN から。
	// OuterSignatures が、相手の解析で作る）。IR の Op.Signature は、内から見たものなので、IR の外で運ぶ
	// （main/spec/config.hozo「別の場所の定義」）。ない op は、外からも Op.Signature。
	Outer map[string]ir.Signature
}

// OuterSignatures は、p の export の op の、その op の名前空間の外から見た署名（Sig(O, v)、v ≠ ns(O)。どの v でも同じ。
// main/spec/check.hozo「Sig(O, v)」）を、FQN から引ける形で返す。p を projects で読む側の Checker.Outer になる。
func (c Checker) OuterSignatures(p *ir.Program) map[string]ir.Signature {
	out := map[string]ir.Signature{}
	if p == nil {
		return out
	}
	ix := newIndex(p)
	comp := newComputer(ix, &reporter{}, c.Outer)
	comp.computeAll()
	for i, o := range ix.ops {
		if o.Exported {
			out[o.Name] = comp.signature(o, ix.opsNS[i]+"\x00")
		}
	}
	return out
}

// Check は p を main/spec/check.hozo「診断」の規則で検査する（Checker の零値）。
// 計算（main/spec/check.hozo「計算」）は Check の中で行うので、先に Compute を呼ばなくてよい。
// 返す診断は IR の順で、並べ替え（diag.Sort）は呼ぶ側が行う。
func Check(p *ir.Program, cfg *config.Config) []diag.Diagnostic {
	return Checker{}.Check(p, cfg)
}

// CheckUnsupported は CFG_REQ2（main/spec/config.hozo「診断」）。名前空間 ns の宣言（フィールドを含む）のうち単位の対象のもの
// （Span.File が files にある。files が nil ならすべて）に付いたデコレータのうち、FQN が unsupported にあるものを
// warning にする。files は単位の in に合ったファイル、unsupported は単位のトランスパイラのマニフェストの
// unsupported を、呼ぶ側が集めて渡す（plugins/language/spec/plugin-protocol.hozo「マニフェスト」）。
func CheckUnsupported(p *ir.Program, ns string, files []string, unsupported []string) []diag.Diagnostic {
	return Checker{}.CheckUnsupported(p, ns, files, unsupported)
}

// CheckUninterpreted は CFG_REQ19（main/spec/config.hozo「解釈するトランスパイラ」）。名前空間 ns の宣言（フィールドと、分類のケースを含む）の
// うち単位の対象のもの（Span.File が files にある。files が nil ならすべて）に付いた、本体のない、@hint でないデコレータのうち、
// FQN が interpreted（設定が解釈するデコレータ）にないものを warning にする。interpreted は、hozo.toml のすべての単位の
// トランスパイラのマニフェストの interprets と seams を、呼ぶ側が集めて渡す（plugins/language/spec/plugin-protocol.hozo「マニフェスト」）。
func (c Checker) CheckUninterpreted(p *ir.Program, ns string, files []string, interpreted map[string]bool) []diag.Diagnostic {
	if p == nil {
		return nil
	}
	r := &reporter{loc: c.Locate}
	checkUninterpreted(newIndex(p), ns, files, interpreted, r)
	return r.diags
}

// Check は p を検査する。Check（パッケージ関数）と同じで、位置は c.Locate で直す。
func (c Checker) Check(p *ir.Program, cfg *config.Config) []diag.Diagnostic {
	if p == nil {
		return nil
	}
	if cfg == nil {
		cfg = config.Default("")
	}
	ix := newIndex(p)
	r := &reporter{loc: c.Locate, skip: externalFiles(p)}
	comp := newComputer(ix, r, c.Outer)
	comp.computeAll()
	checkNamespaces(comp, r)
	checkExports(ix, comp, r)
	checkConfig(ix, cfg, r)
	checkStates(ix, comp, r)
	checkThrows(ix, comp, r)
	checkDecorators(ix, comp, r)
	checkWiring(ix, cfg, r)
	checkDisjoint(ix, comp, r)
	checkBinds(ix, comp, r)
	return r.diags
}

// CheckUnsupported は CFG_REQ2。CheckUnsupported（パッケージ関数）と同じで、位置は c.Locate で直す。
func (c Checker) CheckUnsupported(p *ir.Program, ns string, files []string, unsupported []string) []diag.Diagnostic {
	if p == nil {
		return nil
	}
	r := &reporter{loc: c.Locate}
	checkUnsupported(newIndex(p), ns, files, unsupported, r)
	return r.diags
}

// reporter は診断を集める。位置は Locator で直し、直せなければ File に IR のファイルを置く。
type reporter struct {
	loc   Locator
	diags []diag.Diagnostic
	// skip は、別のプロジェクトから読んだ宣言のファイル（externalFiles）。そこが位置の診断は、足さない: 相手の仕様の検査は、相手の
	// プロジェクトがする（main/spec/config.hozo「別の場所の定義」）。
	skip map[string]bool
}

// externalFiles は、p の、別のプロジェクトから読んだ宣言（project を持つ宣言）のファイル。なければ nil。
func externalFiles(p *ir.Program) map[string]bool {
	if len(p.Projects) == 0 {
		return nil
	}
	out := map[string]bool{}
	for i := range p.Namespaces {
		for _, d := range p.Namespaces[i].Decls {
			if b := ir.Base(d); b.Project != nil {
				out[b.Span.File] = true
			}
		}
	}
	return out
}

// related は Locator で直す前の関連する位置。
type related struct {
	span ir.Span
	msg  string
}

func (r *reporter) locate(s ir.Span) *source.Span {
	if r.loc == nil {
		return nil
	}
	ss, ok := r.loc(s)
	if !ok {
		return nil
	}
	return &ss
}

// report は IR の位置 span を持つ診断を足す。
func (r *reporter) report(sev diag.Severity, code string, span ir.Span, msg string, rel []related, data map[string]any) {
	if r.skip[span.File] {
		return
	}
	d := diag.Diagnostic{Severity: sev, Code: code, Message: msg, Data: data}
	if s := r.locate(span); s != nil {
		d.Span = s
	} else {
		d.File = span.File
	}
	for _, x := range rel {
		if s := r.locate(x.span); s != nil {
			d.Related = append(d.Related, diag.Related{Span: *s, Message: x.msg})
		}
	}
	r.diags = append(r.diags, d)
}

// reportFile は位置のない診断（hozo.toml のもの）を足す。
func (r *reporter) reportFile(sev diag.Severity, code, file, msg string) {
	r.diags = append(r.diags, diag.Diagnostic{Severity: sev, Code: code, Message: msg, File: file})
}

func (r *reporter) errorAt(code string, span ir.Span, msg string) {
	r.report(diag.Error, code, span, msg, nil, nil)
}

func (r *reporter) warnAt(code string, span ir.Span, msg string) {
	r.report(diag.Warning, code, span, msg, nil, nil)
}

// index は Program を引くための表。宣言はすべて FQN で引く。
type index struct {
	p     *ir.Program
	decls map[string]ir.Decl
	nsOf  map[string]string // 宣言の FQN → 名前空間の FQN
	// ops は、出現順の op。Program の宣言は値なので、ここのポインタは、検査の間の、op ごとに一つの写しを指す（op は、いつも、これを
	// 返す）。写しに書いた計算結果は、store で、Program に戻す。
	ops   []*ir.Op
	opsNS []string          // ops と同じ並びで、その名前空間
	opsAt [][2]int          // ops と同じ並びで、Program での位置（名前空間の番号、宣言の番号）
	opOf  map[string]*ir.Op // op の FQN → ops の要素
}

// store は、i 番目の op の写しを、Program と、宣言の表に戻す（写しに書いた計算結果を、Program に反映する）。
func (ix *index) store(i int) {
	at := ix.opsAt[i]
	ix.p.Namespaces[at[0]].Decls[at[1]] = *ix.ops[i]
	if ix.opOf[ix.ops[i].Name] == ix.ops[i] {
		ix.decls[ix.ops[i].Name] = *ix.ops[i]
	}
}

func newIndex(p *ir.Program) *index {
	ix := &index{p: p, decls: map[string]ir.Decl{}, nsOf: map[string]string{}, opOf: map[string]*ir.Op{}}
	if p == nil {
		return ix
	}
	for i := range p.Namespaces {
		ns := &p.Namespaces[i]
		for j, d := range ns.Decls {
			if d == nil {
				continue
			}
			name := ir.NameOf(d)
			prev, dup := ix.decls[name]
			if !dup || opDecorator(d) && !opDecorator(prev) {
				// 同じ FQN の Decorator が、付け先ごとに並ぶ（plugins/language/spec/ir-spec.hozo「デコレータの適用」）: 計算が引くのは op に付けた
				// 適用なので、付け先に op を持つものを残す
				ix.decls[name] = d
				ix.nsOf[name] = ns.Name
			}
			if o, ok := ir.As[ir.Op](d); ok {
				ix.ops = append(ix.ops, o)
				ix.opsNS = append(ix.opsNS, ns.Name)
				ix.opsAt = append(ix.opsAt, [2]int{i, j})
				if !dup {
					ix.opOf[name] = o
				}
			}
		}
	}
	return ix
}

// opDecorator は、d が、付け先に op を持つデコレータの宣言か。
func opDecorator(d ir.Decl) bool {
	dec, ok := ir.As[ir.Decorator](d)
	return ok && contains(dec.Targets, ir.DecoratorTarget(ir.TargetOp))
}

// op は FQN の op。op でなければ nil。
func (ix *index) op(fqn string) *ir.Op { return ix.opOf[fqn] }

// decorator は FQN のデコレータ。別名なら目的の汎用デコレータまで辿り、別名の引数を返す。
func (ix *index) decorator(fqn string) (*ir.Decorator, []ir.Arg) {
	var args []ir.Arg
	for depth := 0; depth < 16; depth++ {
		d, ok := ir.As[ir.Decorator](ix.decls[fqn])
		if !ok {
			return nil, nil
		}
		if d.Alias == nil {
			return d, args
		}
		if args == nil {
			args = d.Alias.Args
		}
		fqn = d.Alias.Target
	}
	return nil, nil
}

// bodiedDecorators は、o に付いたデコレータのうち、本体のあるもの（Op.decorators の順。名前付きのデコレータは、汎用の側）。
func (ix *index) bodiedDecorators(o *ir.Op) []*ir.Decorator {
	var out []*ir.Decorator
	for _, app := range o.Decorators {
		if d, _ := ix.decorator(app.Decorator); d != nil && d.Body != nil {
			out = append(out, d)
		}
	}
	return out
}

func (ix *index) model(fqn string) *ir.Model {
	m, _ := ir.As[ir.Model](ix.decls[fqn])
	return m
}

func (ix *index) state(fqn string) *ir.State {
	s, _ := ir.As[ir.State](ix.decls[fqn])
	return s
}

func (ix *index) effect(fqn string) *ir.Effect {
	e, _ := ir.As[ir.Effect](ix.decls[fqn])
	return e
}

// readStates は reads の要素ごとの状態（read の宣言ならその宛先、直に書いた状態ならその状態。main/spec/check.hozo「節に書く要素」）を
// 同じ順に並べ、重複を最初の出現に寄せたもの。宛先の決まらない read は飛ばす。
func (ix *index) readStates(refs []ir.ReadRef) []string {
	var out []string
	for _, r := range refs {
		state := ""
		switch x := r.(type) {
		case ir.DirectRead:
			state = x.State
		case ir.NamedRead:
			if d, ok := ir.As[ir.Read](ix.decls[x.Read]); ok {
				state = ir.Val(d.State)
			}
		}
		if state != "" {
			out = appendUnique(out, state)
		}
	}
	return out
}

// namespaceOf は宣言 FQN の名前空間。知らない宣言なら FQN の最後のセグメントを落としたもの。
func (ix *index) namespaceOf(fqn string) string {
	if ns, ok := ix.nsOf[fqn]; ok {
		return ns
	}
	return parentOf(fqn)
}

// parentOf は FQN の親。"server.admin" → "server"、"server" → ""。
func parentOf(fqn string) string {
	i := strings.LastIndexByte(fqn, '.')
	if i < 0 {
		return ""
	}
	return fqn[:i]
}

// shortName は FQN の最後のセグメント。
func shortName(fqn string) string {
	i := strings.LastIndexByte(fqn, '.')
	if i < 0 {
		return fqn
	}
	return fqn[i+1:]
}

// isDescendant は ns が root と等しいか、root の子孫か（`**` の意味。§5.3）。
func isDescendant(ns, root string) bool {
	return ns == root || strings.HasPrefix(ns, root+".")
}

// modelOf は型が model への ref（または model の optional）なら、その model。
func (ix *index) modelOf(t ir.Type) *ir.Model {
	if o, ok := t.(ir.OptionalType); ok {
		t = o.Of
	}
	if r, ok := t.(ir.RefType); ok {
		return ix.model(r.Target)
	}
	return nil
}

// placedModel は、型 t の位置に置いたレコードリテラルを、当てはめる model: 値が union のアームに入っていれば（arm。
// main/spec/types.hozo「union に入れる」）、そのアームの型の model。そうでなければ、t の model。
func (ix *index) placedModel(t ir.Type, arm *ir.ArmRef) *ir.Model {
	if arm == nil {
		return ix.modelOf(t)
	}
	u, _ := ir.As[ir.Union](ix.decls[arm.Union])
	if u == nil {
		return nil
	}
	for _, a := range u.Arms {
		if a.Name == arm.Arm {
			return ix.modelOf(a.Type)
		}
	}
	return nil
}

func isOptional(t ir.Type) bool {
	_, ok := t.(ir.OptionalType)
	return ok
}

// joinNames は FQN の列を「、」でつなぐ（メッセージ用）。
func joinNames(names []string) string {
	return strings.Join(names, "、")
}

// joinPath はパスを "in.token" の形にする（メッセージ用）。
func joinPath(path []string) string {
	return strings.Join(path, ".")
}

// contains は列に s があるか。
func contains[T comparable](list []T, s T) bool {
	for _, x := range list {
		if x == s {
			return true
		}
	}
	return false
}

// appendUnique は列に s がなければ末尾に足す。
func appendUnique[T comparable](list []T, s T) []T {
	if contains(list, s) {
		return list
	}
	return append(list, s)
}

// pathEqual はパスが等しいか。
func pathEqual(a, b []string) bool {
	if len(a) != len(b) {
		return false
	}
	for i := range a {
		if a[i] != b[i] {
			return false
		}
	}
	return true
}

// hasPath は BoundPosition の列に path があるか。
func hasPath(bound []ir.BoundPosition, path []string) bool {
	for _, b := range bound {
		if pathEqual(b.Path, path) {
			return true
		}
	}
	return false
}

func sprintf(format string, args ...any) string { return fmt.Sprintf(format, args...) }
