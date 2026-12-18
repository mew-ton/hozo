// Package clivocab は、語彙 cli（plugins/cli/spec/cli.hozo）の、言語に依らない使い方の検査。
//
// 仕様（ir.Program）の、すべての名前空間の、`@cli.command` の付いた op（コマンドの op）と、その入力の model を読み、語彙 cli の使い方の決まり
// （plugins/cli/spec/requirements.hozo の hozo.cli.Requirement。CLI_REQ*）に反したものを、診断で返す。読むのは、仕様だけ: 単位にも、言語にも、
// 依らない。語彙のプラグイン cli（plugins/cli）は、ここの診断を、そのまま返す。
package clivocab

import (
	"fmt"
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
)

// Namespace は、この語彙の名前空間（マニフェストの [read] の namespaces。plugins/cli/hozo-plugin.toml）。
const Namespace = "cli"

// 診断のコード（plugins/cli/spec/requirements.hozo の、断る要求 Requirement.CLI_REQ1〜CLI_REQ10 の名前）。
const (
	CodeParams      = "CLI_REQ1"  // @cli.command の op の引数が、0 個でも model 一つでもない
	CodeSource      = "CLI_REQ2"  // 入力の model のフィールドに値の出どころ（@cli.arg、@cli.flag、@cli.env）がない、または @cli.arg と @cli.flag の両方がある
	CodeFieldType   = "CLI_REQ3"  // フィールドの型が受け付けられない
	CodeArrayArg    = "CLI_REQ4"  // array の @cli.arg が、いちばん後ろの位置でない
	CodeDuplicate   = "CLI_REQ5"  // フラグ名かコマンド名の重複
	CodeExport      = "CLI_REQ6"  // @cli.command の付いた op に export がない
	CodePosition    = "CLI_REQ7"  // @cli.arg の位置が、1 から、重なりも抜けもなく続いていない
	CodeOptional    = "CLI_REQ8"  // @cli.required か @cli.default の付いたフィールドの型が、省略可能
	CodeBoth        = "CLI_REQ9"  // 一つのフィールドに、@cli.required と @cli.default の両方がある
	CodeDefaultType = "CLI_REQ10" // @cli.default のリテラルが、フィールドの型に渡せない
)

// 読むデコレータ（plugins/cli/spec/cli.hozo）。
const (
	cliCommand  = "cli.command"
	cliArg      = "cli.arg"
	cliFlag     = "cli.flag"
	cliEnv      = "cli.env"
	cliRequired = "cli.required"
	cliDefault  = "cli.default"
)

// Check は、仕様 p の、語彙 cli の使い方の誤りを、診断で返す。並びは、名前空間の順、その中は op の宣言順で、op ごとに、op の診断、
// その入力の model の診断（初めて見た model だけ）の順。同じ仕様からは、同じ並びを返す。
func Check(p *ir.Program) []plugin.Diagnostic {
	c := &checker{p: p, models: map[string]bool{}, seen: map[string]bool{}}
	for i := range p.Namespaces {
		c.namespace(&p.Namespaces[i])
	}
	return c.errs
}

// checker は、一つの仕様の検査の状態。
type checker struct {
	p      *ir.Program
	models map[string]bool // 確かめた入力の model（同じ model を使う op が複数でも、一度だけ確かめる）
	errs   []plugin.Diagnostic
	seen   map[string]bool
}

func (c *checker) errorf(code, at, format string, args ...any) {
	d := plugin.Diagnostic{Code: code, At: ir.Opt(at), Message: fmt.Sprintf(format, args...)}
	key := d.Code + "\x00" + ir.Val(d.At) + "\x00" + d.Message
	if c.seen[key] {
		return
	}
	c.seen[key] = true
	c.errs = append(c.errs, d)
}

