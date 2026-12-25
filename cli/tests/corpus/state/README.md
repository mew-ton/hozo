# コーパス `state`

状態の分類（複数状態対象含む）・遷移効果（`Effect.target` の `transition`）・状態 `match` 計算を検証するコーパスです（IR 検証は `main/tests/state_test.go` の `TestStateCorpusIR`、出力検証は `TestCorpusEmitGolden`）。

## 構成

| パス | 役割 |
|---|---|
| `hozo.toml` | `shop` を Go 基底 `go` で出力する 1 単位 |
| `shop.hozo` | 状態分類・遷移効果・状態 `match` の各ケース |
| `testdata/expected/` | `check.txt` と `emit/`（生成 Go は `go vet` も検証） |

## ゴールデン更新

```bash
(cd main && go test ./tests -run 'TestCorpus.*state' -update)
```
