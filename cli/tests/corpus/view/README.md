# コーパス `view`

`plugins/language/spec/ir-spec.hozo`（`IRSpec`）の正規化・`View`・JSON と `plugins/language/spec/check.hozo` の計算手順を 1 つのプロジェクトで端から端まで検証するコーパスです（`main/tests/view_test.go`・`main/tests/corpus_emit_test.go`）。

## 構成

| パス | 役割 |
|---|---|
| `hozo.toml` | `api`・`web`・`browser.page`（`gen/page`）の 3 単位（すべてテスト用基底 `view-dump`） |
| `t.hozo` | テスト用印語彙（`@t.entry`、出力対象外） |
| `api.hozo` / `web.hozo` | サーバー・ブラウザ側の各構文および計算ケース |
| `plugins/view-dump/` | 受け取った `View` を整形 JSON として `view.json` に出すテスト用基底プラグイン |
| `testdata/expected/` | `check.txt`・`view.web.json`・`emit/` のゴールデン |

## 想定する診断

- error は 0 件。
- `web.hozo` の `@offlineFallback` 適用に対する `DEC_REQ5`（warning）1 件は、`recovers` による効果不明の計算を検証するため意図的に残しています。

## ゴールデン更新

```bash
(cd main && go test ./tests -run 'TestViewFromEntry|TestCorpus.*view' -update)
```
