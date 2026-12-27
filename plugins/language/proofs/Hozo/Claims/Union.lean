import Hozo.Model.Union

/-! A-7 union の JSON を読むと、書いたアームに戻る。見出しの番号は、issue #878 の命題の ID。 -/
namespace Hozo.Union

/-- JSON から読める union の値を書くと、読む側の候補は、書いたアームだけ -/
def RoundTrip : Prop :=
  ∀ {L : Type} (arms : List (Arm L)) tag, Readable arms tag →
    ∀ i a j, arms[i]? = some a → Writes a j → ∀ n, Matches arms tag n j ↔ n = i

end Hozo.Union
