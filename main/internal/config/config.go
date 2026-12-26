package config

import (
	"fmt"
	"os"
	"path"
	"path/filepath"
	"slices"
	"sort"
	"strings"

	"github.com/BurntSushi/toml"

	"github.com/mew-ton/hozo/main/internal/diag"
)

const FileName = "hozo.toml"

const (
	DefaultMaxBindings = 5 // WIRE_REQ6 の既定閾値
	DefaultMaxNesting  = 3 // WIRE_REQ18 の既定閾値
)

var DefaultSources = []string{"**/*.hozo"}

// Config は読み込んだ hozo.toml の内容。省略キーは既定値で補完される。
type Config struct {
	Root string
	// Path は hozo.toml の絶対パス（設定なし Default の場合は空）。
	Path string
	Hozo HozoTable
	// Units は設定順の [[emit]]（CFG_REQ5 で欠損した単位は含めない）。
	Units []Unit
	// Options は [options.<名前>] の未マージ定義（非 nil）。各 Unit.Options にはマージ済みが入る。
	Options map[string]map[string]any
	// Contracts は語彙マニフェスト由来の約束名前空間。自身と配下はどの単位の対象にもならない。
	Contracts []string
}

// HozoTable は [hozo] テーブルの設定。
type HozoTable struct {
	Sources      []string
	PluginDirs   []string
	Vocabularies []string
	Projects     []string
	Imports      []string
	MaxBindings  int // WIRE_REQ6 の閾値
	MaxNesting   int // WIRE_REQ18 の閾値
}

// Unit は [[emit]] の 1 単位。
type Unit struct {
	// Index は 1 始まりの出現番号（CFG_REQ5 で除外された単位も数える）。
	Index       int
	In          []string
	Namespace   string
	Transpilers []string
	Out         string
	// Options は [emit.options.<名前>] とプロジェクト全体オプションを合わせた値（非 nil）。
	// transpilers にない名前（CFG_REQ14）は除外する。キー・値型の妥当性は各トランスパイラが検証する。
	Options map[string]map[string]any
}

// Label は診断メッセージ用の単位表示を返す。
func (u *Unit) Label() string {
	return fmt.Sprintf("%d 番目の [[emit]]（namespace = %q、out = %q）", u.Index, u.Namespace, u.Out)
}

// Default は hozo.toml 不在時の既定設定を返す。
func Default(root string) *Config {
	return &Config{
		Root:    root,
		Hozo:    HozoTable{Sources: append([]string(nil), DefaultSources...), PluginDirs: []string{}, Vocabularies: []string{}, Projects: []string{}, Imports: []string{}, MaxBindings: DefaultMaxBindings, MaxNesting: DefaultMaxNesting},
		Options: map[string]map[string]any{},
	}
}

// Find は startDir から親方向へ最初に見つかる hozo.toml の絶対パスを返す。
func Find(startDir string) (string, bool) {
	dir, err := filepath.Abs(startDir)
	if err != nil {
		return "", false
	}
	for {
		p := filepath.Join(dir, FileName)
		if info, err := os.Stat(p); err == nil && !info.IsDir() {
			return p, true
		}
		parent := filepath.Dir(dir)
		if parent == dir {
			return "", false
		}
		dir = parent
	}
}

// Load は hozo.toml を読み込み、静的設定診断（CFG_REQ3 / CFG_REQ5 / CFG_REQ10 / CFG_REQ14 / CFG_REQ17）を返す。
// error があっても読めた範囲の Config（非 nil）を返す。
func Load(path string) (*Config, []diag.Diagnostic) {
	abs, err := filepath.Abs(path)
	if err != nil {
		abs = path
	}
	cfg := Default(filepath.Dir(abs))
	cfg.Path = abs
	l := &loader{cfg: cfg, file: path}

	data, err := os.ReadFile(path)
	if err != nil {
		l.errorf("CFG_REQ3", "hozo.toml を読めない: %v", err)
		return cfg, l.diags
	}
	var raw map[string]any
	if _, err := toml.Decode(string(data), &raw); err != nil {
		if pe, ok := err.(toml.ParseError); ok {
			l.errorf("CFG_REQ3", "hozo.toml の %d 行目に構文の誤りがある: %s", pe.Position.Line, pe.Message)
		} else {
			l.errorf("CFG_REQ3", "hozo.toml を TOML として読めない: %v", err)
		}
		return cfg, l.diags
	}
	l.load(raw)
	l.checkOuts()
	return cfg, l.diags
}

