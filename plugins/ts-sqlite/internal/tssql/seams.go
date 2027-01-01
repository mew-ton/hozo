package tssql

import (
	"slices"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/ts/tslang"
)

// seam は、Seams のメソッドのうち、ts-sqlite が宣言したシームのもの一つ（TSSQL_REQ16）。
type seam struct {
	op        *ir.Op
	decorator string
}

// transactionText は、@db.transaction の始め方と終わり方（TSSQL_REQ16）。
const transactionText = `// $transaction は、run を、db の一つのトランザクションの中で呼ぶ。run が投げれば取り消して、そのまま投げる。
// SAVEPOINT は、トランザクションの外なら始め、中なら入れ子になる: 取り消すのは、その SAVEPOINT まで。確定するのは、いちばん外側の RELEASE。
function $transaction<R>(db: DatabaseSync, run: () => R): R {
  db.exec('SAVEPOINT "hozo"');
  let out: R;
  try {
    out = run();
  } catch (e) {
    db.exec('ROLLBACK TO "hozo"; RELEASE "hozo"');
    throw e;
  }
  db.exec('RELEASE "hozo"');
  return out;
}
`

// seams は、N の単位の対象の op の、ts-sqlite が宣言したシーム（op の宣言順、その中は Op.decorators の順）。
func (e *emitter) seams() []seam {
	var out []seam
	for _, d := range e.p.Namespace(e.view.Viewer).Decls {
		o, ok := ir.As[ir.Op](d)
		if !ok || !e.view.InUnit(o.Name) {
			continue
		}
		for _, a := range o.Decorators {
			if e.view.Config.Seams[a.Decorator] == TranspilerName {
				out = append(out, seam{op: o, decorator: a.Decorator})
			}
		}
	}
	return out
}

// checkSeams は、シームを持つ op を検査する（TSSQL_REQ17・18）。
func (e *emitter) checkSeams(async tslang.Async) {
	for i, s := range e.list {
		if i > 0 && e.list[i-1].op == s.op {
			continue
		}
		if async[s.op.Name] {
			e.errorf(codeAsync, s.op.Name, "op %s は非同期なので、@%s を ts-sqlite は実装できない（node:sqlite の接続は一つで、中身が待つ間に、ほかの処理の文が、同じトランザクションに入る）", s.op.Name, s.decorator)
		}
		if e.vocab.Marked == 0 {
			e.errorf(codeTxNoTable, s.op.Name, "op %s に @%s が付いているのに、名前空間 %s に @db.table の付いた状態がない（%s を出せない）", s.op.Name, s.decorator, e.view.Viewer, FileName)
		}
	}
}

// dbSeams は、DbSeams（TSSQL_REQ16）。
func (f *file) dbSeams() string {
	var b strings.Builder
	b.WriteString("export class DbSeams {\n  readonly db: DatabaseSync;\n\n  constructor(db: DatabaseSync) {\n    this.db = db;\n  }\n")
	for _, s := range f.e.list {
		args := make([]string, len(s.op.Params))
		for i, p := range s.op.Params {
			args[i] = tslang.ParamName(p.Name)
		}
		body := "body"
		for slices.Contains(args, body) {
			body += "_"
		}
		name := tslang.SeamMethod(s.op.Name, s.decorator)
		b.WriteString("\n  readonly " + name + ": " + tslang.SeamsIface + "[" + tslang.String(name) + "] = (" + strings.Join(append(slices.Clone(args), body), ", ") + ") =>\n")
		b.WriteString("    " + f.use("$transaction") + "(this.db, () => " + body + "(" + strings.Join(args, ", ") + "));\n")
	}
	b.WriteString("}\n")
	return b.String()
}
