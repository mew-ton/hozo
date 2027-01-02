package pwgen

import (
	"bytes"
	"fmt"
	"slices"
	"sort"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/ts/tslang"
)

const (
	e2eSeed = "e2e.seed"
	dbTable = "db.table"
	sqlite  = "ts-sqlite"
)

// seedsOf は、行を入れる名前空間 S（PLAYWRIGHT_REQ15）。
type seedsOf struct {
	namespace string
	dir       string // S の型の定義元のディレクトリ
	rows      []seedRow
}

type seedRow struct {
	model, state, text string
}

// collectSeeds は、すべての model の @e2e.seed を、名前空間ごとに集め、PLAYWRIGHT_REQ16・17 を検査する。
func (g *generator) collectSeeds() ([]*seedsOf, error) {
	names := make([]string, 0, len(g.p.Namespaces))
	for i := range g.p.Namespaces {
		names = append(names, g.p.Namespaces[i].Name)
	}
	sort.Strings(names)
	var out []*seedsOf
	for _, n := range names {
		ns := g.p.Namespace(n)
		s := &seedsOf{namespace: n}
		first := ""
		for _, d := range ns.Decls {
			m, ok := ir.As[ir.Model](d)
			if !ok || !has(m.Decorators, e2eSeed) {
				continue
			}
			if first == "" {
				first = m.Name
			}
			state, ok := g.tableOf(ns, m.Name)
			if !ok {
				continue
			}
			for _, a := range applications(m.Decorators, e2eSeed) {
				text, err := jsonOf(argOf(a, "row"))
				if err != nil {
					g.errorf(codeInternal, m.Name, "まだ実装していない: @%s の値の %v", e2eSeed, err)
					continue
				}
				s.rows = append(s.rows, seedRow{model: m.Name, state: state, text: text})
			}
		}
		if first == "" {
			continue
		}
		home, err := tslang.HomeOf(g.view, n)
		if err != nil {
			return nil, err
		}
		if !slices.Contains(home.Config.Transpilers, sqlite) {
			g.errorf(codeSeedSqlite, first, "名前空間 %s の model に @%s が付いているが、その型の定義元の単位（%s）の transpilers に %s がない（行を入れる sqlite.ts がない）",
				n, e2eSeed, home.Dir, sqlite)
			continue
		}
		s.dir = home.Dir
		out = append(out, s)
	}
	return out, nil
}

// tableOf は、名前空間 ns の、要素の型が model の @db.table の状態（ちょうど一つでなければ、PLAYWRIGHT_REQ16 で断る）。
func (g *generator) tableOf(ns *ir.Namespace, model string) (string, bool) {
	var states []string
	for _, d := range ns.Decls {
		st, ok := ir.As[ir.State](d)
		if !ok || !has(st.Decorators, dbTable) {
			continue
		}
		if ref, ok := st.Element.(ir.RefType); ok && ref.Target == model {
			states = append(states, st.Name)
		}
	}
	switch len(states) {
	case 1:
		return states[0], true
	case 0:
		g.errorf(codeSeedTable, model, "model %s に @%s が付いているが、名前空間 %s に、要素の型が %s の @%s の状態がない（行を入れる表が決まらない）",
			model, e2eSeed, ns.Name, model, dbTable)
	default:
		g.errorf(codeSeedTable, model, "model %s に @%s が付いているが、要素の型が %s の @%s の状態が %d つある（%s。行を入れる表が一つに決まらない）",
			model, e2eSeed, model, dbTable, len(states), strings.Join(states, "、"))
	}
	return "", false
}

func sqliteAlias(namespace string) string { return tslang.Alias(namespace) + "$sqlite" }

// sqliteImport は、ディレクトリ from から、S の sqlite.ts を引く相対パス。
func sqliteImport(from string, s *seedsOf) string {
	return strings.TrimSuffix(tslang.Import(from, s.dir), "types.js") + "sqlite.js"
}

const sqliteHelper = `
function $sqlite(file: string | undefined, name: string, tables: { createTables(db: DatabaseSync): void; reset(db: DatabaseSync): void }, rows: (db: DatabaseSync) => void): void {
  if (file === undefined || file === "") {
    throw new Error(` + "`use.databases.${name} is not set: @e2e.seed needs the path of the SQLite database`" + `);
  }
  const db = new DatabaseSync(file, { enableForeignKeyConstraints: true });
  try {
    tables.createTables(db);
    tables.reset(db);
    db.exec("BEGIN");
    try {
      db.exec("PRAGMA defer_foreign_keys = ON");
      rows(db);
      db.exec("COMMIT");
    } catch (e) {
      db.exec("ROLLBACK");
      throw e;
    }
  } finally {
    db.close();
  }
}
`

// databaseFile は、database.ts を作る（PLAYWRIGHT_REQ15）。
func (g *generator) databaseFile() string {
	var b bytes.Buffer
	b.WriteString(header())
	b.WriteString("import { DatabaseSync } from \"node:sqlite\";\nimport * as $pw from \"@playwright/test\";\nimport * as $rt from \"@hozo/runtime\";\n")
	for _, s := range g.seeds {
		fmt.Fprintf(&b, "import * as %s from %s;\n", tslang.Alias(s.namespace), tslang.String(tslang.Import(g.view.Config.Dir, s.dir)))
		fmt.Fprintf(&b, "import * as %s from %s;\n", sqliteAlias(s.namespace), tslang.String(sqliteImport(g.view.Config.Dir, s)))
	}
	b.WriteString("\nexport interface Databases {\n")
	for _, s := range g.seeds {
		fmt.Fprintf(&b, "  readonly %s: string;\n", tslang.String(s.namespace))
	}
	b.WriteString("}\n\nexport async function resetDatabase(): Promise<void> {\n")
	b.WriteString("  const databases = ($pw.test.info().project.use as { readonly databases?: Partial<Databases> }).databases ?? {};\n")
	for _, s := range g.seeds {
		alias := sqliteAlias(s.namespace)
		fmt.Fprintf(&b, "  $sqlite(databases[%s], %s, %s, (db) => {\n", tslang.String(s.namespace), tslang.String(s.namespace), alias)
		for _, r := range s.rows {
			fmt.Fprintf(&b, "    %s.insert%s(db, $rt.json.parse(%s.%s, %s));\n", alias, tslang.Upper(r.state[strings.LastIndex(r.state, ".")+1:]),
				tslang.Alias(s.namespace), tslang.DeclName(r.model, s.namespace), tslang.String(r.text))
		}
		b.WriteString("  });\n")
	}
	b.WriteString("}\n")
	b.WriteString(sqliteHelper)
	return b.String()
}
