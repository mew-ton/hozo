package gocli

import (
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/go/golang"
)

// helpers は使用されたランタイム補助関数を出力する（型依存の解釈は実行時に解決する: GOCLI_REQ3）。
func (f *file) helpers() string {
	// 標準ライブラリと runtime は 2 パス目で先頭登録され別名が変わらないため固定名で書く（GO_REQ2）
	for _, p := range []string{"os", "path/filepath", "strings", "fmt", "io", "reflect", "strconv", "sort"} {
		f.pkg(p)
	}
	var b strings.Builder
	b.WriteString(`// cliProgramName は、使い方に出すプログラム名（filepath.Base(os.Args[0])）。
func cliProgramName() string {
	if len(os.Args) > 0 && os.Args[0] != "" {
		return filepath.Base(os.Args[0])
	}
	return ` + strconv.Quote(golang.PackageName(f.g.view.Viewer)) + `
}

// cliUsageError は、使い方の誤りを w（標準エラー）に出して 64 を返す。usage が空なら、使い方は出さない。
func cliUsageError(w io.Writer, prog, usage, message string) int {
	fmt.Fprintf(w, "%s: %s\n", prog, message)
	if usage != "" {
		fmt.Fprint(w, "\n"+usage)
	}
	return 64
}

// cliHelp は、コマンドの使い方に出す説明（usage<Op> が返す）: コマンドの名前と一行の説明と、入力のフィールドの順に、
// フィールドの名前と一行の説明。
type cliHelp struct {
	command, summary string
	fields           [][2]string
}

// cliField は、読む先一つ（入力のフィールド）と、それに並べた行。
type cliField struct {
	ptr      any           // 行に渡された、読む先へのポインタ
	dst      reflect.Value // 読む先
	name     string        // フィールドの名前（位置引数の表示名にする）
	summary  string        // 一行の説明
	flag     string        // @cli.flag の名前。行がなければ ""
	env      string        // @cli.env の名前。行がなければ ""
	position int           // @cli.arg の位置。行がなければ 0
	required bool          // @cli.required の行がある
	fallback any           // @cli.default の値。行がなければ nil
}

// kind は、読む先の値の Go の型の種類。省略可能（ポインタ）と、残りの位置引数（スライス）は、中の型で見る。
func (f *cliField) kind() reflect.Kind { return cliValueType(f.dst.Type()).Kind() }

// rest は、読む先が、残りの位置引数をすべて受け取るか（スライスか）。
func (f *cliField) rest() bool { return f.dst.Kind() == reflect.Slice }

// label は、位置引数の表示名: フィールドの名前を、大文字と _ にしたもの（dryRun は DRY_RUN）。
func (f *cliField) label() string {
	var b strings.Builder
	for i, r := range f.name {
		if i > 0 && r >= 'A' && r <= 'Z' {
			b.WriteByte('_')
		}
		b.WriteString(strings.ToUpper(string(r)))
	}
	return b.String()
}

// source は、誤りの文言で、このフィールドの値の出どころを指す言葉。
func (f *cliField) source() string {
	switch {
	case f.position > 0:
		return "argument " + f.label()
	case f.flag != "":
		return "flag --" + f.flag
	}
	return "environment variable " + f.env
}

// cliValueType は、読む先の型 t の、値一つの型: 省略可能（ポインタ）と、残りの位置引数（スライス）の、中の型。
func cliValueType(t reflect.Type) reflect.Type {
	for t.Kind() == reflect.Pointer || t.Kind() == reflect.Slice {
		t = t.Elem()
	}
	return t
}

// cliTypeName は、使い方と誤りの文言に出す、値の型の名前: 名前付きの型（scalar）ならその名前、そうでなければ、種類の名前。
func cliTypeName(t reflect.Type, named bool) string {
	if named && t.PkgPath() != "" {
		return t.Name()
	}
	switch t.Kind() {
	case reflect.Bool:
		return "boolean"
	case reflect.Int64:
		return "int"
	case reflect.Float64:
		return "float"
	}
	return "string"
}

// cliLine は、コマンドライン一つを、入力のフィールドに読む。フィールドに付いた cli のデコレータごとの行（flag、env、arg、
// required、orDefault）を並べてから、read で、引数の並びを一度に解釈する。読む先の Go の型は、実行時に見る: 真偽値なら値を
// 取らないフラグ、スライスなら残りの位置引数、ポインタなら省略可能。値が与えられなかった読む先の扱いは、並べた行（required、
// orDefault）だけで決め、型では決めない。
type cliLine struct {
	args   []string
	getenv func(string) string
	fields []*cliField // 読む先ごと。初めて行を並べた順（入力のフィールドの順）
}

// field は、読む先 dst（入力のフィールドへのポインタ）に並べた行の集まり。初めての読む先なら、足す。
func (l *cliLine) field(dst any) *cliField {
	for _, f := range l.fields {
		if f.ptr == dst {
			return f
		}
	}
	f := &cliField{ptr: dst, dst: reflect.ValueOf(dst).Elem()}
	l.fields = append(l.fields, f)
	return f
}

`)
	for _, m := range lineMethods {
		if f.usesLine[m.name] {
			b.WriteString(m.text)
		}
	}
	b.WriteString(`// read は、並べた行に従って、引数の並びを解釈し、読む先に値を入れる。終わりなら、終了コードと true を返す: --help か -h が
// あれば、使い方を stdout に出して 0。使い方の誤りは、文言と使い方を stderr に出して 64。読めたら、false。
func (l *cliLine) read(prog string, help cliHelp, stdout, stderr io.Writer) (int, bool) {
	for i, f := range l.fields {
		if i < len(help.fields) {
			f.name, f.summary = help.fields[i][0], help.fields[i][1]
		}
	}
	asked, err := l.parse()
	if err != nil {
		return cliUsageError(stderr, prog, l.usage(prog, help), err.Error()), true
	}
	if asked {
		fmt.Fprint(stdout, l.usage(prog, help))
		return 0, true
	}
	return 0, false
}

// parse は、引数の並びを一度に解釈する。フラグは --name value か --name=value で、読む先が真偽値なら --name だけで true
// （値は取らない。--name=false は取れる）。同じフラグが二度あれば、後のものが勝つ。-x の形はフラグではなく位置引数（負の数を
// 渡せるように）。-- 以降は、すべて位置引数。--help か -h があれば asked が true。読む先ごとの値は、フラグ、位置引数、環境変数
// （空でなければ）の順に探す。どこからも与えられなければ、required の行があれば誤り、orDefault の行があればその値、どちらも
// なければ、読む先に何も書かない。
func (l *cliLine) parse() (asked bool, err error) {
	flags := map[string]*cliField{}
	most, rest := 0, false
	for _, f := range l.fields {
		if f.flag != "" {
			flags[f.flag] = f
		}
		if f.position > most {
			most = f.position
		}
		rest = rest || f.position > 0 && f.rest()
	}
	given := map[*cliField]string{}
	var pos []string
	for i := 0; i < len(l.args); i++ {
		a := l.args[i]
		if a == "--" {
			pos = append(pos, l.args[i+1:]...)
			break
		}
		if a == "--help" || a == "-h" {
			return true, nil
		}
		if !strings.HasPrefix(a, "--") {
			pos = append(pos, a)
			continue
		}
		name, value, hasValue := strings.Cut(a[2:], "=")
		f := flags[name]
		if f == nil {
			return false, fmt.Errorf("unknown flag --%s", name)
		}
		if !hasValue {
			if f.kind() == reflect.Bool {
				value = "true"
			} else {
				if i+1 >= len(l.args) {
					return false, fmt.Errorf("flag --%s needs a value", name)
				}
				i++
				value = l.args[i]
			}
		}
		given[f] = value
	}
	if !rest && len(pos) > most {
		return false, fmt.Errorf("too many arguments: %d given, at most %d expected", len(pos), most)
	}
	for _, f := range l.fields {
		var values []string
		var from string
		if v, ok := given[f]; ok {
			values, from = []string{v}, "--"+f.flag
		} else if f.position > 0 && len(pos) >= f.position {
			values, from = pos[f.position-1:f.position], f.label()
			if f.rest() {
				values = pos[f.position-1:]
			}
		} else if v := l.lookup(f.env); v != "" {
			values, from = []string{v}, f.env
		} else if f.required {
			return false, fmt.Errorf("missing required %s", f.source())
		} else if f.fallback != nil {
			f.dst.Set(reflect.ValueOf(f.fallback).Convert(f.dst.Type()))
			continue
		} else {
			continue
		}
		if err := cliStore(f.dst, values, from); err != nil {
			return false, err
		}
	}
	return false, nil
}

// lookup は、環境変数 name の値。name が空か、環境変数を見ない（getenv が nil）なら ""。
func (l *cliLine) lookup(name string) string {
	if name == "" || l.getenv == nil {
		return ""
	}
	return l.getenv(name)
}

// cliStore は、与えられた文字列 values を、読む先 dst に読む。読み方は、dst の型で決める: ポインタ（省略可能）なら、値を置く先を
// 作ってから読む。スライス（残りの位置引数）なら、一つずつ読む。文字列はそのまま、整数は strconv.ParseInt(v, 10, 64)、小数は
// strconv.ParseFloat(v, 64)、真偽値は strconv.ParseBool(v)。名前付きの型（scalar）は、元の型で読んでから、その型にする。
// from は、誤りの文言に出す、値の出どころ。
func cliStore(dst reflect.Value, values []string, from string) error {
	switch dst.Kind() {
	case reflect.Pointer:
		p := reflect.New(dst.Type().Elem())
		if err := cliStore(p.Elem(), values, from); err != nil {
			return err
		}
		dst.Set(p)
		return nil
	case reflect.Slice:
		s := reflect.MakeSlice(dst.Type(), len(values), len(values))
		for i := range values {
			if err := cliStore(s.Index(i), values[i:i+1], from); err != nil {
				return err
			}
		}
		dst.Set(s)
		return nil
	}
	v := values[0]
	switch dst.Kind() {
	case reflect.Bool:
		if x, err := strconv.ParseBool(v); err == nil {
			dst.SetBool(x)
			return nil
		}
	case reflect.Int64:
		if x, err := strconv.ParseInt(v, 10, 64); err == nil {
			dst.SetInt(x)
			return nil
		}
	case reflect.Float64:
		if x, err := strconv.ParseFloat(v, 64); err == nil {
			dst.SetFloat(x)
			return nil
		}
	default:
		dst.SetString(v)
		return nil
	}
	return fmt.Errorf("invalid value %q for %s: want %s", v, from, cliTypeName(dst.Type(), false))
}

// usage は、コマンドの使い方: 一行目、コマンドの説明、位置引数（位置の順）、フラグ、環境変数だけのフィールド。並べた行から作る。
func (l *cliLine) usage(prog string, help cliHelp) string {
	var args, flags, envs []*cliField
	for _, f := range l.fields {
		switch {
		case f.position > 0:
			args = append(args, f)
		case f.flag != "":
			flags = append(flags, f)
		default:
			envs = append(envs, f)
		}
	}
	sort.SliceStable(args, func(i, j int) bool { return args[i].position < args[j].position })
	var b strings.Builder
	b.WriteString("usage: " + prog + " " + help.command)
	if len(flags) > 0 {
		b.WriteString(" [flags]")
	}
	shown := func(f *cliField) string {
		if f.rest() {
			return f.label() + "..."
		}
		return f.label()
	}
	for _, f := range args {
		if f.required {
			b.WriteString(" " + shown(f))
		} else {
			b.WriteString(" [" + shown(f) + "]")
		}
	}
	b.WriteString("\n")
	if help.summary != "" {
		b.WriteString("\n" + help.summary + "\n")
	}
	section := func(title string, fields []*cliField, left func(*cliField) string) {
		if len(fields) == 0 {
			return
		}
		b.WriteString("\n" + title + ":\n")
		width := 0
		for _, f := range fields {
			if n := len(left(f)); n > width {
				width = n
			}
		}
		for _, f := range fields {
			var notes []string
			if f.required {
				notes = append(notes, "required")
			}
			if f.fallback != nil {
				notes = append(notes, fmt.Sprintf("default: %v", f.fallback))
			}
			if f.env != "" && (f.flag != "" || f.position > 0) {
				notes = append(notes, "env: "+f.env)
			}
			right := f.summary
			if len(notes) > 0 {
				if right != "" {
					right += " "
				}
				right += "(" + strings.Join(notes, ", ") + ")"
			}
			if right == "" {
				b.WriteString("  " + left(f) + "\n")
				continue
			}
			b.WriteString("  " + left(f) + strings.Repeat(" ", width+3-len(left(f))) + right + "\n")
		}
	}
	section("arguments", args, shown)
	section("flags", flags, func(f *cliField) string {
		if f.kind() == reflect.Bool {
			return "--" + f.flag
		}
		return "--" + f.flag + " <" + cliTypeName(cliValueType(f.dst.Type()), true) + ">"
	})
	section("environment", envs, func(f *cliField) string { return f.env })
	return b.String()
}

`)
	if f.usesValidate {
		f.pkg("errors")
		f.pkg(runtimePath)
		b.WriteString(`// cliValidate は、解釈した入力 in の制約を確かめる。in が Validate() error を持つかどうかは、実行時に見る（持たなければ、
// 確かめるものがない）。違反があれば、「path: constraint; …」を w（標準エラー）に出して false（使い方は出さない）。
func cliValidate(w io.Writer, prog string, in any) bool {
	v, ok := in.(interface{ Validate() error })
	if !ok {
		return true
	}
	err := v.Validate()
	if err == nil {
		return true
	}
	message := err.Error()
	var invalid *runtime.ValidationError
	if errors.As(err, &invalid) {
		parts := make([]string, len(invalid.Violations))
		for i, violation := range invalid.Violations {
			parts[i] = violation.String()
		}
		message = strings.Join(parts, "; ")
	}
	cliUsageError(w, prog, "", "invalid input: "+message)
	return false
}

`)
	}
	if f.usesThrown {
		f.pkg("errors")
		f.pkg(runtimePath)
		b.WriteString(`// cliThrown は、err が例外 E（値）なら、f に Failure（Name は例外の FQN、Value は運ぶ値）を、code に終了コード exit を入れて
// true。運ぶ値は、例外の値そのもの。引数を持つ例外かどうか（例外の構造体が、フィールドを一つでも持つか）は、実行時に見る:
// 持たなければ、Value は nil のまま。
func cliThrown[E runtime.Exception](err error, exit int, f *Failure, code *int) bool {
	var e E
	if !errors.As(err, &e) {
		return false
	}
	*f, *code = Failure{Name: e.HozoException(), Err: err}, exit
	if v := reflect.ValueOf(e); v.Kind() == reflect.Struct && v.NumField() > 0 {
		f.Value = e
	}
	return true
}
`)
	}
	return b.String()
}
