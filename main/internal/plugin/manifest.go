// Package plugin はプラグインのマニフェスト読み込み・探索・WASM サンドボックス実行を担う。
package plugin

import (
	"fmt"
	"os"
	"path"
	"path/filepath"
	"reflect"
	"sort"
	"strings"

	"github.com/BurntSushi/toml"

	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

const (
	ManifestFileName = "hozo-plugin.toml"
	Protocol         = ir.Version
)

// Manifest は hozo-plugin.toml 1 件分の内容。
type Manifest struct {
	Name        string
	Wasm        string // マニフェストディレクトリからの `/` 区切り相対パス
	Protocol    string
	Vocabulary  []string
	Contracts   []string // どの出力単位の対象にもならない約束名前空間
	Transpilers []Transpiler
	Read        Read
	Import      Import
	Coverage    Coverage
}

// Transpiler は [[transpiler]] 1 件。
type Transpiler struct {
	Name     string
	Language string
	// Requires は依存トランスパイラ名（空なら基底）。ResolveRequires 実行前はプラグイン依存名も含む。
	Requires    []string
	Unsupported []string // CFG_REQ2 対象デコレータ FQN
	Seams       []string
	Interprets  []string // Seams は含めない（両方の合算は Interpreted）
	// RequiresPlugins は ResolveRequires で振り分けられたプラグイン依存名（CFG_REQ18）。
	RequiresPlugins []string
	// LanguageOptions は基底言語向けの不透明テーブル（そのまま View.config.languageOptions へ渡す）。
	LanguageOptions map[string]any
}

// Interpreted はこのトランスパイラが解釈する全デコレータ FQN（Interprets + Seams）を返す。
func (t *Transpiler) Interpreted() []string {
	out := make([]string, 0, len(t.Interprets)+len(t.Seams))
	out = append(out, t.Interprets...)
	return append(out, t.Seams...)
}

func (t *Transpiler) IsBase() bool { return len(t.Requires) == 0 }

type Read struct {
	Namespaces []string
}

func (m *Manifest) HasRead() bool { return len(m.Read.Namespaces) > 0 }

func (m *Manifest) Reads(namespace string) bool {
	for _, n := range m.Read.Namespaces {
		if n == namespace {
			return true
		}
	}
	return false
}

type Coverage struct {
	Enabled bool
}

type Import struct {
	Formats []string
}

func (m *Manifest) HasEmit() bool { return len(m.Transpilers) > 0 }

func (m *Manifest) Transpiler(name string) *Transpiler {
	for i := range m.Transpilers {
		if m.Transpilers[i].Name == name {
			return &m.Transpilers[i]
		}
	}
	return nil
}

func (m *Manifest) HasImport() bool { return len(m.Import.Formats) > 0 }

type rawManifest struct {
	Name       string         `toml:"name"`
	Wasm       toml.Primitive `toml:"wasm"`
	Command    toml.Primitive `toml:"command"`
	Protocol   string         `toml:"protocol"`
	Vocabulary []string       `toml:"vocabulary"`
	Contracts  []string       `toml:"contracts"`
	Transpiler []struct {
		Name            string         `toml:"name"`
		Language        *string        `toml:"language"`
		Requires        []string       `toml:"requires"`
		Unsupported     []string       `toml:"unsupported"`
		Seams           []string       `toml:"seams"`
		Interprets      []string       `toml:"interprets"`
		Vocabulary      []string       `toml:"requires_vocabulary"`
		LanguageOptions toml.Primitive `toml:"language_options"`
	} `toml:"transpiler"`
	Read *struct {
		Namespaces []string `toml:"namespaces"`
	} `toml:"read"`
	Import struct {
		Formats []string `toml:"formats"`
	} `toml:"import"`
	Coverage struct {
		Enabled bool `toml:"enabled"`
	} `toml:"coverage"`
}

// LoadManifest は hozo-plugin.toml を読み込み、MAN_REQ1 / MAN_REQ3 / MAN_REQ5 / MAN_REQ6 を検査する。
// MAN_REQ3 / MAN_REQ5 がある場合は Manifest を nil とし、MAN_REQ1 のみの場合は Manifest も返す。
func LoadManifest(path string) (*Manifest, []diag.Diagnostic) {
	var diags []diag.Diagnostic
	errorf := func(code, format string, args ...any) {
		diags = append(diags, diag.Diagnostic{Severity: diag.Error, Code: code, Message: fmt.Sprintf(format, args...), File: path})
	}

	data, err := os.ReadFile(path)
	if err != nil {
		errorf("MAN_REQ3", "マニフェストを読めない: %v", err)
		return nil, diags
	}
	var raw rawManifest
	meta, err := toml.Decode(string(data), &raw)
	if err != nil {
		if pe, ok := err.(toml.ParseError); ok {
			errorf("MAN_REQ3", "マニフェストの %d 行目に誤りがある: %s", pe.Position.Line, pe.Message)
		} else {
			errorf("MAN_REQ3", "マニフェストを読めない: %v", err)
		}
		return nil, diags
	}
	if undecoded := meta.Undecoded(); len(undecoded) > 0 {
		keys := make([]string, 0, len(undecoded))
		for _, k := range undecoded {
			if k.String() == "wasm" || k.String() == "command" { // Primitive はあとで読む
				continue
			}
			if len(k) >= 2 && k[0] == "transpiler" && k[1] == "language_options" { // 中身は確かめない（基底が読む）
				continue
			}
			keys = append(keys, k.String())
		}
		sort.Strings(keys)
		reported := ""
		for _, k := range keys {
			if reported != "" && strings.HasPrefix(k, reported+".") {
				continue // 知らないテーブルの中のキーは、そのテーブルで一度だけ報告する
			}
			errorf("MAN_REQ3", "マニフェストに知らないキー %s がある", k)
			reported = k
		}
	}
	if raw.Name == "" {
		errorf("MAN_REQ3", "マニフェストに name がない")
	}

	m := &Manifest{Name: raw.Name, Protocol: raw.Protocol, Vocabulary: raw.Vocabulary, Contracts: raw.Contracts}
	if m.Vocabulary == nil {
		m.Vocabulary = []string{}
	}
	if m.Contracts == nil {
		m.Contracts = []string{}
	}
	if meta.IsDefined("command") {
		errorf("MAN_REQ5", "マニフェストの command（子プロセスで起動するコマンド）は、なくなった。プラグインを WASM（WASI の、コマンドの形）にビルドして、wasm = \"<マニフェストのディレクトリからの、WASM のファイルの相対パス>\" と書く")
	}
	// wasm は、起動される口（[[transpiler]]、[read]、[import]）を持つマニフェストに、要る。語彙を配るだけのプラグインは、省ける
	if !meta.IsDefined("wasm") {
		if len(raw.Transpiler) > 0 || raw.Read != nil || len(raw.Import.Formats) > 0 {
			errorf("MAN_REQ3", "マニフェストに wasm がない（[[transpiler]]、[read]、[import] を持つプラグインは、本体の WASM が要る）")
		}
	} else {
		var w string
		switch err := meta.PrimitiveDecode(raw.Wasm, &w); {
		case err != nil:
			errorf("MAN_REQ3", "マニフェストの wasm は文字列でなければならない")
		case w == "":
			errorf("MAN_REQ3", "マニフェストの wasm が空")
		case !localPath(w):
			errorf("MAN_REQ3", "マニフェストの wasm %q は、マニフェストのディレクトリの中の、相対パスでなければならない", w)
		default:
			m.Wasm = cleanSlash(w)
		}
	}
	seen := map[string]bool{}
	for i, t := range raw.Transpiler {
		switch {
		case t.Name == "":
			errorf("MAN_REQ3", "マニフェストの %d 番目の [[transpiler]] に name がない", i+1)
			continue
		case seen[t.Name]:
			errorf("MAN_REQ3", "マニフェストに同じ名前の [[transpiler]] %s が二つある", t.Name)
			continue
		}
		seen[t.Name] = true
		switch {
		case t.Language == nil:
			errorf("MAN_REQ3", "マニフェストの [[transpiler]] %s に language がない", t.Name)
			continue
		case *t.Language == "":
			errorf("MAN_REQ3", "マニフェストの [[transpiler]] %s の language が空", t.Name)
			continue
		}
		bad := false
		required := map[string]bool{}
		for _, r := range t.Requires {
			switch {
			case r == "":
				errorf("MAN_REQ3", "マニフェストの [[transpiler]] %s の requires に空の文字列がある", t.Name)
				bad = true
			case r == t.Name:
				errorf("MAN_REQ3", "マニフェストの [[transpiler]] %s の requires に、自分の名前がある", t.Name)
				bad = true
			case required[r]:
				errorf("MAN_REQ3", "マニフェストの [[transpiler]] %s の requires に %s が二度ある", t.Name, r)
				bad = true
			}
			required[r] = true
		}
		declared := map[string]bool{}
		for _, fqn := range t.Seams {
			switch {
			case fqn == "":
				errorf("MAN_REQ3", "マニフェストの [[transpiler]] %s の seams に空の文字列がある", t.Name)
				bad = true
			case declared[fqn]:
				errorf("MAN_REQ3", "マニフェストの [[transpiler]] %s の seams に %s が二度ある", t.Name, fqn)
				bad = true
			}
			declared[fqn] = true
		}
		read := map[string]bool{}
		for _, fqn := range t.Interprets {
			switch {
			case fqn == "":
				errorf("MAN_REQ3", "マニフェストの [[transpiler]] %s の interprets に空の文字列がある", t.Name)
				bad = true
			case read[fqn]:
				errorf("MAN_REQ3", "マニフェストの [[transpiler]] %s の interprets に %s が二度ある", t.Name, fqn)
				bad = true
			case declared[fqn]:
				errorf("MAN_REQ3", "マニフェストの [[transpiler]] %s の %s が、seams と interprets の両方にある（seams に書いたデコレータは、解釈するものに数えるので、interprets には書かない）", t.Name, fqn)
				bad = true
			}
			read[fqn] = true
		}
		if t.Vocabulary != nil {
			errorf("MAN_REQ6", "マニフェストの [[transpiler]] %s の requires_vocabulary は、なくなった。依存するプラグインの名前も、requires に書く（requires = [\"go\", \"http\"]）", t.Name)
			bad = true
		}
		var langOpts map[string]any
		if !reflect.DeepEqual(t.LanguageOptions, toml.Primitive{}) { // 書いていなければ、ゼロ値（PrimitiveDecode は、ゼロ値を読めない）
			var v any
			if err := meta.PrimitiveDecode(t.LanguageOptions, &v); err == nil && v != nil {
				table, ok := v.(map[string]any)
				if !ok {
					errorf("MAN_REQ3", "マニフェストの [[transpiler]] %s の language_options は、表でなければならない（[transpiler.language_options]）", t.Name)
					bad = true
				}
				langOpts = table
			}
		}
		if bad {
			continue
		}
		m.Transpilers = append(m.Transpilers, Transpiler{Name: t.Name, Language: *t.Language,
			Requires: orEmpty(t.Requires), Unsupported: orEmpty(t.Unsupported), Seams: orEmpty(t.Seams), Interprets: orEmpty(t.Interprets),
			RequiresPlugins: []string{}, LanguageOptions: langOpts})
	}
	if raw.Read != nil {
		// [read]: namespaces は、一つ以上、要る
		if len(raw.Read.Namespaces) == 0 {
			errorf("MAN_REQ3", "マニフェストの [read] に namespaces がない（読み解く語彙の名前空間を、一つ以上、書く）")
		}
		read := map[string]bool{}
		for _, ns := range raw.Read.Namespaces {
			switch {
			case ns == "":
				errorf("MAN_REQ3", "マニフェストの [read] の namespaces に空の文字列がある")
			case read[ns]:
				errorf("MAN_REQ3", "マニフェストの [read] の namespaces に %s が二度ある", ns)
			}
			read[ns] = true
		}
		m.Read.Namespaces = raw.Read.Namespaces
	}
	m.Import.Formats = orEmpty(raw.Import.Formats)
	m.Coverage.Enabled = raw.Coverage.Enabled

	if len(diags) > 0 {
		return nil, diags
	}
	if !ir.VersionAccepts(Protocol, m.Protocol) {
		errorf("MAN_REQ1", "プラグイン %s の protocol %q は hozoc の %q と合わない（合うのは、大きい版が同じで、小さい版が hozoc 以下のもの）", m.Name, m.Protocol, Protocol)
	}
	return m, diags
}

func orEmpty(s []string) []string {
	if s == nil {
		return []string{}
	}
	return s
}

// localPath は、p が、ディレクトリの中に収まる相対パスか（絶対パスでなく、.. で外に出ない）。
func localPath(p string) bool {
	p = filepath.ToSlash(p)
	if path.IsAbs(p) || filepath.IsAbs(p) || filepath.VolumeName(p) != "" {
		return false
	}
	clean := path.Clean(p)
	return clean != "." && clean != ".." && !strings.HasPrefix(clean, "../")
}

// cleanSlash は、p を、スラッシュ区切りの、整えたパスにする。
func cleanSlash(p string) string { return path.Clean(filepath.ToSlash(p)) }

// WasmPath は、プラグインの本体（WASM）のファイルのパス: マニフェストのディレクトリ dir からの Wasm。
func (m *Manifest) WasmPath(dir string) string {
	return filepath.Join(dir, filepath.FromSlash(m.Wasm))
}
