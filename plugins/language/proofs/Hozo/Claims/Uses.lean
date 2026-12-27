import Hozo.Model.Uses

/-! D-3 出力が使う型の置き場。見出しの番号は、issue #878 の命題の ID。 -/
namespace Hozo.Uses

/-- 数えた宣言のすべてに置き場があれば（`CFG_REQ15`）、配線の出力が名前を書くどの宣言にも、置き場がある -/
def Homed : Prop :=
  ∀ inside types uses (home : Nat → Prop), Counted inside types uses → (∀ n, uses n → home n) →
    ∀ T ∈ types, ∀ n, Writes inside T n → home n

end Hozo.Uses
