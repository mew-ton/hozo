import Hozo.Claims.Patch

namespace Hozo.Patch

variable {Char : Type}

private theorem agrees (source : List Char) :
    ∀ (patches : List (Patch Char)) (position : Nat), position ≤ source.length →
      (∀ p ∈ patches, p.In source ∧ position ≤ p.start) → patches.Pairwise Before →
      applyAll patches source = source.take position ++ copied source position patches
  | [], position, _, _, _ => by simp [applyAll, copied]
  | p :: rest, position, _, fits, apart => by
    obtain ⟨⟨ordered, inside⟩, late⟩ := fits p (by simp)
    obtain ⟨first, apart⟩ := List.pairwise_cons.mp apart
    have tail := agrees source rest p.stop inside
      (fun q mem => ⟨(fits q (by simp [mem])).1, (first q mem).1⟩) apart
    have front : source.take p.start =
        source.take position ++ (source.take p.start).drop position := by
      have := List.take_append_drop position (source.take p.start)
      rwa [List.take_take, Nat.min_eq_left late, eq_comm] at this
    have length : (source.take p.stop).length = p.stop := by simp [inside]
    show p.apply (applyAll rest source) = _
    rw [tail, Patch.apply, List.take_append_of_le_length (by omega), List.take_take,
      Nat.min_eq_left ordered, List.drop_append_of_le_length (by omega),
      List.drop_of_length_le (by omega), copied]
    conv => lhs; rw [front]
    simp

theorem kept : Kept := by
  intro Char source patches fits apart
  simpa using agrees source patches 0 (by omega) (fun p mem => ⟨fits p mem, by omega⟩) apart

theorem anyOrder : AnyOrder := by
  intro Char source p q ⟨pOrdered, pInside⟩ ⟨qOrdered, qInside⟩ ⟨before, proper⟩
  have stays : p.after q = p := by simp [Patch.after]; omega
  rw [stays]
  apply List.ext_getElem?
  intro i
  simp only [Patch.after, if_pos before, Patch.apply, List.getElem?_append, List.getElem?_take,
    List.getElem?_drop, List.length_append, List.length_take, List.length_drop]
  grind

end Hozo.Patch
