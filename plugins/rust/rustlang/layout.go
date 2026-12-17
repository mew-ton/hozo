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

// このファイルは、出力の置き場の規則（plugins/rust/spec/rust.hozo の Requirement.RUST_REQ2 の「モジュールとパス」「ファイル」
// 「相乗りのファイル」）と、それを作れない設定を断る決まり（Requirement.RUST_REQ17、Requirement.RUST_REQ20）。

// OptionSourceDir と OptionCrate は、トランスパイラ rust へのオプションのキー（Requirement.RUST_REQ19）。DefaultSourceDir は、source_dir の
// 既定の値。crate に既定の値はない（別のクレートから型を指されるときだけ要る。決定 RUST_ADR5）。
const (
	OptionSourceDir  = "source_dir"
	OptionCrate      = "crate"
	DefaultSourceDir = "src"
)

// Options は、トランスパイラ rust へのオプションのキーの、すべて（Requirement.RUST_REQ19）。
var Options = []string{OptionSourceDir, OptionCrate}

// 基底が返すエラーコード（Error.Code）。
const (
	codeModuleName = "RUST_REQ17"
	codeSourceDir  = "RUST_REQ20"
)

// BaseModules は、基底のファイルの、拡張子を除いた名前（mod.rs が宣言するモジュールの名前）の、辞書順（Requirement.RUST_REQ2 の「ファイル」）。
var BaseModules = []string{"classify", "ops", "states", "types", "wiring"}

// IsBaseOrTestModule は、name が、基底のファイルのモジュールの名前（BaseModules）か、テストのモジュールの名前 TestModule か（どちらも、
// N の mod.rs が宣言する: Requirement.RUST_REQ18、Requirement.RUST_REQ20）。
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

// AmbientModule は、クレートのルートのモジュールのうち、人が ambient の型を書く置き場の名前（Requirement.RUST_REQ4（型）の「ambient の型」）。
// source_dir のすぐ下のディレクトリには、この名前を使えない（Requirement.RUST_REQ17）。
const AmbientModule = "ambient"

// AmbientPath は、名前空間 namespace の ambient の型 typeName の、人が書く置き場のパス（`crate::ambient::hozo::analyzer::Tree`）:
// namespace の FQN のセグメントを、それぞれ関数の形（予約語なら末尾に _）にして、`::` でつなぐ。
func AmbientPath(namespace, typeName string) string {
	parts := []string{"crate", AmbientModule}
	if namespace != "" {
		for _, seg := range strings.Split(namespace, ".") {
			parts = append(parts, Ident(seg))
		}
	}
	return strings.Join(append(parts, typeName), "::")
}

// crateNames は、基底のファイルが、完全なパスの頭に書くクレートの名前（Requirement.RUST_REQ17）。
var crateNames = map[string]bool{"std": true, "hozo_runtime": true, "serde": true, "serde_json": true}

// IsReservedCrate は、name が、基底が予約しているクレートの名前（基底のファイルが、完全なパスの頭に書くクレートの名前）か。
func IsReservedCrate(name string) bool { return crateNames[name] }

// moduleNameRE は、Rust のモジュールの名前にできるディレクトリの名前（Requirement.RUST_REQ17）: ASCII の小文字か `_` で始まり、
// ASCII の小文字と数字と `_` が続く。`_` だけの名前と、予約語と、クレートの名前は、別に除く。
var moduleNameRE = regexp.MustCompile(`^[a-z_][a-z0-9_]*$`)

// ModuleNameProblem は、ディレクトリの名前 name が、Rust のモジュールの名前にできない理由（Requirement.RUST_REQ17）。できれば ""。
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

// CrateNameProblem は、name を、オプション crate（Rust のパスに書くクレートの名前）にできない理由（Requirement.RUST_REQ20）。できれば ""。
// モジュールの名前の規則（ModuleNameProblem）に、基底のファイルの名前を足したもの: mod.rs が、その名前のモジュールを宣言すると、
// 基底のファイルが、クレートを引けない。
func CrateNameProblem(name string) string {
	if why := ModuleNameProblem(name); why != "" {
		return why
	}
	if IsBaseOrTestModule(name) {
		return "基底のファイルか、テストのモジュールの名前"
	}
	return ""
}