// Covering は namespace（および最も近い祖先）を対象とする単位の添字を設定順で返す（CFG_REQ6）。
// Contracts 配下の名前空間は対象外として nil を返す。
func (c *Config) Covering(namespace string) []int {
	for _, contract := range c.Contracts {
		if namespace == contract || strings.HasPrefix(namespace, contract+".") {
			return nil
		}
	}
	for n := namespace; n != ""; n = parent(n) {
		var out []int
		for i := range c.Units {
			if c.Units[i].Namespace == n {
				out = append(out, i)
			}
		}
		if len(out) > 0 {
			return out
		}
	}
	return nil
}

// Dir は単位 unit における名前空間 namespace の出力先相対パス Dir(U, N) を返す。
func (c *Config) Dir(unit int, namespace string) string {
	u := &c.Units[unit]
	out := CleanRel(u.Out)
	if namespace == u.Namespace || !strings.HasPrefix(namespace, u.Namespace+".") {
		return out
	}
	rest := strings.ReplaceAll(namespace[len(u.Namespace)+1:], ".", "/")
	if out == "" {
		return rest
	}
	return out + "/" + rest
}

// UnitNamespaces は全単位の namespace を重複なしの辞書順で返す。
func (c *Config) UnitNamespaces() []string {
	seen := map[string]bool{}
	var names []string
	for i := range c.Units {
		if n := c.Units[i].Namespace; !seen[n] {
			seen[n] = true
			names = append(names, n)
		}
	}
	sort.Strings(names)
	return names
}

// CleanRel はルート相対パスを `/` 区切りに正規化する（"." は ""、".." の上位参照は残す）。
func CleanRel(p string) string {
	p = path.Clean(filepath.ToSlash(p))
	p = strings.TrimPrefix(p, "/")
	if p == "." {
		return ""
	}
	return p
}

// Under は正規化済み相対パス a が dir の真の配下にあるかを返す（dir == "" ならルート配下全般）。
func Under(a, dir string) bool {
	if a == dir || a == "" || a == ".." || strings.HasPrefix(a, "../") {
		return false
	}
	if dir == "" {
		return true
	}
	return strings.HasPrefix(a, dir+"/")
}

func parent(fqn string) string {
	i := strings.LastIndexByte(fqn, '.')
	if i < 0 {
		return ""
	}
	return fqn[:i]
}

type loader struct {
	cfg   *Config
	file  string
	diags []diag.Diagnostic
}

func (l *loader) errorf(code, format string, args ...any) {
	l.diags = append(l.diags, diag.Diagnostic{
		Severity: diag.Error,
		Code:     code,
		Message:  fmt.Sprintf(format, args...),
		File:     l.file,
	})
}

// load は TOML の木を Config にする。トップレベルに書けるのは [hozo] と [[emit]] だけ。
func (l *loader) load(raw map[string]any) {
	for _, key := range sortedKeys(raw) {
		value := raw[key]
		switch key {
		case "hozo":
			t, ok := value.(map[string]any)
			if !ok {
				l.errorf("CFG_REQ3", "[hozo] はテーブルでなければならない（%s）", typeName(value))
				continue
			}
			l.loadHozo(t)
		case "emit":
			units, ok := value.([]map[string]any)
			if !ok {
				l.errorf("CFG_REQ3", "emit はテーブルの配列（[[emit]]）でなければならない（%s）", typeName(value))
				continue
			}
			for i, t := range units {
				l.loadUnit(i+1, t)
			}
		case "options":
			l.loadProjectOptions(value)
		default:
			l.errorf("CFG_REQ3", "知らないキー %s（トップレベルに書けるのは [hozo] と [options.<名前>] と [[emit]] だけ）", key)
		}
	}
	l.mergeProjectOptions()
}

