import Hozo.Model.Assign

/-! `val` への代入についての命題。見出しの番号は、issue #878 の命題の ID。 -/
namespace Hozo.Assign

/-! ## B-3 代入の済んだ `val` だけを読み、一度だけ入れる -/

/-- 検査を通った本体は、入っていない `val` を読まず、入った `val` に、また入れない -/
def AssignedOnce : Prop :=
  ∀ s o r slots, Check (fun _ => False) (fun _ => .unset) s o → Run s (fun _ => .empty) r slots → r = .ok ∨ r = .thrown

end Hozo.Assign
