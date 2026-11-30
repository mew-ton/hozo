# 言語サーバー

## この文書が決めること

`hozoc lsp`（Language Server Protocol 3.17）の、まだ作っていない機能（「段階 4 の後」）。

ほかのことの持ち主は、仕様のファイル（決定 REPO_D118、MAIN_D296）:

- 話す範囲と、各機能の中身（通信、ライフサイクル、プロジェクト、診断、プラグインの診断と許し、定義へジャンプ、ホバー、ドキュメントのシンボル）: `main/spec/lsp.hozo` の要求 `hozo.lsp.server.Requirement`。満たすのは `main/internal/lsp` のテスト（`docs/testing.md`「単体テスト」）。
- 入口の op と、やり取りの形: `main/spec/lsp.hozo` の名前空間 `hozo.lsp`（形は、Go の型 `main/internal/lsp/protocol` の写し。持ち主を移す条件は、そのファイルの頭）。
- 言語サーバーだけが出す診断（LSP-*）の、ID と条件と重さ: `main/spec/diagnostics/hozoc.hozo` の分類 `hozo.diagnostics.Hozoc`。
- 機能の一覧と、本体への前提条件: `docs/requirements.md`「言語サーバー」。

## 段階 4 の後

- **補完**: 名前の位置で、`main/docs/resolve.md`「位置ごとに受け付ける種類」に合う名前。別の名前空間のものは修飾した形。
- **参照の検索**: 宣言から、それを参照しているトークンすべて。
- **コードアクション**: 診断の `Data` から作る。MATCH-2 → 足りないアームを足す。RES-1 で候補があれば置き換える。NS-5 → 同じプロジェクトの op なら `export` を足す。 配線の op の節（`throws`、`reads`、`effects`）を直すコードアクションは、ない: 節と、計算した分を、照合する診断が、なくなった（決定 MAIN_D129。THROWS-1、READS-2 は欠番）。
- **semantic tokens**: 型の位置の名前と値の位置の名前を区別して色を付ける（TextMate では命名規則に頼るしかない部分）。

この節の細部は、決定 REPO_D91 が決めた。
