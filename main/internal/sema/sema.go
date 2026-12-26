package sema

import (
	"fmt"
	"sort"
	"strings"

	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/main/internal/source"
	"github.com/mew-ton/hozo/main/internal/syntax/ast"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// Result は Analyze の結果。
type Result struct {
	// Program は正規化した IR（Op.Signature と Call.Bound は零値のまま）。
	Program *ir.Program
	// Refs は解決した参照（解決した名前のセグメントごとに 1 件）。
	Refs  []Ref
	Diags []diag.Diagnostic
}

type Ref struct {
	Span   source.Span
	Target Target
}

type TargetKind int

const (
	TargetDecl TargetKind = iota
	TargetField
	TargetArm
	TargetCase
	TargetDecoratorParam
	TargetBinding
	TargetOpParam
	TargetNamespace
)

func (k TargetKind) String() string {
	switch k {
	case TargetDecl:
		return "decl"
	case TargetField:
		return "field"
	case TargetArm:
		return "arm"
	case TargetCase:
		return "case"
	case TargetDecoratorParam:
		return "decoratorParam"
	case TargetBinding:
		return "binding"
	case TargetOpParam:
		return "opParam"
	case TargetNamespace:
		return "namespace"
	}
	return "?"
}

type Target struct {
	Kind TargetKind
	// Decl は対象（またはその持ち主）の宣言 FQN、TargetNamespace では名前空間の FQN。
	Decl string
	// Name はメンバー・引数・束縛の名前（TargetDecl / TargetNamespace では空）。
	Name string
	// Span は定義側名前トークンの範囲。
	Span source.Span
}

// Analyze は構文木列から IR を構築する。ファイルはユーザーファイル辞書順 → "hozo:" 語彙辞書順に並べ替える。
func Analyze(fs *source.FileSet, files []*ast.File) *Result {
	return analyze(fs, files).result()
}

// Options は別プロジェクトから読み込んだ宣言の扱い（零値ならすべて自プロジェクト扱い）。
type Options struct {
	// External は別プロジェクト由来ファイル → Projects の添字。
	External map[source.FileID]int
	// Hidden は外部宣言のうち自プロジェクトから直接参照できない FQN（外部ファイル内からは参照可）。
	Hidden   map[string]bool
	Projects []ir.Project
	// ConfigFile は外部プロジェクト間の名前衝突（RES_REQ6）に付ける設定ファイルパス。
	ConfigFile string
}

// AnalyzeWith は外部プロジェクト情報（Options）付きで解析し、外部宣言に IR の project を付与する。
func AnalyzeWith(fs *source.FileSet, files []*ast.File, opts Options) *Result {
	return analyzeWith(fs, files, opts).result()
}

// analyze はテストから analyzer の内部状態を参照するために分けている。
func analyze(fs *source.FileSet, files []*ast.File) *analyzer {
	return analyzeWith(fs, files, Options{})
}

func analyzeWith(fs *source.FileSet, files []*ast.File, opts Options) *analyzer {
	a := newAnalyzer(fs, files)
	a.opts = opts
	a.buildTable()
	a.lowerAll()
	a.lowerApplications()
	a.lowerCarriedCalls()
	a.finalizeModels()
	a.checkFiniteTypes()
	a.checkNarrowedCycles()
	a.checkNeverOps()
	a.lowerWirings()
	a.checkPendingCaseTypes()
	return a
}

type analyzer struct {
	opts      Options
	fs        *source.FileSet
	files     []*ast.File
	fileOrder map[source.FileID]int

	global  *namespace
	nss     map[string]*namespace // FQN → 名前空間（暗黙の親を含む）
	nsOrder []*namespace          // 出現順（先頭はグローバル）
	// vocabNS は語彙が宣言した名前空間 FQN → 最初に宣言した語彙ファイル（RES_REQ8）。
	vocabNS map[string]source.FileID
	syms    map[string]*symbol   // FQN → 表に残った宣言
	models  map[string]*ir.Model // 合成 model を含む全 model
	fields  map[string]map[string]source.Span

	pendingBinds     []pendingBind
	binds            []ir.Bind
	sites            []*appSite
	wirings          []*wiringJob
	bodies           []*modelJob
	neverOps         []*neverOp
	carriers         map[*ir.Op][]carrier
	callCarriers     []*callCarrier
	pendingCaseTypes []pendingCaseType

	// callArgs は呼び出し引数の評価深さ（引数内の BIND_REQ4 は bind を解決する check 側で検査する）。
	callArgs int
	// listTypes は当てはめた並びリテラルの型（配線後に fixLists で IR へ反映する）。
	listTypes map[ir.Span]ir.Type
	// records は fitRecord の入れ子深さ（BIND_REQ4 は最外リテラルでまとめて報告する）。
	records int

	diags []diag.Diagnostic
	refs  []Ref
}

func newAnalyzer(fs *source.FileSet, files []*ast.File) *analyzer {
	a := &analyzer{
		fs:        fs,
		fileOrder: map[source.FileID]int{},
		nss:       map[string]*namespace{},
		syms:      map[string]*symbol{},
		models:    map[string]*ir.Model{},
		listTypes: map[ir.Span]ir.Type{},
		fields:    map[string]map[string]source.Span{},
		carriers:  map[*ir.Op][]carrier{},
	}
	a.files = sortFiles(fs, files)
	for i, f := range a.files {
		a.fileOrder[f.Span.File] = i
	}
	a.global = &namespace{declared: true, children: map[string]*namespace{}, syms: map[string]*symbol{}}
	a.nss[""] = a.global
	a.nsOrder = []*namespace{a.global}
	return a
}

func sortFiles(fs *source.FileSet, files []*ast.File) []*ast.File {
	out := make([]*ast.File, 0, len(files))
	for _, f := range files {
		if f != nil {
			out = append(out, f)
		}
	}
	sort.SliceStable(out, func(i, j int) bool {
		return diag.PathOrder(fs.Path(out[i].Span.File), fs.Path(out[j].Span.File)) < 0
	})
	return out
}

func (a *analyzer) result() *Result {
	p := &ir.Program{Version: ir.Version, Binds: a.binds, Projects: append([]ir.Project{}, a.opts.Projects...), VocabularyOwners: []ir.VocabularyOwner{}}
	for _, ns := range a.nsOrder {
		if !ns.declared && ns != a.global {
			continue
		}
		n := ir.Namespace{Name: ns.fqn, Description: ns.description}
		for _, s := range ns.order {
			if s.decl != nil {
				n.Decls = append(n.Decls, a.placed(s, s.decl))
			}
			for _, m := range s.synthesized {
				n.Decls = append(n.Decls, a.placed(s, m))
			}
		}
		p.Namespaces = append(p.Namespaces, n)
	}
	diag.Sort(a.diags, a.fs, nil)
	sort.SliceStable(a.refs, func(i, j int) bool {
		ri, rj := a.refs[i].Span, a.refs[j].Span
		if ri.File != rj.File {
			return a.fileOrder[ri.File] < a.fileOrder[rj.File]
		}
		return ri.Start < rj.Start
	})
	return &Result{Program: p, Refs: a.refs, Diags: a.diags}
}

func (a *analyzer) report(sev diag.Severity, code string, span source.Span, format string, args ...any) *diag.Diagnostic {
	s := span
	a.diags = append(a.diags, diag.Diagnostic{Severity: sev, Code: code, Message: fmt.Sprintf(format, args...), Span: &s})
	return &a.diags[len(a.diags)-1]
}

func (a *analyzer) errorf(code string, span source.Span, format string, args ...any) *diag.Diagnostic {
	return a.report(diag.Error, code, span, format, args...)
}

func (a *analyzer) warnf(code string, span source.Span, format string, args ...any) *diag.Diagnostic {
	return a.report(diag.Warning, code, span, format, args...)
}

func (a *analyzer) irSpan(s source.Span) ir.Span {
	return ir.Span{
		File:  a.fs.Path(s.File),
		Start: irPos(a.fs.Position(s.File, s.Start)),
		End:   irPos(a.fs.Position(s.File, s.End)),
	}
}

func irPos(p source.Pos) ir.Pos { return ir.Pos{Line: int64(p.Line), Col: int64(p.Col)} }

func (a *analyzer) external(f source.FileID) bool {
	_, ok := a.opts.External[f]
	return ok
}

func (a *analyzer) visible(s *symbol, from source.FileID) bool {
	return !s.hidden || a.external(from)
}

func (a *analyzer) placed(s *symbol, b building) ir.Decl {
	d := frozen(b)
	if !s.external {
		return d
	}
	return withProject(d, int64(s.project))
}

func (a *analyzer) isVocab(f source.FileID) bool {
	return strings.HasPrefix(a.fs.Path(f), "hozo:")
}

func (a *analyzer) addRef(span source.Span, t Target) {
	a.refs = append(a.refs, Ref{Span: span, Target: t})
}

func (a *analyzer) text(s source.Span) string {
	content := a.fs.Content(s.File)
	if int(s.Start) < 0 || int(s.End) > len(content) || s.Start > s.End {
		return ""
	}
	return string(content[s.Start:s.End])
}

func join(parts []string) string { return strings.Join(parts, ", ") }
