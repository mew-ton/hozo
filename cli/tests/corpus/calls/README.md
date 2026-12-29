# コーパス `calls`

`calls` 周りの構文と IR・計算を検証するコーパスです（`cli/tests/corpus.rs`）。

## 構成

| パス | 役割 |
|---|---|
| `hozo.toml` | `shop`・`sql`・`billing` の 3 単位（テスト用空トランスパイラ `none`） |
| `plugins/none/` | `sql.hozo` の本体なしデコレータを `interprets` に並べるにせものプラグインマニフェスト |
| `sql.hozo` / `billing.hozo` / `shop.hozo` | 仕様 |
| `testdata/expected/check.txt` | 診断 0 件のゴールデン（`emit` ゴールデンはなし） |
