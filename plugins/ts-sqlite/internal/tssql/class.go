package tssql

import (
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/db/dbvocab"
	"github.com/mew-ton/hozo/plugins/db/sqlite"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/ts/tslang"
)

// queryHelpers は、状態ストアの実装が文を実行する関数（TSSQL_REQ10・12・13）。使うものだけを、この順に出す。
var queryHelpers = []struct{ name, text string }{
	{"$get", `// $get は、sql で一行を引く（整数は bigint で）。なければ undefined。
function $get(db: DatabaseSync, sql: string, ...args: SQLInputValue[]): Record<string, SQLOutputValue> | undefined {
  const s = db.prepare(sql);
  s.setReadBigInts(true);
  return s.get(...args);
}
`},
	{"$all", `// $all は、sql で行のすべてを引く（整数は bigint で）。
function $all(db: DatabaseSync, sql: string, ...args: SQLInputValue[]): Record<string, SQLOutputValue>[] {
  const s = db.prepare(sql);
  s.setReadBigInts(true);
  return s.all(...args);
}
`},
	{"$conflict", `// $conflict は、run が一意の制約に当たったら、conflict() を投げる。ほかのエラーは、そのまま投げる。
function $conflict(run: () => void, conflict: () => Error): void {
  try {
    run();
  } catch (e) {
    if (e instanceof Error && e.message.includes(` + "\"" + sqlite.Conflict + "\"" + `)) {
      throw conflict();
    }
    throw e;
  }
}
`},
}

// class は、表の状態 t の <状態>Table（TSSQL_REQ10）。
func (f *file) class(t *dbvocab.TableState) string {
	table := f.e.table(t)
	row := f.ref(t.Model.Decl.Name)
	read := readFunc(t)
	var b strings.Builder
	b.WriteString("export class " + tslang.Upper(t.Name) + "Table {\n  readonly db: DatabaseSync;\n\n  constructor(db: DatabaseSync) {\n    this.db = db;\n  }\n\n")
	b.WriteString("  isEmpty(): boolean {\n    return " + f.use("$get") + "(this.db, " + tslang.String(sqlite.Count(table)) + ")?.[\"COUNT(*)\"] === 0n;\n  }\n\n")
	b.WriteString("  get(): " + row + "[] {\n    return " + f.use("$all") + "(this.db, " + tslang.String(sqlite.Select(table, "", false, "")) + ").map(" + read + ");\n  }\n\n")
	b.WriteString("  post(value: " + row + "): void {\n    insert" + tslang.Upper(t.Name) + "(this.db, value);\n  }\n")
	for _, d := range f.e.p.Namespace(f.e.view.Viewer).Decls {
		if x, ok := ir.As[ir.Read](d); ok {
			if v := f.e.vocab.Reads[x.Name]; v != nil && v.Table == t {
				b.WriteString("\n" + f.read(x, v, table))
			}
		}
		if x, ok := ir.As[ir.Effect](d); ok {
			if v := f.e.vocab.Effects[x.Name]; v != nil && v.Table == t {
				b.WriteString("\n" + f.effect(x, v, table))
			}
		}
	}
	b.WriteString("}\n")
	return b.String()
}

func (f *file) use(helper string) string {
	f.helpers[helper] = true
	return helper
}

// signature は、read か効果のメソッドの頭: `name(a: A, b: B): R {`。
func (f *file) signature(name string, params []ir.OpParam, returns string) string {
	list := make([]string, len(params))
	for i, p := range params {
		list[i] = tslang.ParamName(p.Name) + ": " + f.tsType(p.Type)
	}
	return "  " + tslang.MethodKey(name[strings.LastIndex(name, ".")+1:]) + "(" + strings.Join(list, ", ") + "): " + returns + " {\n"
}

// read は、@db.find か @db.list の read のメソッド（TSSQL_REQ12）。
func (f *file) read(r *ir.Read, v *dbvocab.ReadDecl, table sqlite.Table) string {
	var columns, args []string
	for _, c := range v.Conds {
		columns = append(columns, c.Column.Name)
		args = append(args, f.condition(v.Table.Model, c))
	}
	latest := ""
	if v.Latest != nil {
		latest = v.Latest.Name
	}
	find := v.Kind == dbvocab.Find
	query := tslang.String(sqlite.Select(table, sqlite.Where(columns), find, latest))
	call := "(this.db, " + query + strings.Join(prefixed(args), "") + ")"
	head := f.signature(r.Name, r.Params, f.tsType(r.Returns))
	if find {
		return head + "    const r = " + f.use("$get") + call + ";\n    return r === undefined ? undefined : " + readFunc(v.Table) + "(r);\n  }\n"
	}
	return head + "    return " + f.use("$all") + call + ".map(" + readFunc(v.Table) + ");\n  }\n"
}