// namespace は、名前空間 ns の、コマンドの op（宣言順）を確かめる。コマンドの名前の重なり（CLI_REQ5）は、この名前空間の中で比べる。
func (c *checker) namespace(ns *ir.Namespace) {
	taken := map[string]string{} // コマンド名 → 先に使った op
	for _, d := range ns.Decls {
		op, ok := ir.As[ir.Op](d)
		if !ok {
			continue
		}
		app := application(op.Decorators, cliCommand)
		if app == nil {
			continue
		}
		name, _ := stringArg(app, "name")
		// CLI_REQ6
		if !op.Exported {
			c.errorf(CodeExport, op.Name, "op %s に @%s が付いているが、export がない（コマンドの op は、名前空間の外から呼ばれる入口。サブコマンドを黙って飛ばすことはしない）",
				op.Name, cliCommand)
		}
		// CLI_REQ5: コマンド名
		if prev, dup := taken[name]; dup {
			c.errorf(CodeDuplicate, op.Name, "コマンド名 %q が重複している: op %s と op %s", name, prev, op.Name)
		} else {
			taken[name] = op.Name
		}
		// CLI_REQ1
		var decl *ir.Model
		switch len(op.Params) {
		case 0:
		case 1:
			if r, isRef := op.Params[0].Type.(ir.RefType); isRef {
				decl, _ = ir.As[ir.Model](c.p.Lookup(r.Target))
			}
			if decl == nil {
				c.errorf(CodeParams, op.Name, "@%s の op %s の引数 %s の型 %s が model でない（引数は、0 個か、入力の model 一つ）",
					cliCommand, op.Name, op.Params[0].Name, display(op.Params[0].Type))
			}
		default:
			c.errorf(CodeParams, op.Name, "@%s の op %s の引数が %d 個ある（引数は、0 個か、入力の model 一つ）", cliCommand, op.Name, len(op.Params))
		}
		if decl != nil {
			c.model(decl)
		}
	}
}

// model は、入力の model decl を確かめる: CLI_REQ2、CLI_REQ3、CLI_REQ5 のフラグ名、CLI_REQ8〜CLI_REQ10（フィールドの順）と、CLI_REQ7、
// CLI_REQ4（位置）。位置は model。同じ model は、一度だけ確かめる。
func (c *checker) model(decl *ir.Model) {
	if c.models[decl.Name] {
		return
	}
	c.models[decl.Name] = true
	flags := map[string]string{} // フラグ名 → 先に使ったフィールド
	var args []placed            // @cli.arg のフィールド（フィールドの順）
	for i := range decl.Fields {
		fd := &decl.Fields[i]
		arg := application(fd.Decorators, cliArg)
		flag := application(fd.Decorators, cliFlag)
		env := application(fd.Decorators, cliEnv)
		required := application(fd.Decorators, cliRequired)
		def := application(fd.Decorators, cliDefault)
		// CLI_REQ2
		if arg == nil && flag == nil && env == nil {
			also := ""
			if required != nil || def != nil {
				also = fmt.Sprintf("（@%s と @%s は、値の出どころではない）", cliRequired, cliDefault)
			}
			c.errorf(CodeSource, decl.Name, "入力の model %s のフィールド %s が、値の出どころ（@%s、@%s、@%s）を一つも持たない%s", decl.Name, fd.Name, cliArg, cliFlag, cliEnv, also)
			continue
		}
		if arg != nil && flag != nil {
			c.errorf(CodeSource, decl.Name, "入力の model %s のフィールド %s が、@%s と @%s の両方を持つ（位置引数か、フラグか、どちらか一つ）", decl.Name, fd.Name, cliArg, cliFlag)
		}
		// CLI_REQ5: フラグ名
		if flag != nil {
			name := nameArg(flag, fd.Name)
			if prev, dup := flags[name]; dup {
				c.errorf(CodeDuplicate, decl.Name, "入力の model %s のフラグ名 --%s が重複している: フィールド %s と %s", decl.Name, name, prev, fd.Name)
			} else {
				flags[name] = fd.Name
			}
		}
		// CLI_REQ9
		if required != nil && def != nil {
			c.errorf(CodeBoth, decl.Name, "入力の model %s のフィールド %s が、@%s と @%s の両方を持つ（値が与えられなかったときの扱いは、どちらか一つ）", decl.Name, fd.Name, cliRequired, cliDefault)
		}
		// CLI_REQ3、CLI_REQ8、CLI_REQ10: 型についての決まり
		s, accepted := c.checkType(decl, fd, arg != nil)
		if arg != nil {
			position, _ := intArg(arg, "position")
			args = append(args, placed{field: fd.Name, position: position, array: accepted && s.array})
		}
		if !accepted {
			continue
		}
		if s.optional {
			for _, app := range []*ir.Application{required, def} {
				if app != nil {
					c.errorf(CodeOptional, decl.Name, "入力の model %s のフィールド %s の型 %s は省略可能なのに、@%s が付いている（型は「なくてよい」と言っている。なければ誤りにするか、値を入れるなら、省略可能にしない）",
						decl.Name, fd.Name, display(fd.Type), app.Decorator)
				}
			}
		}
		if def != nil {
			c.checkDefault(decl, fd, def, s)
		}
	}
	c.checkPositions(decl, args)
}

