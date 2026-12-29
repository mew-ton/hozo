# コーパス `model`

コード生成単位を持たない名前空間・印だけのデコレータ・`hozo.toml` なし検査（「モデルが先」、`spec/requirements.hozo` の `Principle.ModelFirst`）と、前回出力の削除動作を検証するコーパスです（`cli/tests/corpus.rs`）。

## 構成

| パス | 役割 |
|---|---|
| `hozo.toml` | テスト用空トランスパイラ `none` を使う単位（出力対象外の名前空間・デコレータを混在） |
| `*.hozo` | `carrier`・`customer`・`marks`・`shop` の仕様 |
| `testdata/expected/check.txt` | `hozoc build --no-emit` の出力ゴールデン（`emit` ゴールデンはなし） |
