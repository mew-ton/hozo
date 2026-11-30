# 語彙のプラグイン db のパッケージ

## この文書が決めること

語彙のプラグイン db が外へ出す Go のパッケージ（`plugins/db/dbvocab`）の、責務と、主な API。プラグインの `main` と `internal/` の下は `docs/packages.md`「`plugins/<名前>`」。ディレクトリ、モジュール、依存の向きの持ち主は `docs/packages.md` の、同じ名前の見出し。外へ出すパッケージの形を約束しないこと（決定 LANG_ADR76）は、同「パッケージ」。

## `plugins/db/dbvocab`（外へ出す）

`plugins/db/docs/plugin-db.md`「対象」「表」「キーと参照」「read」「効果」「列と引数の型」「診断」と、使い方の決まり（`plugins/db/spec/requirements.hozo` の要求 `hozo.db.Requirement`）の写し: 語彙 `db` の、言語にも保存先にも依らない読み解き。語彙のプラグイン `db`（`plugins/db`）と、`db` の語彙を出すプラグイン（`go-sqlite`）が共有する（決定 LANG_ADR66）。読むのは `ir.Program` だけで、単位にも、言語にも、保存先にも、依らない。

```go
const Namespace = "db"                                 // この語彙の名前空間
const Table, Text, Int, Float, Bool, Datetime, Date, Time, JSON, Key, Unique, Ref,
      Find, List, Where, Latest, Insert, Update, Delete, Conflict, Transaction   // 語彙のデコレータの FQN
func Check(p *ir.Program) []plugin.Diagnostic          // すべての名前空間を読み解いた診断（DB_REQ*）。同じ診断は、一度だけ
func ReadNamespace(p *ir.Program, name string) *Reading // 名前空間一つの読み解き
type Reading struct {                                  // 名前空間 N の読み解き
	Name    string                                     // N の名前
	Marked  int                                        // @db.table の付いた N の状態の数（表にならなかったものを含む）
	Tables  []*TableState                              // 表の状態（宣言順）
	Models  []*Model                                   // 表の model（表の状態の順。同じ model は一度）
	Reads   map[string]*ReadDecl                       // FQN → @db.find か @db.list を付けた read
	Effects map[string]*EffectDecl                     // FQN → 効果のデコレータを、ちょうど一つ付けた効果
	Errors  []plugin.Diagnostic                        // N の診断（DB_REQ*）
}
func (r *Reading) TableOf(state string) *TableState    // FQN が state の、表の状態。なければ nil
func (r *Reading) ModelOf(model string) *Model         // FQN が model の、表の model。なければ nil
type TableState struct { State *ir.State; Name string; Model *Model }           // 表の状態一つ。Name は、表の名前（状態の名前）
type Model struct { Decl *ir.Model; Columns []*Column }                         // 表の model 一つ。Columns は、Decl.Fields と同じ順
func (m *Model) Keys() []*Column                       // @db.key の付いた列
func (m *Model) Column(name string) *Column            // 名前が name の列。なければ nil
type Column struct { Name string; Type ir.Type; Nullable, Key, Unique bool; Ref, RefTable, RefColumn string }   // 列一つ。しまい方は、持たない
type Condition struct { Column *Column; Param *ir.OpParam; Literal ir.Literal } // 条件一つ: 列が、引数か、@db.where のリテラルと同じ
type ReadDecl struct { Decl *ir.Read; Apps []ir.Application; Kind string; Table *TableState; Conds []Condition; Latest *Column; OK bool }
type EffectDecl struct { Decl *ir.Effect; Kind string; Table *TableState; Conds []Condition; Conflict string; OK bool }
func ClassOf(p *ir.Program, t ir.Type) string          // 型の種類: 核の型の名前（scalar は元の核の型）、"array"、"model"。どれでもなければ ""
func LiteralText(lit ir.Literal) string                // リテラルの、仕様での書き方
```

- `db` の語彙を出すトランスパイラは、`ReadNamespace` で、自分の出力の名前空間を読む。`Errors` が空でなければ、語彙のプラグインの検査を通っていない仕様で、トランスパイラは、診断にせず、異常終了する（`plugins/go-sqlite/docs/plugin-go-sqlite.md`「診断」）。
- **しまい方のデコレータは、読まない**（`plugins/db/docs/plugin-db.md`「しまい方」）。トランスパイラは、`Model.Decl.Fields` の、列と同じ位置のフィールドから、自分で読む。
- `OK` は、その宣言に、食い違い（DB_REQ*）がないこと。デコレータの言うことが決まらない宣言（DB_REQ18、DB_REQ22、DB_REQ23、DB_REQ28）は、`Reads` と `Effects` に入らない。
