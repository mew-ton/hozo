import Hozo.Model.Match

/-! A-6 `match` と `??` の型。見出しの番号は、issue #878 の命題の ID。 -/
namespace Hozo.Match
open Hozo.Types

/-- `match` の型に、どのアームの本体の値も入る（手順 1〜7） -/
def MatchSound : Prop :=
  ∀ base recv bs T, (∀ b ∈ bs, b.Widens) → MatchTy base recv bs T → ∀ b ∈ bs, b.Into base T

/-- `a ?? b` の型に、値のある `a` の値も、`b` の値も入る -/
def CoalesceSound : Prop :=
  ∀ base T b R, CoalesceTy base T b R → Assign base true T R ∧ b.Into base R

end Hozo.Match