// placed は、@cli.arg の付いたフィールドと、その位置。array は、受け付けた型が array か（残りの位置引数をすべて受け取る）。
type placed struct {
	field    string
	position int64
	array    bool
}

// checkPositions は CLI_REQ7 と CLI_REQ4: @cli.arg の位置は、1 から、重なりも抜けもなく続く。array の @cli.arg は、いちばん後ろの
// 位置の一つだけ。
func (c *checker) checkPositions(decl *ir.Model, args []placed) {
	taken := map[int64]string{} // 位置 → 先に使ったフィールド
	var last int64
	for _, a := range args {
		switch prev, dup := taken[a.position]; {
		case a.position < 1:
			c.errorf(CodePosition, decl.Name, "入力の model %s のフィールド %s の @%s の位置 %d が、1 より小さい（位置は、1 から数える）", decl.Name, a.field, cliArg, a.position)
			continue
		case dup:
			c.errorf(CodePosition, decl.Name, "入力の model %s の @%s の位置 %d が重なっている: フィールド %s と %s", decl.Name, cliArg, a.position, prev, a.field)
			continue
		}
		taken[a.position] = a.field
		if a.position > last {
			last = a.position
		}
	}
	var missing []string
	for n := int64(1); n < last && len(missing) < 8; n++ { // 抜けは、初めの 8 個まで示す（大きな位置を一つ書いただけで、長いメッセージにしない）
		if _, ok := taken[n]; !ok {
			missing = append(missing, strconv.FormatInt(n, 10))
		}
	}
	if len(missing) > 0 {
		c.errorf(CodePosition, decl.Name, "入力の model %s の @%s の位置が、1 から %d まで続いていない: 位置 %s がない", decl.Name, cliArg, last, strings.Join(missing, "、"))
	}
	// CLI_REQ4
	for _, a := range args {
		if a.array && a.position >= 1 && a.position != last {
			c.errorf(CodeArrayArg, decl.Name, "入力の model %s の array の @%s(%d) のフィールド %s が、いちばん後ろの位置（%d）でない（array は、残りの位置引数をすべて受け取るので、いちばん後ろの一つだけ）",
				decl.Name, cliArg, a.position, a.field, last)
		}
	}
}

// shape は、受け付けたフィールドの型の形。
type shape struct {
	core     ir.CoreName // 値（array なら要素）の、元の核の型: string / boolean / int / float
	array    bool        // string（か string の scalar）の array。@cli.arg だけ
	optional bool        // 型が省略可能
}

// acceptedTypes は、受け付ける型の一覧（CLI_REQ3 のメッセージ用）。
const acceptedTypes = "string / boolean / int / float、元がこれらの scalar、その省略可能、@cli.arg に限り string の array"

// checkType は、フィールド fd の型を確かめる（CLI_REQ3）。arg は、@cli.arg が付いているか。受け付けなければ CLI_REQ3 を報告して false。
func (c *checker) checkType(decl *ir.Model, fd *ir.Field, arg bool) (shape, bool) {
	reject := func(reason string) (shape, bool) {
		c.errorf(CodeFieldType, decl.Name, "入力の model %s のフィールド %s の型 %s は受け付けられない: %s（受け付けるのは、%s）",
			decl.Name, fd.Name, display(fd.Type), reason, acceptedTypes)
		return shape{}, false
	}
	var s shape
	t := fd.Type
	if o, ok := t.(ir.OptionalType); ok {
		s.optional, t = true, o.Of
		if _, isArray := t.(ir.ArrayType); isArray {
			return reject("array に省略可能は付けられない（0 個を表せる）")
		}
	}
	if a, ok := t.(ir.ArrayType); ok {
		if !arg {
			return reject("array は @" + cliArg + " にだけ付けられる")
		}
		k, isCore := c.coreOf(a.Of)
		if !isCore || k != ir.CoreString {
			return reject("array の要素は、string か、string の scalar")
		}
		s.array, s.core = true, k
		return s, true
	}
	k, isCore := c.coreOf(t)
	if !isCore {
		return reject("値を、コマンドラインの一つの文字列から読めない")
	}
	if k == ir.CoreBoolean && arg {
		return reject("@" + cliArg + " に boolean は付けられない")
	}
	s.core = k
	return s, true
}

