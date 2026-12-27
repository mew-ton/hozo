import Hozo.Claims.Bind

namespace Hozo.Bind

/-- 中を `bind` が埋めるなら、書かないことと、空のレコードを書くことは、同じ値になる -/
theorem complete_absent : ∀ T : Ty, T.HasBound →
    (build T (.record fun _ => .absent)).Complete → (build T .absent).Complete
  | .bound, _, _ => trivial
  | .opt T, h, c => by
    simp only [build] at c ⊢
    split
    · exact complete_absent T h c
    · trivial
  | .model n fs, h, c => by
    simp only [build] at c ⊢
    split
    · exact c
    · next n => exact (n h).elim

theorem supplied : Supplied := by
  intro T
  induction T with
  | bound => intro a _; cases a <;> trivial
  | plain => intro a p; cases a <;> first | exact p | trivial
  | opt T ih =>
    intro a p
    cases a with
    | absent =>
      simp only [build]
      split
      · next h => exact complete_absent T h (ih _ (p h))
      · trivial
    | none => trivial
    | value => exact ih _ p
    | record => exact ih _ p
  | model n fs ih =>
    intro a p
    cases a with
    | absent => exact p.elim
    | none => trivial
    | value => trivial
    | record as => exact fun i => ih i _ (p i)

end Hozo.Bind
