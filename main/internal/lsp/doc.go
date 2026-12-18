// Package lsp は hozoc lsp の実装（Language Server Protocol 3.17 サーバー）。
//
// 入口は [Serve]。プロジェクト全体を解析単位とし、開いている文書は overlay として渡す。
// プラグインの check は打鍵ごとの解析とは分けて裏で走らせる。
// ログは Options.Log にのみ書き出し、標準エラーには書かない。
package lsp
