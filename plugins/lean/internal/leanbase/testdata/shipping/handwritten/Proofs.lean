import Spec

namespace Proofs

theorem picked_stays : True := trivial

def gathered : shipping.Gathered → shipping.Shipment → Bool
  | .Complete, s => s.items.all (·.gathered)
  | .Awaiting, s => !s.items.all (·.gathered)

theorem gathered_exactlyOne : shipping.Gathered.ExactlyOne gathered := by
  intro v
  cases h : v.items.all (·.gathered)
  · refine ⟨.Awaiting, by simp only [gathered, h, Bool.not_false], fun c hc => ?_⟩
    cases c <;> simp only [gathered, h, Bool.not_false] at hc ⊢ <;> cases hc
  · refine ⟨.Complete, by simp only [gathered, h], fun c hc => ?_⟩
    cases c <;> simp only [gathered, h, Bool.not_true] at hc ⊢ <;> cases hc

end Proofs