// effect は、@db.insert / @db.update / @db.delete の効果のメソッド（TSSQL_REQ13）。
func (f *file) effect(x *ir.Effect, v *dbvocab.EffectDecl, table sqlite.Table) string {
	var run string
	switch v.Kind {
	case dbvocab.Insert:
		run = "insert" + tslang.Upper(v.Table.Name) + "(this.db, " + tslang.ParamName(x.Params[0].Name) + ")"
	case dbvocab.Update:
		run = "this.db.prepare(" + tslang.String(sqlite.Update(table)) + ").run(..." + argsFunc(v.Table) + "(" + tslang.ParamName(x.Params[0].Name) + "))"
	default:
		var columns, args []string
		for _, c := range v.Conds {
			columns = append(columns, c.Column.Name)
			args = append(args, f.condition(v.Table.Model, c))
		}
		run = "this.db.prepare(" + tslang.String(sqlite.Delete(table, sqlite.Where(columns))) + ").run(" + strings.Join(args, ", ") + ")"
	}
	head := f.signature(x.Name, x.Params, "void")
	if v.Conflict == "" {
		return head + "    " + run + ";\n  }\n"
	}
	return head + "    " + f.use("$conflict") + "(() => " + run + ", () => new " + f.ref(v.Conflict) + "());\n  }\n"
}

func prefixed(args []string) []string {
	out := make([]string, len(args))
	for i, a := range args {
		out[i] = ", " + a
	}
	return out
}

// condition は、条件 c の値: 引数か、@db.where のリテラルを、列のしまい方で変えたもの（TSSQL_REQ12）。
func (f *file) condition(m *dbvocab.Model, c dbvocab.Condition) string {
	s := f.e.store(m, c.Column.Name)
	if c.Param != nil {
		return f.value(c.Column, s, tslang.ParamName(c.Param.Name))
	}
	switch l := c.Literal.(type) {
	case ir.StringLiteral:
		return tslang.String(l.Value)
	case ir.IntLiteral:
		if s.Decorator == dbvocab.Float {
			return strconv.FormatInt(l.Value, 10)
		}
		return strconv.FormatInt(l.Value, 10) + "n"
	case ir.FloatLiteral:
		return strconv.FormatFloat(l.Value, 'g', -1, 64)
	case ir.BooleanLiteral:
		if l.Value {
			return "1n"
		}
		return "0n"
	}
	return "null"
}

// reader は、表の状態 t の $read<状態>: 引いた行を、表の model の値にする（TSSQL_REQ11）。
func (f *file) reader(t *dbvocab.TableState) string {
	f.rt = true
	stores := f.e.stores[t.Model.Decl.Name]
	var b strings.Builder
	b.WriteString("function " + readFunc(t) + "(r: Record<string, SQLOutputValue>): " + f.ref(t.Model.Decl.Name) + " {\n  const f: string[] = [];\n")
	for i, c := range t.Model.Columns {
		v := "r[" + tslang.String(c.Name) + "]"
		var json string
		switch stores[i].Decorator {
		case dbvocab.Int, dbvocab.JSON:
			json = "String(" + v + ")"
		case dbvocab.Bool:
			json = "(" + v + " === 1n ? \"true\" : \"false\")"
		default:
			json = "JSON.stringify(" + v + ")"
		}
		push := "f.push(`\"" + c.Name + "\":${" + json + "}`);"
		if c.Nullable {
			b.WriteString("  if (" + v + " !== null) {\n    " + push + "\n  }\n")
		} else {
			b.WriteString("  " + push + "\n")
		}
	}
	b.WriteString("  return $rt.json.parse(" + f.ref(t.Model.Decl.Name) + ", `{${f.join(\",\")}}`);\n}\n")
	return b.String()
}

func readFunc(t *dbvocab.TableState) string { return "$read" + tslang.Upper(t.Name) }

// tsType は、型 t の TypeScript の型（TS_REQ6。対象は Node.js）。
func (f *file) tsType(t ir.Type) string {
	switch x := t.(type) {
	case ir.CoreType:
		switch x.Name.(type) {
		case ir.CoreNameString:
			return "string"
		case ir.CoreNameBoolean:
			return "boolean"
		case ir.CoreNameInt, ir.CoreNameFloat:
			return "number"
		}
		f.rt = true
		return "$rt." + map[string]string{"datetime": "DateTime", "duration": "Duration", "date": "Date", "time": "Time", "unknown": "Unknown"}[ir.Text(x)]
	case ir.RefType:
		return f.ref(x.Target)
	case ir.OptionalType:
		return f.tsType(x.Of) + " | undefined"
	case ir.ArrayType:
		inner := f.tsType(x.Of)
		if _, optional := x.Of.(ir.OptionalType); optional {
			inner = "(" + inner + ")"
		}
		return inner + "[]"
	case ir.CaseType:
		return f.tsType(x.Of)
	}
	return "never"
}
