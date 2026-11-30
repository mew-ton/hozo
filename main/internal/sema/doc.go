// Package sema は名前の解決（main/docs/resolve.md）、型（main/docs/types.md）、IR への正規化（plugins/language/docs/ir.md「正規化」）を行う
// （main/docs/packages.md「`main/internal/sema`」）。
//
// 入口は [Analyze]。構文木（main/internal/syntax の ast.File）の列から ir.Program を作り、解決した参照の列（[Ref]）と
// 診断を返す。解決と型の誤りがあっても Program は作る: 作れなかった宣言は落とし、解決できなかった参照は IR から省く
// （main/docs/packages.md「`main/internal/sema`」）。
//
// # 手順
//
//  1. 名前空間の表を作る（table.go）。同じ FQN の名前空間を一つにし（NS_REQ2）、重複を RES_REQ6 / NS_REQ3 にする。
//  2. 宣言を IR に下ろす（decls.go、types.go）。scalar の継承、ユニオンの展開、`is X omit` は別の宣言の中身を要するので、
//     必要になったときに下ろす（lower）。循環はそこで検出する。状態の形（STATE_REQ1 / STATE_REQ3）、classify の対象
//     （型か状態か。CLS_REQ3）、効果の宛先（組み込みの効果か遷移か。STATE_REQ4、RES_REQ5）と Effect.writes もここ
//     （main/docs/check.md「状態の形」。どれも Signature を要しない）。
//  3. デコレータの適用を下ろす（decorators.go）。DEC_REQ1 / DEC_REQ7 / DEC_REQ11 / DEC_REQ12 / DEC_REQ13。op に付けた適用は、
//     そのデコレータの reads / effects の節が運ぶものを Op.carried に集める（main/docs/check.md「デコレータが運ぶ reads と
//     effects」。付く先は葉でも配線でもよく、運ばれたものの READS_REQ1 / STATE_REQ2 を出す）。
//  4. 配線の本体を下ろし、式の型を決める（wiring.go、compat.go）。WIRE_REQ* / MATCH_REQ* / TYPE_REQ*。match の三つの形
//     （値、基底の状態の組み込みの分類、状態の分類。MATCH_REQ7）を見分け、絞り込み（MATCH_REQ4 / MATCH_REQ6）は値の match にだけ掛ける。
//
// main/docs/check.md「計算」が埋める Op.Signature と Call.Bound は零値のまま残す。Signature を要する規則
// （REL_REQ2/3、DEC_REQ4/5/6/14、WIRE_REQ6/7、BIND_REQ*、DOC_REQ1 の @throws の所属、CFG_REQ*）は main/internal/check が行う。
// STATE_REQ2 は、op にデコレータが運ぶ効果の分をここで、デコレータの halts の効果の分を
// main/internal/check が出す。
package sema
