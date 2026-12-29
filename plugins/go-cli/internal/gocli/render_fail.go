package gocli

import (
	"fmt"
	"strconv"
	"strings"
)

// fail は fail<Op> を生成する（例外の引数有無は実行時補助 cliThrown で判定する: GOCLI_REQ4）。
func (f *file) fail(c *command, s signature) string {
	io, fmt_ := f.pkg("io"), f.pkg("fmt")
	input, err, fl, code := f.local("input"), f.local("err"), f.local("f"), f.local("code")
	var b strings.Builder
	fmt.Fprintf(&b, "// fail%s は %s の例外を、宣言の順に値の型で見分けて Failure を作り、終了コードを決めて p で表示する。\n", c.method, c.name)
	fmt.Fprintf(&b, "func fail%s(%s Presenter, %s string, %s any, %s error, %s %s.Writer) int {\n", c.method, s.p, s.prog, input, err, s.stderr, io)
	fmt.Fprintf(&b, "%s, %s := Failure{Err: %s}, %d\n", fl, code, err, defaultExitCode)
	if len(c.exceptions) > 0 {
		f.usesThrown = true
		b.WriteString("switch {\n")
		for _, e := range c.exceptions {
			fmt.Fprintf(&b, "case cliThrown[%s](%s, %d, &%s, &%s):\n", f.decl(e.decl.Name), err, e.exitCode, fl, code)
		}
		b.WriteString("}\n")
	}
	fmt.Fprintf(&b, "if %s := %s.PresentError(%s, %s, %s, %s); %s != nil {\n%s.Fprintf(%s, \"%%s: %%v\\n\", %s, %s)\nreturn %d\n}\nreturn %s\n}\n\n",
		err, s.p, s.stderr, strconv.Quote(c.name), input, fl, err, fmt_, s.stderr, s.prog, err, defaultExitCode, code)
	return b.String()
}

// usage は usage<Op>（コマンドとフィールドの説明のみ。フラグ・引数の整形は実行時に cliLine が行う: GOCLI_REQ5）。
func (f *file) usage(c *command) string {
	var b strings.Builder
	fmt.Fprintf(&b, "// usage%s は %s の使い方に出す説明: コマンドの名前と一行の説明と、入力のフィールドの順に、フィールドの名前と一行の説明。\n", c.method, c.name)
	fmt.Fprintf(&b, "func usage%s() cliHelp {\nreturn cliHelp{command: %s, summary: %s", c.method, strconv.Quote(c.name), strconv.Quote(c.summary))
	if c.input != nil && len(c.input.fields) > 0 {
		b.WriteString(", fields: [][2]string{\n")
		for _, fd := range c.input.fields {
			fmt.Fprintf(&b, "{%s, %s},\n", strconv.Quote(fd.name), strconv.Quote(fd.summary))
		}
		b.WriteString("}")
	}
	b.WriteString("}\n}\n\n")
	return b.String()
}

var lineMethods = []struct{ name, text string }{
	{lineFlag, `// flag は @cli.flag の行: フラグ --name の値を dst に読む。
func (l *cliLine) flag(name string, dst any) { l.field(dst).flag = name }

`},
	{lineEnv, `// env は @cli.env の行: フラグも位置引数も与えられなければ、環境変数 name の値（空でなければ）を dst に読む。
func (l *cliLine) env(name string, dst any) { l.field(dst).env = name }

`},
	{lineArg, `// arg は @cli.arg の行: position 番目（1 から数える）の位置引数を dst に読む。
func (l *cliLine) arg(position int, dst any) { l.field(dst).position = position }

`},
	{lineRequired, `// required は @cli.required の行: dst に値が与えられなければ、誤り。
func (l *cliLine) required(dst any) { l.field(dst).required = true }

`},
	{lineDefault, `// orDefault は @cli.default の行: dst に値が与えられなければ、value にする。
func (l *cliLine) orDefault(dst any, value any) { l.field(dst).fallback = value }

`},
}
