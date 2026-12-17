# Hozo for VS Code

Hozo 仕様ファイル（`.hozo`）のシンタックスハイライトと言語サーバー（`hozoc lsp`）連携を提供する VS Code 拡張です。

## 必要なもの

- `PATH` 上の `hozoc`（任意のパスを使う場合は設定 `hozo.hozocPath` で指定）

## 開発とテスト

```bash
npm ci
npm run build
npm test
```

TextMate 文法（`syntaxes/hozo.tmLanguage.json`）はリポジトリの `main/internal/tools/tmgrammar`（`make generate`）から生成します（詳細はルート `CONTRIBUTING.md`）。
