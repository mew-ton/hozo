// Package sema は名前の解決、型検査、IR（ir.Program）への正規化を行う。
//
// 入口は [Analyze] / [AnalyzeWith]。構文木の列から ir.Program、解決済み参照（[Ref]）、診断を返す。
// 誤りがあっても作れる宣言は残し、未解決の参照のみ IR から省く。
// Op.Signature と Call.Bound は零値のまま残し、署名計算に依存する検査は main/internal/check が担う。
package sema
