# 語彙のプラグイン valid のパッケージ

## この文書が決めること

語彙のプラグイン valid が外へ出す Go のパッケージ（`plugins/valid/validvocab`）の、責務と、主な API。プラグインの `main` と `internal/` の下は `docs/packages.md`「`plugins/<名前>`」。ディレクトリ、モジュール、依存の向きの持ち主は `docs/packages.md` の、同じ名前の見出し。外へ出すパッケージの形を約束しないこと（決定 LANG_ADR76）は、同「パッケージ」。

## `plugins/valid/validvocab`（外へ出す）

`plugins/valid/docs/plugin-valid.md`「制約」、`plugins/valid/spec/valid.hozo` の `Constraint.VALID_REQ2`（形式）、`Check.Targets`（確かめる型）、`plugins/valid/docs/plugin-valid.md`「値一つを確かめる」「診断」と、使い方の決まり（`plugins/valid/spec/requirements.hozo` の要求 `hozo.valid.Requirement`）の写し: 語彙 `valid` の、言語に依らない読み解き。語彙のプラグイン `valid`（`plugins/valid`）と、`valid` の制約を読むプラグイン（`go-valid`、`rust-valid`、`go-cli`、`plugins/http/httpvocab` を通して語彙のプラグイン `http`）が共有する（決定 LANG_ADR66）。読むのは `ir.Program` だけで、単位にも、言語にも、依らない。

```go
const Namespace = "valid"                              // この語彙の名前空間
const Min, Max, Length, Pattern, Format                // 標準の制約のデコレータの FQN
const NameCount = "count"                              // 配列のフィールドに付けた length の、違反の名前
func Standard(decorator string) bool                   // valid の標準の制約（min / max / length / pattern / format）の FQN か
func Applied(decorator string) bool                    // `@valid.*` か（標準の制約と、標準でない valid の制約）
func Formats() []string                                // format の name として書ける名前
func Check(p *ir.Program) []plugin.Diagnostic          // すべての名前空間の scalar と model のフィールドの制約を読み解いた診断（VALID_REQ*）
type Constraint struct { Decorator, Name string; Core ir.CoreName; Bound float64; BoundText string; HasMin, HasMax bool; Min, Max int64; Regex, Format string; Count bool }   // 読んだ制約一つ。Name は、違反の名前
type Problem struct { Code, Message string }           // 制約の使い方の誤り一つ（エラーコード VALID_REQ* と、メッセージ）
func Scalar(p *ir.Program, s *ir.Scalar) ([]Constraint, []Problem)             // scalar に付いた標準の制約（書かれた順）と、誤り
func Field(p *ir.Program, m *ir.Model, f *ir.Field) ([]Constraint, []Problem)  // model のフィールドに付いた標準の制約（書かれた順）と、誤り
func CoreOf(p *ir.Program, t ir.Type) (ir.CoreName, bool)                      // 元の型（scalar の継承を辿った核の型）
func Checked(p *ir.Program) map[string]bool                                     // 確かめる型（Check.Targets）の scalar、model、union の FQN の集合
func Through(p *ir.Program, t ir.Type) ir.Type                                  // フィールドの型を、optional、array、インデックスの model の値を通して見た型
type Mismatch struct { Decorator, Text, Scalar string } // 値が合わなかった制約一つ: デコレータの FQN（valid.min）、書き方（@valid.min(1)）、
                                                       // scalar に付いた制約なら、その scalar の FQN（フィールドに付いたものなら ""）
func CheckLiteral(p *ir.Program, field *ir.Field, lit ir.Literal) []Mismatch   // リテラル lit が、フィールド field の制約に合うか。合わなかった制約を返す
```

- 制約を出すトランスパイラは、`Checked` で、どの型の値を確かめるかを求め（規則を自分で計算しない。決定 VALID_ADR8）、`Scalar` と `Field` で、自分の出力の型の制約を読む。誤り（`Problem`）が返れば、語彙のプラグインの検査を通っていない仕様で、トランスパイラは、診断にせず、異常終了する（`plugins/go-valid/docs/plugin-go-valid.md`「診断」）。
- `CheckLiteral` は、値一つを制約で確かめる、ただ一つの写し（`plugins/valid/docs/plugin-valid.md`「値一つを確かめる」）。境界のデコレータが補う値（`@http.default`、`@cli.default`）を、`http` の HTTP_REQ21 と、`go-cli` の GOCLI_REQ19 が、これで確かめる。リテラルがフィールドの型に渡せることは、先に確かめてある（HTTP_REQ20、語彙のプラグイン `cli` の CLI_REQ10）。`format` は `runtime.CheckFormat` を、そのまま呼ぶ（`runtime` に依存するのは、このため）。
