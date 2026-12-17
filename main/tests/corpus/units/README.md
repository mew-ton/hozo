# コーパス `units`

`hozo.toml` の複数単位・`in` によるファイル絞り込み・子孫名前空間指定・単位間 import を検証するコーパスです（`main/tests/units_test.go` の `TestUnitsCorpus`、`TestCorpusEmitGolden`）。

## 構成

| パス | 役割 |
|---|---|
| `hozo.toml` | Go 基底 `go` の 4 単位（`stock`、`shop`＋`in = ["shop/api.hozo"]`、`shop` 全体、`shop.admin`） |
| `t.hozo` | テスト用印語彙（出力対象外） |
| `stock.hozo` / `shop/api.hozo` / `shop/batch.hozo` | 複数単位・`in` 絞り込み・子孫名前空間の仕様 |
| `testdata/expected/` | `check.txt` と `emit/`（`gen/{stock,api,batch,admin}`、生成 Go は `go vet` も検証） |

## ゴールデン更新

```bash
(cd main && go test ./tests -run 'TestCorpus.*units' -update)
```