// CrateOf は、出力の設定 cfg の、基底へのオプション crate。書かれていなければ ""（ok は真）。使えない値なら、ok は偽で、why が理由。
// raw は、書かれた値。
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

// SourceDirOf は、出力の設定 cfg の、基底へのオプション source_dir（cfg.Options[cfg.Base]）を、整えたもの（`/` 区切り、path.Clean）。
// 書かれていなければ、既定の src。文字列でない、空、絶対パス、`..` を含むなら、ok は偽（Requirement.RUST_REQ20）。raw は、書かれた値。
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

// ModulesOf は、出力先 dir の、source_dir より下のディレクトリの名前の並び。dir が source_dir の下になければ（source_dir そのものでも）、ok は偽。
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

// Error は、出力の設定から、置き場を作れないこと。Code は、基底 rust が、それを断るエラーコード（RUST_REQ17、RUST_REQ20）、Message は、
// その診断のメッセージ。
type Error struct {
	Code    string
	Message string
}

func (e *Error) Error() string { return e.Code + ": " + e.Message }

// Errors は、err に含まれる *Error を、並びのまま返す（errors.Join したものを含む）。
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

// ErrNoHome は、別の名前空間の、型の置き場がないこと（hozoc の CFG_REQ15 が通したはずの形）。
var ErrNoHome = errors.New("型の置き場がない")

// Layout は、一つの出力 (U, N) の置き場（Requirement.RUST_REQ2 の「モジュールとパス」）。
type Layout struct {
	// Namespace は N。
	Namespace string
	// Config は、その出力の設定（View.config か、View.namespaces の一つ）。
	Config ir.NamespaceConfig
	// Dir は Dir(U, N)（`/` 区切り、path.Clean）。
	Dir string
	// SourceDir は、オプション source_dir（整えたもの）。
	SourceDir string
	// Modules は、出力のパスの、crate より後ろのモジュールの名前。
	Modules []string
	// Crate は、オプション crate（その出力があるクレートの、Rust のパスに書く名前）。書かれていなければ ""。
	Crate string
	// Project は、別のプロジェクトの単位の出力（HomeOfDecl）なら、そのプロジェクトのディレクトリ（Program.projects[i].dir）。
	// そうでなければ ""。Dir と SourceDir は、どちらの出力でも、読む側のルートからのパス。
	Project string
}

// layoutOf は、名前空間 namespace の、設定 cfg の出力の置き場と、誤り（LayoutOf）。
// names が偽なら、ディレクトリの名前が、モジュールの名前にできるか（RUST_REQ17）を、見ない: 別の出力の置き場を求めるとき（その出力の
// 名前は、その出力の基底が、断る）。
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
	// モジュールの名前にできない名前と、使えない crate があっても、置き場は返す（基底は、ほかの決まりも確かめ続ける）
	return l, errors.Join(errs...)
}

// LayoutOf は、view の出力 (U, N) の置き場。作れなければ、置き場は nil で、*Error（RUST_REQ20）。オプション crate が使えない値なら
// （RUST_REQ20）、出力先のディレクトリの名前に、Rust のモジュールの名前にできないものがあれば（名前ごとに RUST_REQ17）、置き場と、
// その *Error を errors.Join したものを、両方返す。
func LayoutOf(view *ir.View) (*Layout, error) { return layoutOf(view.Viewer, view.Config, true) }

// HomeOf は、view の単位 U から見た、別の名前空間 namespace の型の置き場（main/spec/config.hozo「型の置き場」）: U 自身が namespace を
// 出力するならその出力、そうでなければ、基底が同じで、namespace を出力する最初の単位の出力。なければ ErrNoHome。置き場の設定から
// 置き場を作れなければ、*Error。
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
		return nil, fmt.Errorf("%w: 名前空間 %s", ErrNoHome, namespace)
	}
	l, err := layoutOf(namespace, *home, false)
	if err != nil {
		return nil, &Error{codeSourceDir, fmt.Sprintf("名前空間 %s が型を使う名前空間 %s の出力先 %s から、出力のパスを作れない（%d 番目の [[emit]]）",
			view.Viewer, namespace, home.Dir, int(home.Index))}
	}
	return l, nil
}

