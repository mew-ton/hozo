// Package plugin はプラグインのホスト側（plugins/language/spec/plugin-protocol.hozo）。マニフェスト hozo-plugin.toml の読み込み、
// 探索（「探索」）、起動と JSON のやり取り（「起動」）。プラグインの側の SDK は plugin（Go）。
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

// ManifestFileName はマニフェストのファイル名（plugins/language/spec/plugin-protocol.hozo「マニフェスト」）。
const ManifestFileName = "hozo-plugin.toml"

// Protocol は hozoc が対応する plugins/language/spec/ir-spec.hozo の version（ir.Version）。要求の protocol はこの値。マニフェストの protocol は、
// この値と合わなければ MAN_REQ1（ir.VersionAccepts。plugins/language/spec/plugin-protocol.hozo「版の合わせ方」）。
const Protocol = ir.Version

// Manifest は hozo-plugin.toml（plugins/language/spec/plugin-protocol.hozo「マニフェスト」）。プラグイン（入れるもの）一つ分。
type Manifest struct {
	Name        string
	Wasm        string // プラグインの本体（WASM）のファイル。マニフェストのディレクトリからの相対パス（スラッシュ区切り）
	Protocol    string
	Vocabulary  []string     // マニフェストからの相対パス。省略時は []
	Contracts   []string     // 約束の名前空間（plugins/language/spec/plugin-protocol.hozo「語彙のプラグイン」）: どの単位の対象にもならない。省略時は []
	Transpilers []Transpiler // [[transpiler]]。書いた順。一つもなければ emit を持たない
	Read        Read         // [read]。Namespaces が空でなければ、語彙のプラグイン
	Import      Import
	Coverage    Coverage
}

// Transpiler は [[transpiler]] 一つ（plugins/language/spec/plugin-protocol.hozo「マニフェスト」）: プラグインが提供する、名前の付いた変換。
// hozo.toml の単位が transpilers に Name を書いて選ぶ（main/spec/config.hozo「単位」）。
type Transpiler struct {
	Name     string // hozo.toml の transpilers に書く名前
	Language string // 出力する言語。空でない文字列（名前は基底が決め、hozoc は中身を見ない）
	// Requires は、依存するトランスパイラの名前（出力の形を前提にする相手）。空なら基底、空でなければ相乗り（main/spec/config.hozo「基底と相乗り」）。
	// マニフェストを読んだ直後は、requires に書いた名前のすべて。入っているプラグインがそろってから、ResolveRequires が、プラグインへの
	// 依存を RequiresPlugins に分ける（名前が、トランスパイラか、プラグインかは、相手のマニフェストが提供するもので決まる）
	Requires    []string
	Unsupported []string // 意味を保てない記法（デコレータの FQN）。使われていれば CFG_REQ2
	Seams       []string // 継ぎ目を要るデコレータの FQN（main/spec/config.hozo「継ぎ目」）
	// Interprets は、解釈するデコレータの FQN（main/spec/config.hozo「解釈するトランスパイラ」）。Seams のものは、入っていない
	// （解釈するものに数えるのは、Interprets と Seams の両方: [Transpiler.Interpreted]）
	Interprets []string
	// RequiresPlugins は、依存するプラグインの名前（requires に書いた名前のうち、トランスパイラでないもの。main/spec/config.hozo「基底と相乗り」）。
	// 入っていなければ CFG_REQ18。入っていれば、その語彙を読む（main/spec/vocab.hozo「読み込み」）。ResolveRequires が埋める
	RequiresPlugins []string
	// LanguageOptions は、表 language_options（言語の基底への申告。plugins/language/spec/plugin-protocol.hozo「マニフェスト」、決定 LANG_ADR17）。
	// hozoc は中身を見ず、そのまま View.config.languageOptions に渡す。書いていなければ nil（空の表なら、空の map）
	LanguageOptions map[string]any
}

// Interpreted は、このトランスパイラが解釈するデコレータの FQN（Interprets と Seams。main/spec/config.hozo「解釈するトランスパイラ」）。
func (t *Transpiler) Interpreted() []string {
	out := make([]string, 0, len(t.Interprets)+len(t.Seams))
	out = append(out, t.Interprets...)
	return append(out, t.Seams...)
}

// IsBase は、このトランスパイラが基底か（requires に、トランスパイラがない。main/spec/config.hozo「基底と相乗り」）。
func (t *Transpiler) IsBase() bool { return len(t.Requires) == 0 }

