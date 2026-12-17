// Package schema は IR の JSON スキーマ ir.schema.json を置くディレクトリ（CONTRIBUTING.md「ディレクトリ」）。
//
// ir.schema.json は Go の ir / plugin パッケージから plugins/language/internal/tools/irschema が生成する
// （CONTRIBUTING.md「生成するもの」）。手で編集せず、`plugins/language` で `go generate ./schema/...` で作り直す。
// CI は生成し直して差分がないことを確かめる（CONTRIBUTING.md「生成物の一致」）。
package schema

//go:generate go run ../internal/tools/irschema -o ir.schema.json
