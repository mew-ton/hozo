package golang

import (
	"fmt"
	"path"
	"sort"
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// Imports は生成ファイル 1 つ分の import 集合を管理する（GO_REQ2）。
// 名前衝突時は 2, 3, ... を付与し、Canonical で足す順序に依存しない決定的な別名付けを行う。
type Imports struct {
	view    *ir.View
	layout  *Layout
	inDef   bool
	inTypes bool
	// outside はテストパッケージなど出力外パッケージ用（自名前空間 N も入口パッケージで修飾する）。
	outside bool

	paths    map[string]string // import パス → 使う名前
	names    map[string]string // 使う名前 → import パス（import に使わせない名前は ""）
	reserved []string          // Reserve で足した、import に使わせない名前
	pkgNames map[string]string // import パス → パッケージの名前（Add に渡されたもの）
	nsOf     map[string]string // 名前空間のパッケージの import パス → 名前空間の FQN
	named    map[string]bool   // いつも名前を書いて import するパス（テストのパッケージから見た、N の入口のパッケージ）
	declNS   map[string]string // 宣言の FQN → 宣言した名前空間（view.Program から。最初に引いたときに作る）
	homes    map[string]*Layout
	err      error
}

// basePrivateNames は定義パッケージに生成する小文字非公開名（import 名との衝突をコンパイルエラー回避のため禁止する: GO_REQ7 / GO_REQ8）。
var basePrivateNames = []string{"ops", "ptr"}

// NewImports は定義または入口パッケージのファイル用 Imports を作る（inDef=false では inner を予約する）。
func NewImports(view *ir.View, layout *Layout, inDef bool) *Imports {
	return &Imports{view: view, layout: layout, inDef: inDef}
}

// NewTypesImports は型パッケージ用 Imports を作る（HasTypes=false では NewImports(..., true) と同じ: GO_REQ2）。
func NewTypesImports(view *ir.View, layout *Layout) *Imports {
	return &Imports{view: view, layout: layout, inDef: true, inTypes: true}
}

// NewTestImports はテストパッケージ用 Imports を作る（N の入口パッケージを常に明示別名付きで import する: GO_REQ12）。
func NewTestImports(view *ir.View, layout *Layout) *Imports {
	return &Imports{view: view, layout: layout, outside: true}
}

func (im *Imports) init() {
	if im.paths != nil {
		return
	}
	im.paths, im.names, im.pkgNames, im.nsOf = map[string]string{}, map[string]string{}, map[string]string{}, map[string]string{}
	im.named = map[string]bool{}
	for _, name := range basePrivateNames {
		im.names[name] = ""
	}
	for _, name := range im.reserved {
		im.names[name] = ""
	}
	if im.layout != nil && im.layout.HasInner && !im.inDef {
		im.names[innerDir] = im.layout.DefPath
	}
	if im.layout != nil && im.layout.HasTypes && !im.inTypes && !im.outside {
		im.names[typesDir] = im.layout.TypesPath
	}
}

// Reserve は関数本体内の固定識別子（o / ctx / err 等）がパッケージ名を隠すのを防ぐため import 名から除外する（GO_REQ2）。
func (im *Imports) Reserve(names ...string) {
	im.reserved = append(im.reserved, names...)
	if im.paths != nil {
		for _, name := range names {
			if _, taken := im.names[name]; !taken {
				im.names[name] = ""
			}
		}
	}
}

// Add は pkgPath を追加し、その修飾名を返す（衝突時は末尾に 2, 3, ... を付与）。
func (im *Imports) Add(pkgPath, pkgName string) string {
	im.init()
	if name, ok := im.paths[pkgPath]; ok {
		return name
	}
	name := pkgName
	for i := 2; ; i++ {
		if p, taken := im.names[name]; !taken || p == pkgPath {
			break
		}
		name = pkgName + strconv.Itoa(i)
	}
	im.paths[pkgPath] = name
	im.names[name] = pkgPath
	im.pkgNames[pkgPath] = pkgName
	return name
}

func (im *Imports) Name(pkgPath string) string {
	if im == nil {
		return ""
	}
	return im.paths[pkgPath]
}

func (im *Imports) Paths() []string {
	if im == nil {
		return nil
	}
	ps := make([]string, 0, len(im.paths))
	for p := range im.paths {
		ps = append(ps, p)
	}
	sort.Strings(ps)
	return ps
}

// Names は import 修飾名一覧を辞書順で返す（局所名回避用: GO_REQ3）。
func (im *Imports) Names() []string {
	if im == nil {
		return nil
	}
	ns := make([]string, 0, len(im.paths))
	for _, n := range im.paths {
		ns = append(ns, n)
	}
	sort.Strings(ns)
	return ns
}

// Render は標準ライブラリ・空行・外部パッケージの順で import ブロックを整形して返す。
func (im *Imports) Render() string {
	ps := im.Paths()
	if len(ps) == 0 {
		return ""
	}
	line := func(p string) string {
		if name := im.paths[p]; name != path.Base(p) || im.named[p] {
			return name + " " + strconv.Quote(p)
		}
		return strconv.Quote(p)
	}
	if len(ps) == 1 {
		return "import " + line(ps[0]) + "\n"
	}
	var std, other []string
	for _, p := range ps {
		if isStdlib(p) {
			std = append(std, p)
		} else {
			other = append(other, p)
		}
	}
	var b strings.Builder
	b.WriteString("import (\n")
	for _, p := range std {
		b.WriteString("\t" + line(p) + "\n")
	}
	if len(std) > 0 && len(other) > 0 {
		b.WriteString("\n")
	}
	for _, p := range other {
		b.WriteString("\t" + line(p) + "\n")
	}
	b.WriteString(")\n")
	return b.String()
}

// Canonical は非名前空間パッケージ→名前空間パッケージ（FQN 辞書順）の順で登録し直した Imports を返す（GO_REQ2）。
func (im *Imports) Canonical() *Imports {
	out := &Imports{view: im.view, layout: im.layout, inDef: im.inDef, inTypes: im.inTypes, outside: im.outside, declNS: im.declNS, homes: im.homes,
		reserved: append([]string(nil), im.reserved...)}
	out.init()
	var plain, spaces []string
	for _, p := range im.Paths() {
		if _, isNS := im.nsOf[p]; isNS {
			spaces = append(spaces, p)
		} else {
			plain = append(plain, p)
		}
	}
	sort.SliceStable(spaces, func(i, j int) bool { return im.nsOf[spaces[i]] < im.nsOf[spaces[j]] })
	for _, p := range plain {
		out.Add(p, im.pkgNames[p])
	}
	for _, p := range spaces {
		out.Add(p, im.pkgNames[p])
		out.nsOf[p] = im.nsOf[p]
		out.named[p] = im.named[p]
	}
	return out
}

// Qualifier は名前空間の宣言を修飾する前置き（`<pkg>.` または ""）を返す。置き場未解決時は Err に記録する。
func (im *Imports) Qualifier(namespace string) string {
	if im == nil || im.view == nil {
		return ""
	}
	if namespace == im.view.Viewer {
		if !im.outside || im.layout == nil {
			return ""
		}
		im.init()
		name := im.Add(im.layout.EntryPath, im.layout.EntryName)
		im.nsOf[im.layout.EntryPath] = namespace
		im.named[im.layout.EntryPath] = true
		return name + "."
	}
	home := im.home(namespace)
	if home == nil {
		return ""
	}
	im.init()
	// 他名前空間の型・分類は型パッケージから参照する（テストパッケージのみ入口から: GO_REQ2）
	pkgPath := home.TypesPath
	if im.outside {
		pkgPath = home.EntryPath
	}
	name := im.Add(pkgPath, home.EntryName)
	im.nsOf[pkgPath] = namespace
	return name + "."
}

// Err は型置き場未解決（CFG_REQ15 通過後の内部異常）または ErrNoModule の最初のエラーを返す。
func (im *Imports) Err() error {
	if im == nil {
		return nil
	}
	return im.err
}

func (im *Imports) program() *ir.Program {
	if im == nil || im.view == nil {
		return nil
	}
	return &im.view.Program
}

func (im *Imports) namespaceOf(fqn string) string {
	if p := im.program(); p != nil {
		if im.declNS == nil {
			im.declNS = map[string]string{}
			for i := range p.Namespaces {
				for _, d := range p.Namespaces[i].Decls {
					if d == nil {
						continue
					}
					if _, dup := im.declNS[ir.Base(d).Name]; !dup {
						im.declNS[ir.Base(d).Name] = p.Namespaces[i].Name
					}
				}
			}
		}
		if ns, ok := im.declNS[fqn]; ok {
			return ns
		}
	}
	return guessNamespace(fqn)
}

func (im *Imports) home(namespace string) *Layout {
	if l, ok := im.homes[namespace]; ok {
		return l
	}
	l, ok, err := HomeOf(im.view, namespace)
	switch {
	case err != nil:
		if im.err == nil {
			im.err = fmt.Errorf("名前空間 %s の型の置き場: %w", namespace, err)
		}
		l = nil
	case !ok:
		if im.err == nil {
			im.err = fmt.Errorf("名前空間 %s の型の置き場がない（基底 %s の単位が、%s を出力していない）", namespace, im.view.Config.Base, namespace)
		}
		l = nil
	}
	if im.homes == nil {
		im.homes = map[string]*Layout{}
	}
	im.homes[namespace] = l
	return l
}

func (im *Imports) ref(fqn string) string {
	if im == nil || im.view == nil {
		return TypeName(fqn, guessNamespace(fqn))
	}
	ns := im.namespaceOf(fqn)
	return im.Qualifier(ns) + TypeName(fqn, ns)
}

func isStdlib(p string) bool {
	first := p
	if i := strings.IndexByte(p, '/'); i >= 0 {
		first = p[:i]
	}
	return !strings.Contains(first, ".")
}
