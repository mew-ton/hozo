import Hozo.Model.Bind

/-! D-4 `bind` と必須の入力。見出しの番号は、issue #878 の命題の ID。 -/
namespace Hozo.Bind

/-- `BIND_REQ4` を通った呼び出しでは、配線が渡す値に、必須の値が、すべて入っている -/
def Supplied : Prop :=
  ∀ T a, Passes T a → (build T a).Complete

end Hozo.Bind
