// Package config は hozo.toml（main/spec/config.hozo）の読み込みとパス正規化を行う。
//
// ルートからの相対パスの正規化と「下にあるか」の判定はこのパッケージだけが持つ
// （out、plugin_dirs、glob、書き出すファイルのパス、.hozoc-outputs.json のパスはいずれも CleanRel を通す）。
//
// 設定に関わる診断（CFG_REQ*）を出すパッケージは必要な入力で分かれる:
//   - CFG_REQ3、CFG_REQ5、CFG_REQ10、CFG_REQ14、CFG_REQ17: main/internal/config（Load。hozo.toml のみ）
//   - CFG_REQ4: main/internal/check（Check。プログラムの名前空間が必要）
//   - CFG_REQ2: main/internal/check（CheckUnsupported。project から呼ぶ）
//   - CFG_REQ19: main/internal/check（CheckUninterpreted。project から呼ぶ）
//   - CFG_REQ15: main/internal/check（CheckHomes。project から呼ぶ）
//   - CFG_REQ7〜CFG_REQ9、CFG_REQ11〜CFG_REQ13、CFG_REQ16、CFG_REQ22〜CFG_REQ24: main/internal/project
//   - CFG_REQ1 と設定なし emit 時の CFG_REQ3: main/internal/app
//
// 設定なし（Project.NoConfig）のときは main/internal/project が CFG_REQ* をまとめて除く。
package config
