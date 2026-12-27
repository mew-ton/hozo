import Hozo.Model.Missing

/-! D-2 代わりと、連鎖する診断。見出しの番号は、issue #878 の命題の ID。 -/
namespace Hozo.Missing

/-- 見つからない名前を直すと消える診断は、直す前にも出ない -/
def NoCascade : Prop :=
  ∀ T T' v, Fixed T T' → Clean T' v → Clean T v

/-- 代わりに届かない型の診断は、代わりのある仕様でも、変わらない -/
def Local : Prop :=
  ∀ T T' v, ¬ T.Unsure → Fixed T T' → (Clean T v ↔ Clean T' v)

end Hozo.Missing
