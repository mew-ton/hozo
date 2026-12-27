import Hozo.Claims.Ambient

namespace Hozo.Ambient

theorem writes_of_carries {parts : Decls} (clean : ∀ n, ∀ T ∈ parts n, ¬ T.Writes) {T} (h : Carries parts T) : T.Writes := by
  induction h with
  | ambient => trivial
  | decl m _ ih => exact absurd ih (clean _ _ m)
  | opt _ ih | arr _ ih | narrowed _ ih => exact ih

theorem writes_of_into {parts : Decls} (clean : ∀ n, ∀ T ∈ parts n, ¬ T.Writes) {S T} (h : Into parts S T) : S.Writes → T.Writes := by
  induction h with
  | same => exact id
  | some _ ih | opt _ ih | arr _ ih | widen _ ih => exact ih
  | arm m _ ih => exact fun w => absurd (ih w) (clean _ _ m)
  | unknown _ n => exact fun w => absurd w n

theorem «sealed» : Sealed := fun _ clean _ _ n h c => n (writes_of_into clean h (writes_of_carries clean c))

end Hozo.Ambient
