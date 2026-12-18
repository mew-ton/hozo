// Package schema は IR の JSON Schema（ir.schema.json）を置く。
// 手編集せず `go generate ./schema/...` で再生成する。
package schema

//go:generate go run ../internal/tools/irschema -o ir.schema.json
