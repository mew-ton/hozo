# コーパス `design`

言語機能全般を横断する標準コーパスです（`main/tests/corpus_emit_test.go` で `check.txt`・`emit/` ゴールデンと生成 Go の `go vet` を検証）。

## 構成

| パス | 役割 |
|---|---|
| `hozo.toml` | `server`・`client` および語彙型置き場（`http`・`browser.page`）を Go 基底 `go` で出力 |
| `server.hozo` / `client.hozo` | サーバー・クライアント間の型・状態・配線・分類・デコレータ仕様 |
| `testdata/expected/` | `check.txt`（基底のみのため未解釈デコレータの `CFG_REQ19` warning を含む）と `emit/` |

## ゴールデン更新

```bash
(cd main && go test ./tests -run 'TestCorpus.*design' -update)
```