// Read は [read] テーブル（plugins/language/spec/plugin-protocol.hozo「語彙のプラグイン」）。Namespaces は、読み解く語彙の名前空間の FQN。
// テーブルがなければ、空（語彙のプラグインではない）。
type Read struct {
	Namespaces []string
}

// HasRead は、決まりを確かめる語彙のプラグインか（[read] を持つ。plugins/language/spec/plugin-protocol.hozo「語彙のプラグイン」）。
func (m *Manifest) HasRead() bool { return len(m.Read.Namespaces) > 0 }

// Reads は、このプラグインが、語彙の名前空間 namespace を読み解くか。
func (m *Manifest) Reads(namespace string) bool {
	for _, n := range m.Read.Namespaces {
		if n == namespace {
			return true
		}
	}
	return false
}

// Coverage は [coverage] テーブル。Enabled なら hozoc tests で direction "coverage" を呼ぶ
// （plugins/language/spec/plugin-protocol.hozo「coverage」）。
type Coverage struct {
	Enabled bool
}

// Import は [import] テーブル。Formats が空なら import を持たない。
type Import struct {
	Formats []string
}

// HasEmit は emit を持つかどうか（トランスパイラを一つでも提供するか）。
func (m *Manifest) HasEmit() bool { return len(m.Transpilers) > 0 }

// Transpiler は名前 name のトランスパイラ。なければ nil。
func (m *Manifest) Transpiler(name string) *Transpiler {
	for i := range m.Transpilers {
		if m.Transpilers[i].Name == name {
			return &m.Transpilers[i]
		}
	}
	return nil
}

// HasImport は import を持つかどうか。
func (m *Manifest) HasImport() bool { return len(m.Import.Formats) > 0 }

// rawManifest は TOML の形。知らないキーは MetaData.Undecoded で拾う（MAN_REQ3）。
type rawManifest struct {
	Name       string         `toml:"name"`
	Wasm       toml.Primitive `toml:"wasm"`
	Command    toml.Primitive `toml:"command"`
	Protocol   string         `toml:"protocol"`
	Vocabulary []string       `toml:"vocabulary"`
	Contracts  []string       `toml:"contracts"`
	Transpiler []struct {
		Name        string   `toml:"name"`
		Language    *string  `toml:"language"`
		Requires    []string `toml:"requires"`
		Unsupported []string `toml:"unsupported"`
		Seams       []string `toml:"seams"`
		Interprets  []string `toml:"interprets"`
		Vocabulary  []string `toml:"requires_vocabulary"`
		// LanguageOptions は、表であることだけを、あとで確かめる（中身は基底が読む）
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

// LoadManifest は path のマニフェストを読む。診断は MAN_REQ5（なくした書き方 command がある）と、MAN_REQ6（なくした鍵 requires_vocabulary がある）と、
// MAN_REQ3（TOML の誤り、知らないキー、wasm がない・空・文字列でない・相対パスでない・ディレクトリの外に出る、値の型違い、
// [[transpiler]] に name か language がない、language が空、requires に自分の名前か同じ名前が二度ある、
// seams に空の文字列か同じ FQN が二度ある、interprets に空の文字列か同じ FQN が二度ある、同じ FQN が seams と interprets の両方にある、
// requires に空の文字列がある、同じ名前の [[transpiler]] が二つ、
// [read] の namespaces がない・空・空の文字列がある・同じ名前が二度ある）と
// MAN_REQ1（protocol が Protocol と合わない: ir.VersionAccepts）。MAN_REQ3 か MAN_REQ5 なら Manifest は nil（MAN_REQ6 のトランスパイラは、入れない）。MAN_REQ1 だけなら Manifest も返す。
// 設計書 §4.6 の [emit]（decorate / entry / stop）とトップレベルの language は持たないので、書いてあれば知らないキー（MAN_REQ3）。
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
		// [read]: namespaces は、一つ以上、要る（plugins/language/spec/plugin-protocol.hozo「マニフェスト」）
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

// WasmPath は、プラグインの本体（WASM）のファイルのパス: マニフェストのディレクトリ dir からの Wasm
// （plugins/language/spec/plugin-protocol.hozo「マニフェスト」）。
func (m *Manifest) WasmPath(dir string) string {
	return filepath.Join(dir, filepath.FromSlash(m.Wasm))
}
