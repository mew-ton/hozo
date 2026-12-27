import Hozo.Claims.Normal

namespace Hozo.Normal

theorem optional_has (T : Ty) (v : Val) : T.optional.Has v ↔ v = .none ∨ T.Has v := by
  cases T with
  | opt T => simp only [Ty.optional, Ty.Has]; exact ⟨.inr, fun h => h.elim .inl id⟩
  | _ => exact Iff.rfl

theorem sameValues : SameValues := by
  intro T
  induction T with
  | core => intro v; cases v <;> exact Iff.rfl
  | opt T ih =>
    intro v
    simp only [Written.lower, Written.Has]
    exact (optional_has _ v).trans (or_congr Iff.rfl (ih v))
  | arr T ih =>
    intro v
    cases v <;> simp only [Written.lower, Written.Has, Ty.Has]
    exact forall_congr' fun i => ih _
  | single T ih => exact ih

theorem optional_write (T : Ty) (settled : T.write.lower = T) :
    T.optional.write.lower = T.optional := by
  cases T with
  | opt T => exact settled
  | _ => simp only [Ty.optional, Ty.write, Written.lower] at settled ⊢ <;> rw [settled]

theorem settled : Settled := by
  intro T
  induction T with
  | core => rfl
  | opt T ih => exact optional_write _ ih
  | arr T ih => exact congrArg Ty.arr ih
  | single T ih => exact ih

theorem sameArm : SameArm := by
  intro cases arms rest k mem
  simp only [pick, spread, List.find?_append]
  cases found : arms.find? fun arm => arm.1.contains k with
  | some => rfl
  | none =>
    have free : (arms.any fun arm => arm.1.contains k) = false := by
      rw [List.any_eq_false]
      exact List.find?_eq_none.mp found
    have here : (cases.filter fun k => !arms.any fun arm => arm.1.contains k).contains k = true := by
      rw [List.contains_iff_mem, List.mem_filter]
      exact ⟨mem, by rw [free]; rfl⟩
    simp only [Option.none_or, List.find?_cons, here]

end Hozo.Normal
