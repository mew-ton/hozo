package rustlang

import (
	"errors"
	"fmt"
	"path"
	"path/filepath"
	"regexp"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// トランスパイラ rust のオプションキーと既定値（RUST_REQ19）。crate は別クレートから参照される場合のみ指定する。
const (
	OptionSourceDir  = "source_dir"
	OptionCrate      = "crate"
	DefaultSourceDir = "src"
)

// Options はトランスパイラ rust の全オプションキー（RUST_REQ19）。
var Options = []string{OptionSourceDir, OptionCrate}

// Error.Code に用いるエラーコード。
const (
	codeModuleName = "RUST_REQ17"
	codeSourceDir  = "RUST_REQ20"
)

// BaseModules は基底が出力するモジュール名一覧（辞書順: RUST_REQ2）。
var BaseModules = []string{"classify", "ops", "states", "types", "wiring"}

// IsBaseOrTestModule は基底モジュールまたはテストモジュール（testkit）の名前か返す（RUST_REQ18 / RUST_REQ20）。
func IsBaseOrTestModule(name string) bool {
	if name == TestModule {
		return true
	}
	for _, b := range BaseModules {
		if b == name {
			return true
		}
	}
	return false
}

// AmbientModule は人が ambient 型を置くクレートルート直下のモジュール名（RUST_REQ4 / RUST_REQ17）。
const AmbientModule = "ambient"

// AmbientPath は ambient 型の人が書く置き場パス（`crate::ambient::<ns>::<Type>`）を返す。
func AmbientPath(namespace, typeName string) string {
	parts := []string{"crate", AmbientModule}
	if namespace != "" {
		for _, seg := range strings.Split(namespace, ".") {
			parts = append(parts, Ident(seg))
		}
	}
	return strings.Join(append(parts, typeName), "::")
}

// crateNames は基底が完全パス先頭に用いる予約クレート名（RUST_REQ17）。
var crateNames = map[string]bool{"std": true, "hozo_runtime": true, "serde": true, "serde_json": true}

func IsReservedCrate(name string) bool { return crateNames[name] }

// moduleNameRE は Rust モジュール名の字句形式（RUST_REQ17）。
var moduleNameRE = regexp.MustCompile(`^[a-z_][a-z0-9_]*$`)

// ModuleNameProblem はディレクトリ名が Rust モジュール名にできない理由を返す（RUST_REQ17）。
func ModuleNameProblem(name string) string {
	switch {
	case !moduleNameRE.MatchString(name) || name == "_":
		return "ASCII の小文字か _ で始まり、ASCII の小文字と数字と _ が続く名前でない"
	case keywords[name]:
		return "Rust の予約語"
	case crateNames[name]:
		return "基底のファイルが、完全なパスの頭に書くクレートの名前"
	}
	return ""
}

// CrateNameProblem はオプション crate に使えない理由を返す（基底ファイル名と同名だと mod.rs でクレートを引けなくなる: RUST_REQ20）。
func CrateNameProblem(name string) string {
	if why := ModuleNameProblem(name); why != "" {
		return why
	}
	if IsBaseOrTestModule(name) {
		return "基底のファイルか、テストのモジュールの名前"
	}
	return ""
}

// CrateOf は出力設定のオプション crate を返す（未指定時は "" で ok=true）。
func CrateOf(cfg ir.NamespaceConfig) (name string, raw any, ok bool, why string) {
	v, written := cfg.Options[cfg.Base][OptionCrate]
	if !written {
		return "", nil, true, ""
	}
	s, isString := v.(string)
	switch {
	case !isString:
		return "", v, false, "文字列でない"
	case s == "":
		return "", v, false, "空"
	}
	if why := CrateNameProblem(s); why != "" {
		return "", v, false, why
	}
	return s, v, true, ""
}

// SourceDirOf は出力設定の source_dir（既定 src）を正規化して返す（RUST_REQ20）。
func SourceDirOf(cfg ir.NamespaceConfig) (dir string, raw any, ok bool) {
	v, written := cfg.Options[cfg.Base][OptionSourceDir]
	if !written {
		return DefaultSourceDir, DefaultSourceDir, true
	}
	s, isString := v.(string)
	if !isString || s == "" {
		return "", v, false
	}
	s = filepath.ToSlash(s)
	if strings.HasPrefix(s, "/") || (len(s) >= 2 && s[1] == ':') {
		return "", v, false
	}
	for _, seg := range strings.Split(s, "/") {
		if seg == ".." {
			return "", v, false
		}
	}
	return path.Clean(s), v, true
}

// ModulesOf は sourceDir より下にある dir のモジュール名列を返す。
func ModulesOf(sourceDir, dir string) (mods []string, ok bool) {
	dir = path.Clean(filepath.ToSlash(dir))
	rest := dir
	if sourceDir != "." {
		var under bool
		rest, under = strings.CutPrefix(dir, sourceDir+"/")
		if !under {
			return nil, false
		}
	}
	if rest == "" || rest == "." || rest == ".." || strings.HasPrefix(rest, "../") || strings.HasPrefix(rest, "/") {
		return nil, false
	}
	return strings.Split(rest, "/"), true
}

// Error は設定から配置を決定できないエラー（Code は RUST_REQ17 / RUST_REQ20）。
type Error struct {
	Code    string
	Message string
}

func (e *Error) Error() string { return e.Code + ": " + e.Message }

func Errors(err error) []*Error {
	if err == nil {
		return nil
	}
	if joined, ok := err.(interface{ Unwrap() []error }); ok {
		var out []*Error
		for _, e := range joined.Unwrap() {
			out = append(out, Errors(e)...)
		}
		return out
	}
	var e *Error
	if errors.As(err, &e) {
		return []*Error{e}
	}
	return nil
}

// ErrNoHome は他名前空間の型置き場が見つからないエラー（CFG_REQ15 通過後の異常）。
var ErrNoHome = errors.New("型の置き場がない")

// Layout は出力 (U, N) の Rust モジュール配置（RUST_REQ2）。
type Layout struct {
	Namespace string
	Config    ir.NamespaceConfig
	Dir       string
	SourceDir string
	Modules   []string
	Crate     string
	// Project は別プロジェクト単位か語彙の持ち主の単位の出力ならそのプロジェクトディレクトリ（Dir / SourceDir はいずれも読む側ルート相対）。
	Project string
	// Owner は語彙の持ち主の単位の出力なら、その語彙のプラグインの名前。
	Owner string
}

// layoutOf は出力配置を返す（names=false は他出力参照時に相手側モジュールの RUST_REQ17 を重ね報告しないため）。
func layoutOf(namespace string, cfg ir.NamespaceConfig, names bool) (*Layout, error) {
	l := &Layout{Namespace: namespace, Config: cfg, Dir: path.Clean(filepath.ToSlash(cfg.Dir))}
	sourceDir, raw, ok := SourceDirOf(cfg)
	if !ok {
		return nil, &Error{codeSourceDir, fmt.Sprintf("トランスパイラ rust へのオプション %s（%v）から、出力のパスを作れない: 空でない文字列で、プロジェクトのルートからの相対パス（.. を含まない）を書く（名前空間 %s の出力先は %s）",
			OptionSourceDir, raw, namespace, l.Dir)}
	}
	l.SourceDir = sourceDir
	mods, ok := ModulesOf(sourceDir, l.Dir)
	if !ok {
		return nil, &Error{codeSourceDir, fmt.Sprintf("名前空間 %s の出力先 %s が、トランスパイラ rust へのオプション %s のディレクトリ %s の下にない（クレートのルートのファイルがあるディレクトリの下に出力する。%s そのものにも、出力できない）",
			namespace, l.Dir, OptionSourceDir, sourceDir, sourceDir)}
	}
	l.Modules = mods
	var errs []error
	if name, raw, ok, why := CrateOf(cfg); ok {
		l.Crate = name
	} else {
		errs = append(errs, &Error{codeSourceDir, fmt.Sprintf("%d 番目の [[emit]] の、トランスパイラ rust へのオプション %s（%v）は、Rust のクレートの名前にできない（%s）。Cargo.toml の [lib] の name か、パッケージの名前の - を _ にしたものを書く",
			int(cfg.Index), OptionCrate, raw, why)})
	}
	for i, name := range mods {
		if !names {
			break
		}
		why := ModuleNameProblem(name)
		if why == "" && i == 0 && name == AmbientModule {
			why = "source_dir のすぐ下の ambient は、人が ambient の型を書くモジュール"
		}
		if why != "" {
			errs = append(errs, &Error{codeModuleName, fmt.Sprintf("名前空間 %s の出力先 %s の、ディレクトリの名前 %s は、Rust のモジュールの名前にできない（%s）。単位の out か、名前空間の名前を直す",
				namespace, l.Dir, name, why)})
		}
	}
	// 名前・crate の誤りがあっても後続の検査を続けるため配置を併せて返す
	return l, errors.Join(errs...)
}

// LayoutOf は view の出力 (U, N) の配置を返す（RUST_REQ17 / RUST_REQ20）。
func LayoutOf(view *ir.View) (*Layout, error) { return layoutOf(view.Viewer, view.Config, true) }

// HomeOf は view の単位から見た名前空間 namespace の型置き場を返す（自単位優先、なければ同基底の最初の単位、それもなければ
// 語彙の持ち主の同基底の最初の単位）。
func HomeOf(view *ir.View, namespace string) (*Layout, error) {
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
		if l, found, err := ownerHome(view, namespace); found {
			return l, err
		}
		return nil, fmt.Errorf("%w: 名前空間 %s", ErrNoHome, namespace)
	}
	l, err := layoutOf(namespace, *home, false)
	if err != nil {
		return nil, &Error{codeSourceDir, fmt.Sprintf("名前空間 %s が型を使う名前空間 %s の出力先 %s から、出力のパスを作れない（%d 番目の [[emit]]）",
			view.Viewer, namespace, home.Dir, int(home.Index))}
	}
	return l, nil
}