// loadProjectOptions は [options.<名前>]を cfg.Options に読む。形の決まりは、
// 単位のオプションと同じ（CFG_REQ3）。
func (l *loader) loadProjectOptions(raw any) {
	table, ok := raw.(map[string]any)
	if !ok {
		l.errorf("CFG_REQ3", "options はテーブルでなければならない（%s）", typeName(raw))
		return
	}
	for _, name := range sortedKeys(table) {
		opts, ok := table[name].(map[string]any)
		if !ok {
			l.errorf("CFG_REQ3", "options.%s はテーブルでなければならない（%s）", name, typeName(table[name]))
			continue
		}
		clean, bad := optionValue(opts, "options."+name)
		if bad != "" {
			l.errorf("CFG_REQ3", "%s に日時は書けない（オプションの値は、文字列、整数、小数、真偽値、それらの配列とテーブル）", bad)
			continue
		}
		l.cfg.Options[name] = clean.(map[string]any)
	}
}

// mergeProjectOptions は、プロジェクト全体のオプションを、そのトランスパイラを並べた単位の Options に合わせる: 単位が同じキーを
// 書いていれば、単位の値（キーごと。テーブルの中は合わせない）。どの単位の transpilers にもない名前は CFG_REQ17。
func (l *loader) mergeProjectOptions() {
	names := make([]string, 0, len(l.cfg.Options))
	for name := range l.cfg.Options {
		names = append(names, name)
	}
	sort.Strings(names)
	for _, name := range names {
		used := false
		for i := range l.cfg.Units {
			u := &l.cfg.Units[i]
			if !slices.Contains(u.Transpilers, name) {
				continue
			}
			used = true
			merged := map[string]any{}
			for k, v := range l.cfg.Options[name] {
				merged[k] = v
			}
			for k, v := range u.Options[name] {
				merged[k] = v
			}
			u.Options[name] = merged
		}
		if !used {
			l.errorf("CFG_REQ17", "[options.%s] の %s が、どの単位の transpilers にもない", name, name)
		}
	}
}

// loadHozo は [hozo] テーブル。
func (l *loader) loadHozo(t map[string]any) {
	for _, key := range sortedKeys(t) {
		value := t[key]
		switch key {
		case "sources":
			if v, ok := l.stringList("hozo."+key, value); ok {
				l.cfg.Hozo.Sources, _ = l.relative("hozo."+key, v)
			}
		case "plugin_dirs":
			if v, ok := l.stringList("hozo."+key, value); ok {
				l.cfg.Hozo.PluginDirs, _ = l.relative("hozo."+key, v)
			}
		case "projects":
			if v, ok := l.stringList("hozo."+key, value); ok {
				l.cfg.Hozo.Projects = v
			}
		case "imports":
			if v, ok := l.stringList("hozo."+key, value); ok {
				l.cfg.Hozo.Imports, _ = l.relative("hozo."+key, v)
			}
		case "vocabularies":
			if v, ok := l.stringList("hozo."+key, value); ok {
				seen := map[string]bool{}
				for _, name := range v {
					if seen[name] {
						l.errorf("CFG_REQ3", "hozo.vocabularies に、同じ名前 %s が二度ある", name)
						continue
					}
					seen[name] = true
					l.cfg.Hozo.Vocabularies = append(l.cfg.Hozo.Vocabularies, name)
				}
			}
		case "max_bindings":
			n, ok := value.(int64)
			if !ok {
				l.errorf("CFG_REQ3", "hozo.max_bindings は整数でなければならない（%s）", typeName(value))
				continue
			}
			if n < 0 {
				l.errorf("CFG_REQ3", "hozo.max_bindings は 0 以上でなければならない（%d）", n)
				continue
			}
			l.cfg.Hozo.MaxBindings = int(n)
		case "max_nesting":
			n, ok := value.(int64)
			if !ok {
				l.errorf("CFG_REQ3", "hozo.max_nesting は整数でなければならない（%s）", typeName(value))
				continue
			}
			if n < 0 {
				l.errorf("CFG_REQ3", "hozo.max_nesting は 0 以上でなければならない（%d）", n)
				continue
			}
			l.cfg.Hozo.MaxNesting = int(n)
		default:
			l.errorf("CFG_REQ3", "知らないキー hozo.%s", key)
		}
	}
}

