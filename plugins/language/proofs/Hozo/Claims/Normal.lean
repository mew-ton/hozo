import Hozo.Model.Normal

/-! D-1 IR への正規化。見出しの番号は、issue #878 の命題の ID。 -/
namespace Hozo.Normal

/-- 型を正規化しても、その型の値は変わらない -/
def SameValues : Prop :=
  ∀ (T : Written) v, T.lower.Has v ↔ T.Has v

/-- 正規化した型を書いて、もう一度正規化しても、同じ型になる -/
def Settled : Prop :=
  ∀ T : Written, T.lower.write.lower = T.lower

/-- `else` を残りのケースに直しても、どのケースも、同じアームが受ける -/
def SameArm : Prop :=
  ∀ cases arms rest, ∀ k ∈ cases, pick (spread cases arms rest) none k = pick arms (some rest) k

end Hozo.Normal
