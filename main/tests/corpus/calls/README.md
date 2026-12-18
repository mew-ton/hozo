# コーパス `calls`

`calls` op・`implicit` 関数・デコレータの `implicit calls`・引数デコレータ・付け先別同名デコレータ・`@extern`・`@fakeable` の構文と IR・計算を検証するコーパスです（IR 検証は `main/tests/calls_test.go` の `TestCallsCorpusIR`、`check.txt` は `TestCorpusCheckGolden`）。

## 構成

| パス | 役割 |
|---|---|
| `hozo.toml` | `shop`・`sql`・`billing` の 3 単位（テスト用空トランスパイラ `none`） |
| `plugins/none/` | `sql.hozo` の本体なしデコレータを `interprets` に並べるにせものプラグインマニフェスト |
| `sql.hozo` / `billing.hozo` / `shop.hozo` | `implicit`・`calls`・`@extern`・`@fakeable`・引数デコレータの仕様 |
| `testdata/expected/check.txt` | 診断 0 件のゴールデン（`emit` ゴールデンはなし） |

## ゴールデン更新

```bash
(cd main && go test ./tests -run 'TestCorpusCheckGolden/hozoc-old/calls' -update)
```