// loadUnit は index 番目（1 始まり）の [[emit]]。知らないキー、値の型違い、絶対パスの in、
// ルートの下でない out、options の形は CFG_REQ3、namespace / transpilers / out のどれかがない、または空なら CFG_REQ5。
// どちらかがあれば、その単位は Units に入れない。options の名前が transpilers になければ CFG_REQ14（単位は使う）。
// transpilers か options の型が違えば、CFG_REQ14 は出さない（一つの書き誤りに、診断を二つ出さないため）。
func (l *loader) loadUnit(index int, t map[string]any) {
	u := Unit{Index: index, Options: map[string]map[string]any{}}
	ok := true
	listed := true
	where := fmt.Sprintf("%d 番目の [[emit]]", index)
	for _, key := range sortedKeys(t) {
		value := t[key]
		switch key {
		case "in":
			v, good := l.stringList(where+" の in", value)
			if !good {
				ok = false
				continue
			}
			if u.In, good = l.relative(where+" の in", v); !good {
				ok = false
			}
		case "namespace", "out":
			s, good := value.(string)
			if !good {
				l.errorf("CFG_REQ3", "%s の %s は文字列でなければならない（%s）", where, key, typeName(value))
				ok = false
				continue
			}
			if key == "namespace" {
				u.Namespace = s
				continue
			}
			u.Out = s
			if reason := badOut(s); reason != "" {
				l.errorf("CFG_REQ3", "%s の out %q は%s（out は、ルートの下のディレクトリをルートからの相対パスで書く）", where, s, reason)
				ok = false
			}
		case "transpilers":
			v, good := l.stringList(where+" の transpilers", value)
			if !good {
				ok = false
				listed = false
				continue
			}
			seen := map[string]bool{}
			for _, name := range v {
				if seen[name] {
					l.errorf("CFG_REQ3", "%s の transpilers に %s が二度ある", where, name)
					ok = false
				}
				seen[name] = true
			}
			u.Transpilers = v
		case "options":
			// 中身は transpilers を読んだ後で見る（キーは辞書順に回るので、"options" は "transpilers" より前に来る）
		default:
			l.errorf("CFG_REQ3", "知らないキー %s（%s）", key, where)
			ok = false
		}
	}
	if raw, written := t["options"]; written {
		if !l.loadOptions(where, raw, &u, listed) {
			ok = false
		}
	}
	// CFG_REQ5: 必須のキーがない、または空。型違いで読めなかったキーは CFG_REQ3 が出ているので、ここでは数えない。
	var missing []string
	for _, key := range []string{"namespace", "transpilers", "out"} {
		if _, written := t[key]; !written {
			missing = append(missing, key+" がない")
			continue
		}
		switch key {
		case "namespace":
			if s, isStr := t[key].(string); isStr && s == "" {
				missing = append(missing, key+" が空")
			}
		case "out":
			if s, isStr := t[key].(string); isStr && s == "" {
				missing = append(missing, key+" が空")
			}
		case "transpilers":
			if list, isList := t[key].([]any); isList {
				if len(list) == 0 {
					missing = append(missing, key+" が空")
				}
				for _, item := range list {
					if s, isStr := item.(string); isStr && s == "" {
						missing = append(missing, key+" に空の名前がある")
						break
					}
				}
			}
		}
	}
	if len(missing) > 0 {
		label := where + " "
		if u.Namespace != "" {
			label = fmt.Sprintf("%s（namespace = %q）", where, u.Namespace)
		}
		l.errorf("CFG_REQ5", "%sに %s", label, strings.Join(missing, "、"))
		ok = false
	}
	if ok {
		l.cfg.Units = append(l.cfg.Units, u)
	}
}

