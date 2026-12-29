# コーパス `state`

状態の分類（複数状態対象含む）・遷移効果（`Effect.target` の `transition`）・状態 `match` 計算を検証するコーパスです（`cli/tests/corpus.rs`）。

## 構成

| パス | 役割 |
|---|---|
| `hozo.toml` | `shop` を Go 基底 `go` で出力する 1 単位 |
| `shop.hozo` | 状態分類・遷移効果・状態 `match` の各ケース |
| `testdata/expected/` | `check.txt` と `emit/` |