// HomeOfDecl は宣言 d の型置き場を返す（別プロジェクト由来なら相手の同基底単位、そうでなければ HomeOf: RUST_REQ2）。
func HomeOfDecl(view *ir.View, namespace string, d ir.Decl) (*Layout, error) {
	project := ir.Base(d).Project
	if project == nil {
		return HomeOf(view, namespace)
	}
	i := int(*project)
	if i < 0 || i >= len(view.Program.Projects) {
		return nil, fmt.Errorf("%w: 名前空間 %s（別のプロジェクト %d は、Program.projects にない）", ErrNoHome, namespace, i)
	}
	p := view.Program.Projects[i]
	var home *ir.NamespaceConfig
	list := p.Namespaces[namespace]
	for j := range list {
		if list[j].Base == view.Config.Base {
			home = &list[j]
			break
		}
	}
	if home == nil {
		return nil, fmt.Errorf("%w: 名前空間 %s（別のプロジェクト %s）", ErrNoHome, namespace, p.Dir)
	}
	return outsideLayout(view, namespace, *home, p.Dir, "別のプロジェクト "+p.Dir)
}

// ownerHome は語彙の名前空間 namespace の、語彙の持ち主の同基底の最初の単位の出力の配置を返す（持ち主の順に探す）。
func ownerHome(view *ir.View, namespace string) (*Layout, bool, error) {
	for _, o := range view.Program.VocabularyOwners {
		for _, c := range o.Namespaces[namespace] {
			if c.Base != view.Config.Base {
				continue
			}
			l, err := outsideLayout(view, namespace, c, o.Dir, "語彙 "+o.Plugin+" の持ち主のプロジェクト "+o.Dir)
			if l != nil {
				l.Owner = o.Plugin
			}
			return l, true, err
		}
	}
	return nil, false, nil
}