// loadOptions は単位の optionsを u.Options に読む。options がテーブルでない、
// options.<名前> がテーブルでない、値が日時なら CFG_REQ3 で false（その単位は使わない）。<名前> が単位の transpilers になければ
// CFG_REQ14（その名前のオプションは捨てるが、単位は使う）。CFG_REQ14 を出すのは、transpilers を読めていて（listed）、
// options のどの名前も CFG_REQ3 でないときだけ。
func (l *loader) loadOptions(where string, raw any, u *Unit, listed bool) bool {
	table, isTable := raw.(map[string]any)
	if !isTable {
		l.errorf("CFG_REQ3", "%s の options はテーブルでなければならない（%s）", where, typeName(raw))
		return false
	}
	ok := true
	read := map[string]any{}
	for _, name := range sortedKeys(table) {
		opts, isTable := table[name].(map[string]any)
		if !isTable {
			l.errorf("CFG_REQ3", "%s の options.%s はテーブルでなければならない（%s）", where, name, typeName(table[name]))
			ok = false
			continue
		}
		clean, bad := optionValue(opts, "options."+name)
		if bad != "" {
			l.errorf("CFG_REQ3", "%s の %s は日時で、オプションの値に書けない（書けるのは、文字列、整数、小数、真偽値、それらの配列とテーブル）", where, bad)
			ok = false
			continue
		}
		read[name] = clean
	}
	if !ok || !listed {
		return ok
	}
	for _, name := range sortedKeys(read) {
		if !slices.Contains(u.Transpilers, name) {
			// CFG_REQ14
			label := where
			if u.Namespace != "" {
				label = fmt.Sprintf("%s（namespace = %q）", where, u.Namespace)
			}
			l.errorf("CFG_REQ14", "%sの [emit.options.%s] の %s が、その単位の transpilers %s にない", label, name, name, quoteList(u.Transpilers))
			continue
		}
		u.Options[name] = read[name].(map[string]any)
	}
	return ok
}

// optionValue はオプションの値 v を、JSON にそのまま写せる形にして返す（テーブルの配列は []any にそろえる）。
// 書けない値（日時）があれば、その場所（"options.go.at" の形）を bad に返す。
func optionValue(v any, where string) (clean any, bad string) {
	switch x := v.(type) {
	case string, int64, float64, bool:
		return x, ""
	case []any:
		out := make([]any, len(x))
		for i, item := range x {
			c, bad := optionValue(item, fmt.Sprintf("%s[%d]", where, i))
			if bad != "" {
				return nil, bad
			}
			out[i] = c
		}
		return out, ""
	case []map[string]any:
		out := make([]any, len(x))
		for i, item := range x {
			c, bad := optionValue(item, fmt.Sprintf("%s[%d]", where, i))
			if bad != "" {
				return nil, bad
			}
			out[i] = c
		}
		return out, ""
	case map[string]any:
		out := make(map[string]any, len(x))
		for _, k := range sortedKeys(x) {
			c, bad := optionValue(x[k], where+"."+k)
			if bad != "" {
				return nil, bad
			}
			out[k] = c
		}
		return out, ""
	}
	return nil, where // time.Time と、TOML の日付・時刻
}

// quoteList は文字列の列を ["a", "b"] の形にする。
func quoteList(list []string) string {
	quoted := make([]string, len(list))
	for i, s := range list {
		quoted[i] = fmt.Sprintf("%q", s)
	}
	return "[" + strings.Join(quoted, ", ") + "]"
}

