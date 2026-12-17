// Package project は一度の解析のすべて。CLI（main/internal/app）と
// 言語サーバー（main/internal/lsp）の共通の入口で、main/spec/cli.hozo の check の手順の 1〜4 をこの順に行う:
//
//  1. hozo.toml を読む（main/spec/config.hozo「置き場と探し方」）。なければ既定の設定で動き（Project.NoConfig）、
//     CFG_REQ* の診断を除く（言語サーバーの「設定なしで動く」のため。CLI 側で CFG_REQ3 にするのは main/internal/app）。
//     入っているプラグインのマニフェストを探して読み、各単位の transpilers の名前をトランスパイラに解決する
//     （plugins/language/spec/plugin-protocol.hozo「探索」、main/spec/config.hozo「単位」。CFG_REQ7〜CFG_REQ9、MAN_REQ*）。
//  2. プラグインの語彙、[hozo].sources のファイル（main/spec/vocab.hozo「読み込み」）を読み、解析する。
//     sources はルートからの glob で、各単位の out の下と plugin_dirs の下は常に除く（main/spec/config.hozo「形」）。
//     読んだファイルに各単位の in を照らす（main/spec/config.hozo「in」。CFG_REQ11）。
//  3. 解決・正規化（main/internal/sema）と検査（main/internal/check）。CFG_REQ2 はマニフェストが要るのでここで出す。
//  4. 1〜3 に error がなければ、プラグインに頼む。はじめに、仕様が使っている語彙のプラグイン（Project.Readers）ごとに一回、
//     direction "read" を送り、その診断を足す。それに error がなければ、使うプラグインごとに一回、direction "emit" を送り
//     （一つの要求に、そのプラグインが受け持つ出力を並べる）、返った答えを残して（Project.Answers）、その診断（errors と warnings）を足す。
//
// 診断はすべて集めて main/spec/diagnostics.hozo「順序」に並べ替える。ファイルのパスはルートからの相対パス
// （plugins/language/spec/ir-spec.hozo「Program」の Span.file と同じ形）で、hozo.toml やマニフェストの位置のない診断の File も同じ形にする。
package project