// checkDefault は CLI_REQ10: @cli.default（適用 def）のリテラルが、フィールドの型（scalar は元の核の型）に渡せること
// （main/spec/types.hozo「互換」の 10: 整数のリテラルは float にも渡せる。array のフィールドに渡せるリテラルはない）。
func (c *checker) checkDefault(decl *ir.Model, fd *ir.Field, def *ir.Application, s shape) {
	lit := literalArg(def, "value")
	if lit == nil {
		return
	}
	fits := false
	if !s.array {
		switch lit.(type) {
		case ir.StringLiteral:
			fits = s.core == ir.CoreString
		case ir.IntLiteral:
			fits = s.core == ir.CoreInt || s.core == ir.CoreFloat
		case ir.FloatLiteral:
			fits = s.core == ir.CoreFloat
		case ir.BooleanLiteral:
			fits = s.core == ir.CoreBoolean
		}
	}
	if !fits {
		c.errorf(CodeDefaultType, decl.Name, "入力の model %s のフィールド %s の @%s のリテラル %s（%s）は、フィールドの型 %s に渡せない",
			decl.Name, fd.Name, cliDefault, ir.LiteralString(lit), ir.KindOf(lit), display(fd.Type))
	}
}

// coreOf は、型 t の元の核の型（scalar は、その継承を辿る）。string / boolean / int / float を元に持たなければ false。
func (c *checker) coreOf(t ir.Type) (ir.CoreName, bool) {
	for depth := 0; depth < 64; depth++ {
		switch x := t.(type) {
		case ir.CoreType:
			switch x.Name {
			case ir.CoreString, ir.CoreBoolean, ir.CoreInt, ir.CoreFloat:
				return x.Name, true
			}
			return nil, false
		case ir.RefType:
			s, ok := ir.As[ir.Scalar](c.p.Lookup(x.Target))
			if !ok {
				return nil, false
			}
			t = s.Base
		default:
			return nil, false
		}
	}
	return nil, false
}

// display は、メッセージに書く、型（main/spec/grammar.hozo「型」の綴り）。
func display(t ir.Type) string {
	if t == nil {
		return ""
	}
	return ir.Text(t)
}

// application は、apps のうち、デコレータ decorator（FQN）の適用。なければ nil。名前付きデコレータは展開済み。
func application(apps []ir.Application, decorator string) *ir.Application {
	for i := range apps {
		if apps[i].Decorator == decorator {
			return &apps[i]
		}
	}
	return nil
}

// literalArg は、適用 app の引数 param のリテラル。なければ nil。
func literalArg(app *ir.Application, param string) ir.Literal {
	for _, a := range app.Args {
		if a.Param == param {
			if l, ok := a.Value.(ir.LiteralValue); ok {
				return l.Literal
			}
		}
	}
	return nil
}

// stringArg は、適用 app の引数 param の文字列のリテラル。
func stringArg(app *ir.Application, param string) (string, bool) {
	s, ok := literalArg(app, param).(ir.StringLiteral)
	return s.Value, ok
}

// intArg は、適用 app の引数 param の整数のリテラル。
func intArg(app *ir.Application, param string) (int64, bool) {
	n, ok := literalArg(app, param).(ir.IntLiteral)
	return n.Value, ok
}

// nameArg は、名前を取るデコレータ（@cli.flag、@cli.env）の適用 app の名前: 引数 name。省いていれば、フィールドの名前
// （plugins/cli/spec/cli.hozo）。
func nameArg(app *ir.Application, fieldName string) string {
	if name, ok := stringArg(app, "name"); ok {
		return name
	}
	return fieldName
}
