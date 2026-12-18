// Package check は検査器（main/spec/check.hozo）。規則のエラーコードは、仕様の分類 hozo.diagnostics.Rule（main/spec/diagnostics/rule.hozo）の、要求のケースの名前で、
// 規則を実装する関数とテストはそのエラーコードを書く。hozoc と言語サーバーの両方がこのパッケージを呼び、結果は同じになる。
//
// 入口は三つ。
//
//   - Compute は main/spec/check.hozo「計算」を行い、Op.Signature（Sig(O, ns(O))）と Call.Bound を埋める。
//   - Check は計算の上で main/spec/check.hozo「診断」の規則（と main/spec/config.hozo「診断」のうちプログラムが要るもの）を検査する。
//     Check は計算を含むので、先に Compute を呼ばなくてよい。CFG_REQ2 はプラグインのマニフェストが要るので、
//     CheckUnsupported に、単位の in に合ったファイルと unsupported の一覧を渡して別に呼ぶ。
//   - Views は、単位と、その単位が出力する名前空間の組ごとの View（plugins/language/spec/ir-spec.hozo「その名前空間から見た IR」）を作る。
//
// 診断の位置は IR の Span（ファイルのパスと行・列）から作る。診断の Span はバイトのオフセットなので、
// Checker.Locate（FileSetLocator）で直す。Locate がなければ Span は nil で、File に IR のファイルのパスを置く。
//
// 規則ごとに一つの関数で、ファイルは節ごと: throws.go（REL_REQ*）、effects.go（STATE_REQ2 の halts の効果の分）、
// decorator.go（DEC_REQ*）、wiring.go（WIRE_REQ6、WIRE_REQ7）、bind.go（BIND_REQ*）、namespace.go（DOC_REQ1）、cfg.go（CFG_REQ*）。
// 計算の途中でしか分からない規則（REL_REQ3、DEC_REQ5、DEC_REQ14、WIRE_REQ7）は compute.go から呼ばれる。
package check
