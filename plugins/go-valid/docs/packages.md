# トランスパイラ go-valid のパッケージ

## この文書が決めること

トランスパイラ go-valid の Go のパッケージ（`plugins/go-valid/govalid`）が、何を持ち、何を外へ出すか。リポジトリのディレクトリ、モジュール、パッケージどうしの依存の向き、外へ出すパッケージの扱い（見本の SDK で、形は約束しない）の持ち主は `docs/packages.md`「ディレクトリ」「モジュール」「依存の向き」「パッケージ」。

## `plugins/go-valid/govalid`（外へ出す）

`plugins/go-valid/spec/go-valid.hozo` の `Requirement.HasValidate` の規則の写し。`go-valid` と、`Validate` を呼ぶ相乗り（`go-http`、`go-cli`）が共有する。どのデコレータが `@valid.*` かは、`plugins/valid/validvocab` の `Applied`。

```go
func HasValidate(p *ir.Program, typeFQN string) bool   // その scalar か model が Validate を持つか。仕様だけで決まる
func Through(p *ir.Program, t ir.Type) ir.Type         // フィールドの型を、optional、array、インデックスの model の値を通して見た型
const Transpiler = "go-valid"                          // Validate を出すトランスパイラの名前
func Unlisted(view *ir.View, namespace string) (unit int, ok bool)   // view の単位から見た namespace の型の置き場の単位が、transpilers に go-valid を並べていなければ、
                                                       // その単位が何番目の [[emit]] かと true。並べていれば、または置き場がなければ、0 と false
```

- `Unlisted` は、別の名前空間の型の `Validate` を呼べるかを見る、ただ一つの写し（`plugins/go-valid/spec/go-valid.hozo` の `Requirement.Output`）: `Validate` は型の定義のパッケージにしか書けないので、呼ぶコードは、その型の置き場（`main/docs/config.md`「型の置き場」）の単位が `go-valid` を並べているときにだけコンパイルできる。`go-valid` の GOVALID-3、`go-http` の GOHTTP-11、`go-cli` の CLI-9 が、これで確かめる。置き場は `View.namespaces` と `View.config` だけから求まる。