// outsideLayout は、読む側の外のプロジェクト（ルートは読む側ルート相対の dir、whose はメッセージでの呼び名）の単位 home の出力の配置を
// 返す。home の source_dir は相手ルート相対なので dir とつなぐ。
func outsideLayout(view *ir.View, namespace string, home ir.NamespaceConfig, dir, whose string) (*Layout, error) {
	root := path.Clean(filepath.ToSlash(dir))
	fail := &Error{codeSourceDir, fmt.Sprintf("名前空間 %s が型を使う名前空間 %s の出力先 %s から、出力のパスを作れない（%s の、%d 番目の [[emit]]）",
		view.Viewer, namespace, home.Dir, whose, int(home.Index))}
	sourceDir, _, ok := SourceDirOf(home)
	if !ok {
		return nil, fail
	}
	l := &Layout{Namespace: namespace, Config: home, Dir: path.Clean(filepath.ToSlash(home.Dir)), SourceDir: path.Join(root, sourceDir), Project: dir}
	// NamespaceConfig.dir は既に読む側ルート相対パス
	if l.Modules, ok = ModulesOf(l.SourceDir, l.Dir); !ok {
		return nil, fail
	}
	name, _, ok, _ := CrateOf(home)
	if !ok {
		return nil, fail
	}
	l.Crate = name
	return l, nil
}

