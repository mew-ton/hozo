package check

import (
	"fmt"
	"strings"

	"github.com/mew-ton/hozo/main/internal/config"
	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/main/internal/source"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// Locator は IR の Span（行・列）を診断用のバイトオフセット Span に変換する。
type Locator func(ir.Span) (source.Span, bool)

// FileSetLocator は fs から行・列をオフセットに戻す Locator を作る。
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

// Checker は検査の設定。零値は位置を変換せず File のみ設定する。
type Checker struct {
	Locate Locator
	// Outer は別プロジェクト op の外向き署名（IR の Op.Signature は内向きのため別渡しする）。
	Outer map[string]ir.Signature
}

// OuterSignatures は export op の外向き署名（v ≠ ns(O)）を FQN マップで返す。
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

// Check は Compute を行ったうえで規則を検査する（診断は IR 順）。
func Check(p *ir.Program, cfg *config.Config) []diag.Diagnostic {
	return Checker{}.Check(p, cfg)
}

// CheckUnsupported は CFG_REQ2（マニフェストの unsupported デコレータ適用）を検査する。
func CheckUnsupported(p *ir.Program, ns string, files []string, unsupported []string) []diag.Diagnostic {
	return Checker{}.CheckUnsupported(p, ns, files, unsupported)
}

// CheckUninterpreted は CFG_REQ19（interpreted にない非 @hint・非本体デコレータ適用）を検査する。
func (c Checker) CheckUninterpreted(p *ir.Program, ns string, files []string, interpreted map[string]bool) []diag.Diagnostic {
	if p == nil {
		return nil
	}
	r := &reporter{loc: c.Locate}
	checkUninterpreted(newIndex(p), ns, files, interpreted, r)
	return r.diags
}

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

func (c Checker) CheckUnsupported(p *ir.Program, ns string, files []string, unsupported []string) []diag.Diagnostic {
	if p == nil {
		return nil
	}
	r := &reporter{loc: c.Locate}
	checkUnsupported(newIndex(p), ns, files, unsupported, r)
	return r.diags
}

type reporter struct {
	loc   Locator
	diags []diag.Diagnostic
	// skip は別プロジェクト宣言のファイル（相手の仕様検査は相手のプロジェクトで行うため報告しない）。
	skip map[string]bool
}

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

func (r *reporter) reportFile(sev diag.Severity, code, file, msg string) {
	r.diags = append(r.diags, diag.Diagnostic{Severity: sev, Code: code, Message: msg, File: file})
}

func (r *reporter) errorAt(code string, span ir.Span, msg string) {
	r.report(diag.Error, code, span, msg, nil, nil)
}

func (r *reporter) warnAt(code string, span ir.Span, msg string) {
	r.report(diag.Warning, code, span, msg, nil, nil)
}

// index は Program の FQN 索引。
type index struct {
	p     *ir.Program
	decls map[string]ir.Decl
	nsOf  map[string]string // 宣言の FQN → 名前空間の FQN
	// ops は出現順の op の写し（Program は値保持のため、計算後に store で書き戻す）。
	ops   []*ir.Op
	opsNS []string          // ops と同じ並びで、その名前空間
	opsAt [][2]int          // ops と同じ並びで、Program での位置（名前空間の番号、宣言の番号）
	opOf  map[string]*ir.Op // op の FQN → ops の要素
}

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
				// 同一 FQN の Decorator が付け先ごとに並ぶため、op 計算で使う op 付け先のものを残す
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

func opDecorator(d ir.Decl) bool {
	dec, ok := ir.As[ir.Decorator](d)
	return ok && contains(dec.Targets, ir.DecoratorTarget(ir.TargetOp))
}

func (ix *index) op(fqn string) *ir.Op { return ix.opOf[fqn] }

// decorator は別名なら汎用デコレータまで辿り、固定引数を返す。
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

// bodiedDecorators は o に付いた本体のあるデコレータ列（名前付きは汎用の側）。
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

// readStates は reads 要素を宛先状態 FQN に展開して重複を除く（宛先未定の read は飛ばす）。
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

func (ix *index) namespaceOf(fqn string) string {
	if ns, ok := ix.nsOf[fqn]; ok {
		return ns
	}
	return parentOf(fqn)
}

func parentOf(fqn string) string {
	i := strings.LastIndexByte(fqn, '.')
	if i < 0 {
		return ""
	}
	return fqn[:i]
}

func shortName(fqn string) string {
	i := strings.LastIndexByte(fqn, '.')
	if i < 0 {
		return fqn
	}
	return fqn[i+1:]
}

// isDescendant は ns が root と等しいか子孫か（`**` の照合）。
func isDescendant(ns, root string) bool {
	return ns == root || strings.HasPrefix(ns, root+".")
}

func (ix *index) modelOf(t ir.Type) *ir.Model {
	if o, ok := t.(ir.OptionalType); ok {
		t = o.Of
	}
	if r, ok := t.(ir.RefType); ok {
		return ix.model(r.Target)
	}
	return nil
}

// placedModel はレコードリテラルを当てはめる model（union アームに入っていればそのアーム型の model）。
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

func joinNames(names []string) string {
	return strings.Join(names, "、")
}

func joinPath(path []string) string {
	return strings.Join(path, ".")
}

func contains[T comparable](list []T, s T) bool {
	for _, x := range list {
		if x == s {
			return true
		}
	}
	return false
}

func appendUnique[T comparable](list []T, s T) []T {
	if contains(list, s) {
		return list
	}
	return append(list, s)
}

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

func hasPath(bound []ir.BoundPosition, path []string) bool {
	for _, b := range bound {
		if pathEqual(b.Path, path) {
			return true
		}
	}
	return false
}

func sprintf(format string, args ...any) string { return fmt.Sprintf(format, args...) }