// relative は鍵 where の要素のうち、絶対パスでないものと、絶対パスが一つもなかったかを返す。絶対パスの要素は
// CFG_REQ3 で報告する: 絶対パスは書いた人の計算機でだけ通り、共有する hozo.toml に書けない。
func (l *loader) relative(where string, written []string) ([]string, bool) {
	kept := []string{}
	for _, w := range written {
		if strings.HasPrefix(w, "/") {
			l.errorf("CFG_REQ3", "%s の %q が、絶対パス（プロジェクトのルートからの相対パスで書く）", where, w)
			continue
		}
		kept = append(kept, w)
	}
	return kept, len(kept) == len(written)
}

// badOut は単位の out が出力先にできない理由を返す（CFG_REQ3）: 絶対パス、ルートの外へ出るパス、
// ルートそのもの。出力先にできるなら ""。空の out は CFG_REQ5 が報告するので、ここでは数えない。
// ルートの外を許さないのは、hozoc が書いて消すファイルをプロジェクトの中に限るため。ルートそのものを
// 許さないのは、out の下は sources から常に除くので、何も読めなくなるため。
func badOut(out string) string {
	if out == "" {
		return ""
	}
	if filepath.IsAbs(out) || strings.HasPrefix(out, "/") || strings.HasPrefix(out, "\\") || filepath.VolumeName(out) != "" {
		return "絶対パス"
	}
	switch clean := CleanRel(out); {
	case clean == "":
		return "プロジェクトのルートそのもの"
	case clean == ".." || strings.HasPrefix(clean, "../"):
		return "プロジェクトのルートの外"
	}
	return ""
}

// checkOuts は CFG_REQ10: 二つの単位の out が同じか、一方が他方の下にある。
// 比べるのは CleanRel した形。out がルートそのものやルートの外の単位は CFG_REQ3 で Units に入っていない。
func (l *loader) checkOuts() {
	units := l.cfg.Units
	for i := range units {
		for j := i + 1; j < len(units); j++ {
			a, b := CleanRel(units[i].Out), CleanRel(units[j].Out)
			switch {
			case a == b:
				l.errorf("CFG_REQ10", "%sと%sの out が同じ", units[i].Label(), units[j].Label())
			case Under(a, b):
				l.errorf("CFG_REQ10", "%sの out が%sの out の下にある", units[i].Label(), units[j].Label())
			case Under(b, a):
				l.errorf("CFG_REQ10", "%sの out が%sの out の下にある", units[j].Label(), units[i].Label())
			}
		}
	}
}

// stringList は文字列の配列を読む。違えば CFG_REQ3。
func (l *loader) stringList(key string, value any) ([]string, bool) {
	items, ok := value.([]any)
	if !ok {
		l.errorf("CFG_REQ3", "%s は文字列の配列でなければならない（%s）", key, typeName(value))
		return nil, false
	}
	out := make([]string, 0, len(items))
	for _, item := range items {
		s, ok := item.(string)
		if !ok {
			l.errorf("CFG_REQ3", "%s の要素は文字列でなければならない（%s）", key, typeName(item))
			return nil, false
		}
		out = append(out, s)
	}
	return out, true
}

// typeName は診断に出す TOML の値の種類の名前。
func typeName(v any) string {
	switch v.(type) {
	case string:
		return "文字列"
	case int64:
		return "整数"
	case float64:
		return "小数"
	case bool:
		return "真偽値"
	case []any:
		return "配列"
	case map[string]any:
		return "テーブル"
	case []map[string]any:
		return "テーブルの配列"
	default:
		return fmt.Sprintf("%T", v)
	}
}

func sortedKeys(m map[string]any) []string {
	keys := make([]string, 0, len(m))
	for k := range m {
		keys = append(keys, k)
	}
	sort.Strings(keys)
	return keys
}
