import Hozo.Claims.Disjoint

namespace Hozo.Disjoint

variable {S R V O : Type}

theorem Apart.symm {a b : Sig S R} (h : Apart a b) : Apart b a :=
  ⟨h.thr₂, h.thr₁, h.rd₂, h.rd₁, fun s r hb ha => h.row s r ha hb⟩

theorem untouched {a b : Arm S R V O} (hb : Honors b.sig b.act) (h : Apart a.sig b.sig)
    (σ : Store S R V) : Agree a.sig (b.act σ).2 σ := by
  intro s r hs
  apply hb.frame
  intro w
  cases hs with
  | inl hr => exact h.rd₂ s r w hr
  | inr hw => exact h.row s r hw w

theorem pure_store {a : Arm S R V O} (ha : Honors a.sig a.act) (h : ¬ Effectful a.sig)
    (σ : Store S R V) : (a.act σ).2 = σ := by
  funext s r
  exact ha.frame σ s r (fun w => h ⟨s, r, w⟩)

/-- 二つのアームは、どちらを先にしても、結果と状態が同じ -/
theorem swap {a b : Arm S R V O} (ha : Honors a.sig a.act) (hb : Honors b.sig b.act)
    (h : Apart a.sig b.sig) (hid : a.id ≠ b.id) (l : List (Arm S R V O)) (σ : Store S R V)
    (env : Nat → Option O) : run (a :: b :: l) σ env = run (b :: a :: l) σ env := by
  have la := ha.local_ _ _ (untouched hb h σ)
  have lb := hb.local_ _ _ (untouched ha h.symm σ)
  have st : (b.act (a.act σ).2).2 = (a.act (b.act σ).2).2 := by
    funext s r
    by_cases wa : a.sig.writes s r
    · rw [hb.frame _ s r (h.row s r wa), la.2 s r wa]
    · by_cases wb : b.sig.writes s r
      · rw [ha.frame _ s r wa, lb.2 s r wb]
      · rw [hb.frame _ s r wb, ha.frame _ s r wa, ha.frame _ s r wa, hb.frame _ s r wb]
  have pa : (b.act σ).1 = none → (a.act σ).2 = σ := fun e =>
    pure_store ha (h.thr₂ (Classical.byContradiction fun n => hb.total n σ e)) σ
  have pb : (a.act σ).1 = none → (b.act σ).2 = σ := fun e =>
    pure_store hb (h.thr₁ (Classical.byContradiction fun n => ha.total n σ e)) σ
  rcases ea : a.act σ with ⟨oa, σa⟩
  rcases eb : b.act σ with ⟨ob, σb⟩
  rcases eab : b.act σa with ⟨ob', σab⟩
  rcases eba : a.act σb with ⟨oa', σba⟩
  simp only [ea, eb, eab, eba] at la lb st pa pb
  obtain ⟨la, _⟩ := la
  obtain ⟨lb, _⟩ := lb
  subst la lb st
  cases oa' <;> cases ob' <;> simp_all [run]
  congr 1
  funext i
  by_cases i₁ : i = a.id <;> by_cases i₂ : i = b.id <;> simp_all

theorem orderFree : OrderFree := by
  intro S R V O l l' p hh hp
  induction p with
  | nil => intros; rfl
  | cons a _ ih =>
    intro σ env
    have := ih (fun x hx => hh x (List.mem_cons_of_mem _ hx)) (List.pairwise_cons.1 hp).2
    simp only [run]
    split <;> simp_all
  | swap a b l =>
    intro σ env
    have h := (List.pairwise_cons.1 hp).1 a (by simp)
    exact swap (hh b (by simp)) (hh a (by simp)) h.1 h.2 l σ env
  | trans p₁ _ ih₁ ih₂ =>
    intro σ env
    have sy : ∀ {a b : Arm S R V O}, (Apart a.sig b.sig ∧ a.id ≠ b.id) → (Apart b.sig a.sig ∧ b.id ≠ a.id) :=
      fun h => ⟨h.1.symm, h.2.symm⟩
    rw [ih₁ hh hp σ env]
    exact ih₂ (fun x hx => hh x (p₁.mem_iff.2 hx)) (p₁.pairwise hp sy) σ env

theorem checkSound : CheckSound := by
  intro S R _ ρ inj a b h
  simp only [check, Bool.and_eq_true, Bool.not_eq_true', List.all_eq_true, List.contains_eq_mem,
    decide_eq_false_iff_not, Bool.and_eq_false_iff, Bool.not_eq_false'] at h
  obtain ⟨⟨⟨⟨h1, h2⟩, h3⟩, h4⟩, h5⟩ := h
  refine ⟨?_, ?_, ?_, ?_, ?_⟩
  · rintro t ⟨s, r, x, hx, _⟩
    rcases h1 with h1 | h1
    · simp_all [ArmUse.sig]
    · simp_all
  · rintro t ⟨s, r, x, hx, _⟩
    rcases h2 with h2 | h2
    · simp_all [ArmUse.sig]
    · simp_all
  · rintro s r ⟨x, hx, _⟩; exact h3 _ hx
  · rintro s r ⟨x, hx, _⟩; exact h4 _ hx
  · rintro s r ⟨x, hx, ex⟩ ⟨y, hy, ey⟩
    have := inj x y (ex.trans ey.symm)
    subst this
    exact h5 _ hx hy

theorem put_honors (n : Nat) (u : ArmUse Unit) (x : Atom) (hx : ((), x) ∈ u.writes) :
    Honors (u.sig (fun _ => ())) (put n) :=
  ⟨fun _ _ _ h => absurd ⟨x, hx, rfl⟩ h, fun _ _ _ => ⟨rfl, fun _ _ _ => rfl⟩, fun _ _ => by simp [put]⟩

theorem aliasBreaks : AliasBreaks :=
  ⟨by decide, put_honors 1 ua ("a", []) (by simp [ua]), put_honors 2 ub ("b", []) (by simp [ub]),
   by simp [run, put]⟩

end Hozo.Disjoint
