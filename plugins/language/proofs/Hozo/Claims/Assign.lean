import Hozo.Model.Assign

/-! `val` への代入についての命題。見出しの番号は、issue #878 の命題の ID。 -/
namespace Hozo.Assign

/-! ## B-3 代入の済んだ `val` だけを読み、一度だけ入れる -/

/-- `undo` のとおりに動かすと、検査を通った本体は、入っていない `val` を読まず、入った `val` に、また入れない -/
def AssignedOnce (undo : Bool) : Prop :=
  ∀ s o r slots, Check (fun _ => False) (fun _ => .unset) s o → Run undo s (fun _ => .empty) r slots → r = .ok ∨ r = .thrown

/-- `catch` に入るとき、`try` の中で入れた値をなかったことにするなら（`language.contracts.Base.Failure`）、成り立つ -/
def UndoAssignedOnce : Prop := AssignedOnce true

/--
`try` の中で入れた値が残るなら、成り立たない。
`try { x = f(); g(); } catch (e) { x = h(); }` の `g` が失敗すると、`x` に二度入る
-/
def KeepBreaks : Prop := ¬ AssignedOnce false

/--
同じ穴が、値の違いとして見える形。`try { xs = f(); g(); } catch (e) { for (…) { xs collect h(); } }` は、検査を通るのに、
`g` が失敗すると、`f` の並びの後ろに集める
-/
def KeepMixes : Prop :=
  let s : Stmt := .tryc (.seq (.put 0) .call) (.each (fun _ => False) (· = 0) (.collect 0))
  (∃ o, Check (fun _ => False) (fun _ => .unset) s o) ∧ ∃ slots, Run false s (fun _ => .empty) .twice slots

end Hozo.Assign
