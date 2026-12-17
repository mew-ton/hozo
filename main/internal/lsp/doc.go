// Package lsp は hozoc lsp の中身（Language Server Protocol 3.17 のサーバー。振る舞いの持ち主は main/spec/lsp.hozo の hozo.lsp.server.Requirement）。
// 提供する機能と本体への前提条件は main/spec/lsp.hozo「機能と、本体への前提条件」にある。
//
// 入口は [Serve]。標準入出力（テストでは任意の io.Reader / io.Writer）の上で Content-Length 付きの
// JSON-RPC 2.0（main/internal/lsp/jsonrpc）を話し、要求の型は main/internal/lsp/protocol にある。
//
//   - ライフサイクル（main/spec/lsp.hozo の Requirement.Lifecycle）: initialize でワークスペースと位置のエンコーディングを決め、
//     initialized でプロジェクト全体の診断を一度発行し、shutdown / exit で終わる（server.go）。
//   - プロジェクト（main/spec/lsp.hozo の Requirement.Project）: 解析の単位はプロジェクト全体で、main/internal/project.LoadWith を
//     呼び直す。開いている文書の最新の内容を overlay として渡し、didChange は 150 ms 待ってまとめる。
//     解析し直すたびに、診断のあるファイルと、診断がなくなったファイル（空の配列）の publishDiagnostics を送り、
//     同じ内容なら送らない。一度も診断を送っていないファイルに空の配列は送らない（server.go、diagnostics.go）。
//   - 診断（main/spec/lsp.hozo の Requirement.Diagnostics）: hozoc build --no-emit と同じ main/internal/check の診断を LSP の Diagnostic に写す（diagnostics.go）。
//   - 定義へジャンプ（main/spec/lsp.hozo の Requirement.Definition）: sema の Ref の Target を Location に（definition.go、locate.go）。
//   - ホバー（main/spec/lsp.hozo の Requirement.Hover）: IR から宣言の見出しと説明、op なら throws / effects の Markdown（hover.go）。
//   - ドキュメントのシンボル（main/spec/lsp.hozo の Requirement.DocumentSymbols）: 構文木から DocumentSymbol の木（symbols.go）。
//   - hozo/vocabulary: `hozo:` の URI の語彙の内容（server.go）。
//
// ログは Options.Log にだけ書き、標準エラーには書かない（main/spec/lsp.hozo の Requirement.Transport）。
package lsp
