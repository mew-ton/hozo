import Hozo.Claims.Missing

namespace Hozo.Missing

/-- 直した型に、代わりはない -/
theorem settled {T T' : Ty} (fixed : Fixed T T') : ¬ T'.Unsure := by
  induction fixed with
  | missing sure => exact sure
  | core => exact id
  | opt _ ih => exact ih
  | arr _ ih => exact ih
  | model _ _ _ sure => exact fun u => u.elim id fun ⟨f, h, u⟩ => sure f h u
  | union _ ih => exact fun ⟨i, u⟩ => ih i u

theorem same {T T' : Ty} (fixed : Fixed T T') : ¬ T.Unsure → ∀ v, Clean T v ↔ Clean T' v := by
  induction fixed with
  | missing => exact fun sure => absurd trivial sure
  | core => exact fun _ _ => Iff.rfl
  | opt _ ih => intro sure v; cases v <;> simp only [Clean] <;> exact ih sure _
  | arr _ ih =>
    intro sure v
    cases v <;> simp only [Clean]
    exact forall_congr' fun i => ih sure _
  | model wider kept _ _ ih =>
    intro sure v
    have closed := fun h => sure (Or.inl h)
    cases v <;> simp only [Clean]
    refine forall_congr' fun f => imp_congr_right fun _ => ⟨?_, ?_⟩
    · rintro (⟨h, c⟩ | ⟨_, h⟩)
      · exact .inl ⟨wider f h, (ih f h (fun u => sure (.inr ⟨f, h, u⟩)) _).mp c⟩
      · exact absurd h closed
    · rintro (⟨h, c⟩ | ⟨_, h⟩)
      · have h := kept closed f h
        exact .inl ⟨h, (ih f h (fun u => sure (.inr ⟨f, h, u⟩)) _).mpr c⟩
      · exact h.elim
  | union fixes ih =>
    intro sure v
    have sure := fun i u => sure ⟨i, u⟩
    simp only [Clean]
    refine exists_congr fun i => and_congr (ih i (sure i) v) (or_congr ?_ ?_)
    · exact ⟨fun ⟨j, u⟩ => (sure j u).elim, fun ⟨j, u⟩ => (settled (fixes j) u).elim⟩
    · exact forall_congr' fun j => imp_congr_left (ih j (sure j) v)

theorem noCascade : NoCascade := by
  intro T T' v fixed
  induction fixed generalizing v with
  | missing => exact fun _ => trivial
  | core => exact id
  | opt _ ih => cases v <;> simp only [Clean] <;> first | exact id | exact ih _
  | arr _ ih => cases v <;> simp only [Clean] <;> first | exact id | exact fun c i => ih _ (c i)
  | @model _ has _ _ _ _ kept _ _ ih =>
    cases v <;> simp only [Clean] <;> try exact id
    intro c f given
    rcases c f given with ⟨h, c⟩ | ⟨_, h⟩
    · by_cases known : has f
      · exact .inl ⟨known, ih f known _ c⟩
      · exact .inr ⟨known, Classical.byContradiction fun closed => known (kept closed f h)⟩
    · exact h.elim
  | @union _ arms _ fixes ih =>
    simp only [Clean]
    intro ⟨i, c, one⟩
    by_cases unsure : ∃ j, (arms j).Unsure
    · exact ⟨i, ih i v c, .inl unsure⟩
    · refine ⟨i, ih i v c, .inr fun j d => ?_⟩
      have only := one.resolve_left fun ⟨j, u⟩ => settled (fixes j) u
      exact only j ((same (fixes j) (fun u => unsure ⟨j, u⟩) v).mp d)

theorem local_ : Local := fun _ _ v sure fixed => same fixed sure v

end Hozo.Missing