// HomeOfDecl は、view の単位 U から見た、名前空間 namespace の宣言 d の型の置き場（Requirement.RUST_REQ2 の「モジュールとパス」。
// 決定 RUST_ADR84）。d が、別のプロジェクトから読んだ宣言（project を持つ）なら、相手の単位の出力: Program.projects[i].namespaces[namespace]
// のうち、基底が U と同じ、最初の単位。その SourceDir は、相手の source_dir（相手のルートからの相対パス）を、Program.projects[i].dir と
// つないだ、読む側のルートからのパス。そうでなければ HomeOf。なければ ErrNoHome。置き場の設定から置き場を作れなければ、*Error。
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
	root := path.Clean(filepath.ToSlash(p.Dir))
	fail := &Error{codeSourceDir, fmt.Sprintf("名前空間 %s が型を使う名前空間 %s の出力先 %s から、出力のパスを作れない（別のプロジェクト %s の、%d 番目の [[emit]]）",
		view.Viewer, namespace, home.Dir, p.Dir, int(home.Index))}
	sourceDir, _, ok := SourceDirOf(*home)
	if !ok {
		return nil, fail
	}
	l := &Layout{Namespace: namespace, Config: *home, Dir: path.Clean(filepath.ToSlash(home.Dir)), SourceDir: path.Join(root, sourceDir), Project: p.Dir}
	// 出力先（NamespaceConfig.dir）は、もう、読む側のルートからのパス: どちらも、相手のルートで始まる
	if l.Modules, ok = ModulesOf(l.SourceDir, l.Dir); !ok {
		return nil, fail
	}
	name, _, ok, _ := CrateOf(*home)
	if !ok {
		return nil, fail
	}
	l.Crate = name
	return l, nil
}

// Path は、出力のパス: `crate` に、モジュールの名前を `::` でつないだもの（`crate::generated::shop`）。自分のクレートの中から書く形。
func (l *Layout) Path() string { return "crate::" + strings.Join(l.Modules, "::") }

// PathFrom は、出力 from のファイルから書く、この出力のパス（Requirement.RUST_REQ2 の「モジュールとパス」。決定 RUST_ADR5）。
// 同じクレート（source_dir が同じ）なら Path。別のクレートなら、この出力の Crate で始まるパス（`hozo_common::generated::common`）。
// この出力が、別のプロジェクトの単位のものでも、同じ（SourceDir は、どちらも、読む側のルートからのパス。決定 RUST_ADR84）。
// 次のときは、書けない（*Error。RUST_REQ20）: 別のクレートで、この出力に Crate がない。別のクレートなのに、Crate が from と同じ。
// 同じクレートなのに、Crate が from と違う（どちらも書いたとき）。
func (l *Layout) PathFrom(from *Layout) (string, error) {
	where := fmt.Sprintf("名前空間 %s が型を使う名前空間 %s の、型の置き場（%d 番目の [[emit]]）", from.Namespace, l.Namespace, int(l.Config.Index))
	if l.Project != "" {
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

// PiggybackModule は、相乗りのトランスパイラ transpiler のモジュールの名前: トランスパイラの名前の `-` を `_` にしたもの（`rust-http` →
// `rust_http`。Requirement.RUST_REQ2 の「相乗りのファイル」）。
func PiggybackModule(transpiler string) string { return strings.ReplaceAll(transpiler, "-", "_") }

// PiggybackFile は、相乗りのトランスパイラ transpiler が、この出力に出すファイルのパス（`<Dir>/rust_http.rs`）。
func (l *Layout) PiggybackFile(transpiler string) string {
	return path.Join(l.Dir, PiggybackModule(transpiler)+".rs")
}