// Path は同一クレート内からのパス（`crate::...`）を返す。
func (l *Layout) Path() string { return "crate::" + strings.Join(l.Modules, "::") }

// PathFrom は出力 from から見たこの出力のパスを返す（別クレートは `<crate>::...`、crate 未指定や衝突は RUST_REQ20）。
func (l *Layout) PathFrom(from *Layout) (string, error) {
	where := fmt.Sprintf("名前空間 %s が型を使う名前空間 %s の、型の置き場（%d 番目の [[emit]]）", from.Namespace, l.Namespace, int(l.Config.Index))
	switch {
	case l.Owner != "":
		where = fmt.Sprintf("名前空間 %s が型を使う名前空間 %s の、型の置き場（語彙 %s の持ち主のプロジェクト %s の、%d 番目の [[emit]]）", from.Namespace, l.Namespace, l.Owner, l.Project, int(l.Config.Index))
	case l.Project != "":
		where = fmt.Sprintf("名前空間 %s が型を使う名前空間 %s の、型の置き場（別のプロジェクト %s の、%d 番目の [[emit]]）", from.Namespace, l.Namespace, l.Project, int(l.Config.Index))
	}
	if l.SourceDir == from.SourceDir {
		if l.Crate != "" && from.Crate != "" && l.Crate != from.Crate {
			return "", &Error{codeSourceDir, fmt.Sprintf("%sは、この出力（%d 番目の [[emit]]）と同じ %s（%s）の、同じクレートなのに、オプション %s（%s）が、この出力の %s（%s）と違う",
				where, int(from.Config.Index), OptionSourceDir, l.SourceDir, OptionCrate, l.Crate, OptionCrate, from.Crate)}
		}
		return l.Path(), nil
	}
	switch l.Crate {
	case "":
		return "", &Error{codeSourceDir, fmt.Sprintf("%sは、%s（%s）が、この出力（%d 番目の [[emit]]）の %s（%s）と違う、別のクレートなのに、オプション %s がない（別のクレートの型は、その単位の %s で始まるパスで指す）",
			where, OptionSourceDir, l.SourceDir, int(from.Config.Index), OptionSourceDir, from.SourceDir, OptionCrate, OptionCrate)}
	case from.Crate:
		return "", &Error{codeSourceDir, fmt.Sprintf("%sは、%s（%s）が、この出力（%d 番目の [[emit]]）の %s（%s）と違う、別のクレートなのに、オプション %s が、どちらも %s",
			where, OptionSourceDir, l.SourceDir, int(from.Config.Index), OptionSourceDir, from.SourceDir, OptionCrate, l.Crate)}
	}
	return l.Crate + "::" + strings.Join(l.Modules, "::"), nil
}

// PiggybackModule は相乗りトランスパイラ名をモジュール名（`-` → `_`）に変換する（RUST_REQ2）。
func PiggybackModule(transpiler string) string { return strings.ReplaceAll(transpiler, "-", "_") }

func (l *Layout) PiggybackFile(transpiler string) string {
	return path.Join(l.Dir, PiggybackModule(transpiler)+".rs")
}
