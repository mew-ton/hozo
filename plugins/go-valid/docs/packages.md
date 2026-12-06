# トランスパイラ go-valid のパッケージ

## この文書が決めること

トランスパイラ go-valid が外へ出す Go のパッケージ（`plugins/go-valid/govalid`）の、責務と、主な API。プラグインの `main` と `internal/` の下は `docs/packages.md`「`plugins/<名前>`」。ディレクトリ、モジュール、依存の向きの持ち主は `docs/packages.md` の、同じ名前の見出し。外へ出すパッケージの形を約束しないこと（決定 LANG_ADR76）は、同「パッケージ」。

## `plugins/go-valid/govalid`（外へ出す）

`plugins/go-valid/spec/go-valid.hozo` の `Requirement.GOVALID_REQ1` の規則の写し。`go-valid` と、`Validate` を呼ぶ相乗り（`go-http`、`go-cli`）が共有する。確かめる型の規則は、`plugins/valid/validvocab` の `Checked`（`plugins/valid/spec/valid.hozo` の `Check.Targets`）で、ここは、それを Go の `Validate` に読み替えるだけ。

```go
func HasValidate(p *ir.Program, typeFQN string) bool   // その scalar か model が Validate を持つか（validvocab.Checked に入る scalar と model）。仕様だけで決まる
const Transpiler = "go-valid"                          // Validate を出すトランスパイラの名前
func Unlisted(view *ir.View, namespace string) (unit int, ok bool)   // view の単位から見た namespace の型の置き場の単位が、transpilers に go-valid を並べていなければ、
                                                       // その単位が何番目の [[emit]] かと true。並べていれば、または置き場がなければ、0 と false
```

- `Unlisted` は、別の名前空間の型の `Validate` を呼べるかを見る、ただ一つの写し（`plugins/go-valid/spec/go-valid.hozo` の `Requirement.GOVALID_REQ2`）: `Validate` は型の定義のパッケージにしか書けないので、呼ぶコードは、その型の置き場（`main/docs/config.md`「型の置き場」）の単位が `go-valid` を並べているときにだけコンパイルできる。`go-valid` の GOVALID_REQ7、`go-http` の GOHTTP_REQ12、`go-cli` の GOCLI_REQ14 が、これで確かめる。置き場は `View.namespaces` と `View.config` だけから求まる。
