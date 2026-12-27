import Hozo.Model.Ambient

/-! A-5 `ambient` の型の値は、外へ出ない。見出しの番号は、issue #878 の命題の ID。 -/
namespace Hozo.Ambient

/--
宣言の中に `ambient` の型を書いていなければ（`TYPE_REQ24`）、`ambient` の型を書いていない位置（状態、例外の引数、フィールド、
`unknown`）に入る値は、中に `ambient` の型の値を持たない
-/
def Sealed : Prop :=
  ∀ parts : Decls, (∀ n, ∀ T ∈ parts n, ¬ T.Writes) → ∀ S T, ¬ T.Writes → Into parts S T → ¬ Carries parts S

end Hozo.Ambient
