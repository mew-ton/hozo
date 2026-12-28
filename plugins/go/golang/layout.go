package golang

import (
	"fmt"
	"path"
	"path/filepath"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// innerDir は内部パッケージのディレクトリ名・パッケージ名（GO_REQ2）。
const innerDir = "inner"

// typesDir は型パッケージのディレクトリ名・パッケージ名（GO_REQ2）。
const typesDir = "types"

// testSuffix はテストパッケージ名の接尾辞（GO_REQ12）。
const testSuffix = "test"

// Layout は出力 (U, N) の入口・定義・型・テスト各パッケージの配置（GO_REQ2）。
type Layout struct {
	Namespace            string
	Dir                  string
	EntryPath, EntryName string
	// HasInner は N に非 export の op があり inner パッケージを分けるか。
	HasInner                 bool
	DefDir, DefPath, DefName string
	// HasTypes は N が op / read / effect / state を持ち types パッケージを分けるか（GO_REQ2）。
	HasTypes                       bool
	TypesDir, TypesPath, TypesName string
	// TestDir / TestPath / TestName はテストパッケージ（`<Dir>/<EntryName>test`）の配置（GO_REQ12）。
	TestDir, TestPath, TestName string
}

// LayoutOf は view の出力 (U, N) の配置を返す（GO_REQ2 / GO_REQ22）。
func LayoutOf(view *ir.View) (*Layout, error) {
	hasInner := false
	for _, o := range ShapeOf(view).Ops {
		hasInner = hasInner || !o.Exported
	}
	return layout(view.Viewer, view.Config, hasInner, HasFuncs(&view.Program, view.Viewer))
}

// HasFuncs は名前空間が op / read / effect / state を 1 つでも持つか返す（単位の in は見ない: GO_REQ2）。
func HasFuncs(p *ir.Program, namespace string) bool {
	if p == nil {
		return false
	}
	ns := p.Namespace(namespace)
	if ns == nil {
		return false
	}
	for _, d := range ns.Decls {
		switch d.(type) {
		case ir.Op, ir.Read, ir.Effect, ir.State:
			return true
		}
	}
	return false
}

// HomeOf は view の単位から見た名前空間 namespace の型置き場を返す（自単位優先、なければ同基底の最初の単位、それもなければ
// 別のプロジェクト、語彙のオーナーの順）。
// 別単位の in は View にないため、HasInner / Def* は in 省略前提の値になる（入口 import には影響しない）。
func HomeOf(view *ir.View, namespace string) (*Layout, bool, error) {
	if namespace == view.Viewer {
		l, err := LayoutOf(view)
		return l, err == nil, err
	}
	var home *ir.NamespaceConfig
	list := view.Namespaces[namespace]
	for i := range list {
		if int(list[i].Index) == int(view.Config.Index) {
			home = &list[i]
			break
		}
	}
	for i := range list {
		if home == nil && list[i].Base == view.Config.Base {
			home = &list[i]
		}
	}
	if home == nil {
		outside, found, err := outsideHome(view, namespace)
		if !found || err != nil {
			return nil, false, err
		}
		home = &outside
	}
	inUnit := func(*ir.Op) bool { return true }
	if int(home.Index) == int(view.Config.Index) {
		inUnit = fileSet(view.Files)
	}
	hasInner := false
	for _, o := range shapeOf(&view.Program, namespace, inUnit, home.Seams).Ops {
		hasInner = hasInner || !o.Exported
	}
	l, err := layout(namespace, *home, hasInner, HasFuncs(&view.Program, namespace))
	return l, err == nil, err
}

// outsideHome は別のプロジェクト、なければ語彙のオーナーの、基底が同じ最初の単位を返す。import パスは相手の module から
// 組むので、Dir を相手のルートからの相対パスに直す。
func outsideHome(view *ir.View, namespace string) (ir.NamespaceConfig, bool, error) {
	type root struct {
		dir        string
		namespaces ir.NamespaceConfigs
	}
	var roots []root
	for _, p := range view.Program.Projects {
		roots = append(roots, root{p.Dir, p.Namespaces})
	}
	for _, o := range view.Program.VocabularyOwners {
		roots = append(roots, root{o.Dir, o.Namespaces})
	}
	for _, r := range roots {
		for _, c := range r.namespaces[namespace] {
			if c.Base != view.Config.Base {
				continue
			}
			rel, err := filepath.Rel(filepath.FromSlash(r.dir), filepath.FromSlash(c.Dir))
			if err != nil || rel == ".." || strings.HasPrefix(filepath.ToSlash(rel), "../") {
				return c, true, fmt.Errorf("出力先 %s が、プロジェクト %s の下にない", c.Dir, r.dir)
			}
			c.Dir = filepath.ToSlash(rel)
			return c, true, nil
		}
	}
	return ir.NamespaceConfig{}, false, nil
}

func layout(namespace string, cfg ir.NamespaceConfig, hasInner, hasTypes bool) (*Layout, error) {
	dir := path.Clean(filepath.ToSlash(cfg.Dir))
	module, err := ModuleOf(cfg)
	if err != nil {
		return nil, err
	}
	entry := ImportPath(module, dir)
	l := &Layout{Namespace: namespace, Dir: dir, EntryPath: entry, EntryName: PackageName(namespace), HasInner: hasInner}
	l.DefDir, l.DefPath, l.DefName = l.Dir, l.EntryPath, l.EntryName
	l.TestName = l.EntryName + testSuffix
	l.TestDir, l.TestPath = path.Join(dir, l.TestName), entry+"/"+l.TestName
	if hasInner {
		l.DefDir, l.DefPath, l.DefName = path.Join(dir, innerDir), entry+"/"+innerDir, innerDir
	}
	l.TypesDir, l.TypesPath, l.TypesName = l.Dir, l.EntryPath, l.EntryName
	if hasTypes {
		l.HasTypes = true
		l.TypesDir, l.TypesPath, l.TypesName = path.Join(dir, typesDir), entry+"/"+typesDir, typesDir
	}
	return l, nil
}

func fileSet(files []string) func(*ir.Op) bool {
	set := make(map[string]bool, len(files))
	for _, f := range files {
		set[f] = true
	}
	return func(o *ir.Op) bool { return set[o.Span.File] }
}
