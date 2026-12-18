// Package runtime は生成された Go コードが import する共通ランタイム（標準ライブラリのみ依存）。
// 基底コード・go-valid（GOVALID_REQ6）・go-sqlite（GOSQL_REQ8）の依存先をこの 1 パッケージに集約し、
// 公開 API は生成ファイルヘッダの版（GO_REQ2）と合わせて互換を保つ。
package runtime
