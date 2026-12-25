import Hozo.Claims.Wiring

namespace Hozo.Wiring

theorem loop_error {α β ε σ : Type} {step : α → σ → Except ε β × σ} {e : ε} :
    ∀ l s, (loop step l s).1 = .error e → ∃ a s, (step a s).1 = .error e
  | [], s, h => by simp [loop] at h
  | a :: l, s, h => by
    rcases q : step a s with ⟨r, s'⟩
    cases r with
    | error e' => exact ⟨a, s, by simp_all [loop]⟩
    | ok b =>
      rcases q' : loop step l s' with ⟨r', s''⟩
      cases r' with
      | error e' => exact loop_error l s' (by simp_all [loop])
      | ok bs => simp [loop, q, q'] at h

/-- 回の前後で保たれる関係は、`for` の前後でも保たれる -/
theorem loop_inv {α β ε σ : Type} {step : α → σ → Except ε β × σ} (I : σ → σ → Prop)
    (rf : ∀ s, I s s) (tr : ∀ {a b c}, I a b → I b c → I a c) (hs : ∀ a s, I s (step a s).2) :
    ∀ l s, I s (loop step l s).2
  | [], s => rf s
  | a :: l, s => by
    have h1 := hs a s
    rcases q : step a s with ⟨r, s'⟩
    rw [q] at h1
    cases r with
    | error e => simpa [loop, q] using h1
    | ok b =>
      have h2 := loop_inv I rf tr hs l s'
      rcases q' : loop step l s' with ⟨r', s''⟩
      rw [q'] at h2
      cases r' <;> simpa [loop, q, q'] using tr h1 h2

theorem throwsSound : ThrowsSound := by
  intro D hD s
  induction s with
  | skip => intro ρ σ e v h; simp [eval] at h
  | seq a b iha ihb =>
    intro ρ σ e v h
    rcases q : eval a ρ σ with ⟨r, σ'⟩
    cases r with
    | error x => exact .inl (iha ρ σ e v (by simp_all [eval]))
    | ok ρ' => exact .inr (ihb ρ' σ' e v (by simp_all [eval]))
  | leaf x l args =>
    intro ρ σ e v h
    cases q : D.leaf l (args.map ρ) with
    | error x => exact hD.leaf l (args.map ρ) e v (by simp_all [eval])
    | ok w => simp [eval, q] at h
  | read x r => intro ρ σ e v h; simp [eval] at h
  | eff f args =>
    intro ρ σ e v h
    cases q : D.eff f (args.map ρ) (σ (D.writes f)) with
    | error x => exact hD.eff f (args.map ρ) (σ (D.writes f)) e v (by simp_all [eval])
    | ok w => simp [eval, q] at h
  | throw e' x => intro ρ σ e v h; simp_all [eval, Throws]
  | branch c x arms ih => intro ρ σ e v h; exact ⟨_, ih _ ρ σ e v h⟩
  | each x xs y ys body ih =>
    intro ρ σ e v h
    simp only [eval] at h
    split at h
    · rename_i q
      obtain ⟨a, s, hs⟩ := loop_error (e := (e, v)) _ _ (by rw [q]; injection h with h; exact congrArg _ h)
      refine ih (ρ.set x a) s e v ?_
      rcases q' : eval body (ρ.set x a) s with ⟨r, σ'⟩
      rw [q'] at hs
      cases r with
      | error e' => simpa [pick, Except.map] using hs
      | ok ρ' => simp [pick, Except.map] at hs
    · cases h
  | tryc body x handler ihb ihh =>
    intro ρ σ e v h
    rcases q : eval body ρ σ with ⟨r, σ'⟩
    cases r with
    | ok ρ' => simp [eval, q] at h
    | error p =>
      obtain ⟨e', v'⟩ := p
      exact ⟨e', ihb ρ σ e' v' (by rw [q]), ihh e' _ σ' e v (by simpa [eval, q] using h)⟩
  | invoke x n args body ret ih =>
    intro ρ σ e v h
    simp only [eval] at h
    split at h
    · rename_i q
      exact ih _ σ e v (by rw [q]; exact h)
    · simp at h

/-- 効果の一つずつが保つ関係は、文の前後でも保たれる -/
theorem eval_inv {D : Decls} (I : Store D → Store D → Prop) (rf : ∀ s, I s s)
    (tr : ∀ {a b c}, I a b → I b c → I a c) :
    ∀ (s : Stmt D), (∀ f, Uses s f → ∀ args σ rows, D.eff f args (σ (D.writes f)) = .ok rows →
      I σ (σ.set (D.writes f) rows)) → ∀ ρ σ, I σ (eval s ρ σ).2 := by
  intro s
  induction s with
  | skip | read | throw => intros; exact rf _
  | leaf x l args => intro _ ρ σ; simp only [eval]; split <;> exact rf _
  | eff f args =>
    intro h ρ σ
    simp only [eval]
    split
    · exact rf _
    · rename_i q; exact h f rfl _ σ _ q
  | seq a b iha ihb =>
    intro h ρ σ
    have h1 := iha (fun f u => h f (.inl u)) ρ σ
    simp only [eval]
    split
    · rename_i q; simpa [q] using h1
    · rename_i q; rw [q] at h1; exact tr h1 (ihb (fun f u => h f (.inr u)) _ _)
  | branch c x arms ih => intro h ρ σ; exact ih _ (fun f u => h f ⟨_, u⟩) ρ σ
  | each x xs y ys body ih =>
    intro h ρ σ
    have := loop_inv (step := fun v σ => pick y (eval body (ρ.set x v) σ)) I rf tr
      (fun a s => ih h (ρ.set x a) s) (D.elems (ρ xs)) σ
    simp only [eval]
    split <;> (rename_i q; rw [q] at this; exact this)
  | tryc body x handler ihb ihh =>
    intro h ρ σ
    have h1 := ihb (fun f u => h f (.inl u)) ρ σ
    simp only [eval]
    split
    · rename_i q; simpa [q] using h1
    · rename_i q; rw [q] at h1; exact tr h1 (ihh _ (fun f u => h f (.inr ⟨_, u⟩)) _ _)
  | invoke x n args body ret ih =>
    intro h ρ σ
    have h1 := ih h (fun i => (args.map ρ).getD i D.unit) σ
    simp only [eval]
    split <;> (rename_i q; rw [q] at h1; exact h1)

theorem uses_owner {D : Decls} {N : D.Ns} : ∀ (s : Stmt D) (n : D.Ns), OwnOnly n s → n ≠ N → ¬ Enters N s →
    ∀ f, Uses s f → D.owner (D.writes f) ≠ N := by
  intro s
  induction s with
  | skip | read | throw | leaf => intro _ _ _ _ _ u; exact u.elim
  | eff f args => intro n o hn _ g u; cases u; exact fun e => hn (o.symm.trans e)
  | seq a b iha ihb =>
    intro n o hn he f u
    exact u.elim (iha n o.1 hn (fun x => he (.inl x)) f) (ihb n o.2 hn (fun x => he (.inr x)) f)
  | branch c x arms ih => intro n o hn he f ⟨k, u⟩; exact ih k n (o k) hn (fun x => he ⟨k, x⟩) f u
  | each x xs y ys body ih => intro n o hn he f u; exact ih n o hn he f u
  | tryc body x handler ihb ihh =>
    intro n o hn he f u
    exact u.elim (ihb n o.1 hn (fun x => he (.inl x)) f)
      (fun ⟨e, u⟩ => ihh e n (o.2 e) hn (fun x => he (.inr ⟨e, x⟩)) f u)
  | invoke x m args body ret ih => intro n o _ he f u; exact ih m o (fun e => he (.inl e)) (fun x => he (.inr x)) f u

theorem onlyOwnerWrites : OnlyOwnerWrites := by
  intro D N n s o hn he ρ σ t ht
  exact eval_inv (fun a b => b t = a t) (fun _ => rfl) (fun h1 h2 => h2.trans h1) s
    (fun f u args σ rows _ => by
      have : t ≠ D.writes f := fun e => uses_owner s n o hn he f u (e ▸ ht)
      simp [Store.set, this]) ρ σ

theorem onlyDeclaredMoves : OnlyDeclaredMoves := by
  intro D K kind moves hm s ρ σ t r
  have trans : ∀ {R : K → K → Prop} {a b c}, Path R a b → Path R b c → Path R a c := by
    intro R a b c h1 h2
    induction h2 with
    | refl => exact h1
    | step _ h ih => exact .step ih h
  refine eval_inv (fun a b => Path (fun x y => ∃ f, Uses s f ∧ D.writes f = t ∧ moves f x y) (kind (a t r)) (kind (b t r)))
    (fun _ => .refl _) trans s ?_ ρ σ
  intro f u args σ rows q
  by_cases h : t = D.writes f
  · subst h
    simp only [Store.set, if_true]
    cases hm f args _ rows q r with
    | inl e => rw [e]; exact .refl _
    | inr m => exact .step (.refl _) ⟨f, u, rfl, m⟩
  · simp only [Store.set, h, if_false]; exact .refl _

/-- 回の結果が、関係のある状態どうしで同じなら、`for` の結果も同じ -/
theorem loop_sim {α β ε σ : Type} {step : α → σ → Except ε β × σ} (I : σ → σ → Prop)
    (hs : ∀ a s t, I s t → (step a s).1 = (step a t).1 ∧ I (step a s).2 (step a t).2) :
    ∀ l s t, I s t → (loop step l s).1 = (loop step l t).1 ∧ I (loop step l s).2 (loop step l t).2
  | [], s, t, h => ⟨rfl, h⟩
  | a :: l, s, t, h => by
    have h1 := hs a s t h
    rcases q : step a s with ⟨r, s'⟩
    rcases p : step a t with ⟨r', t'⟩
    rw [q, p] at h1
    obtain ⟨e, h1⟩ := h1
    simp only at e h1
    subst e
    cases r with
    | error e => simpa [loop, q, p] using h1
    | ok b =>
      have h2 := loop_sim I hs l s' t' h1
      rcases q' : loop step l s' with ⟨r, s''⟩
      rcases p' : loop step l t' with ⟨r', t''⟩
      rw [q', p'] at h2
      obtain ⟨e, h2⟩ := h2
      simp only at e h2
      subst e
      cases r <;> simpa [loop, q, p, q', p'] using h2

theorem onlyOwnerReads : OnlyOwnerReads := by
  intro D N n s
  induction s generalizing n with
  | skip | throw => intro _ _ _ ρ σ τ h; exact ⟨rfl, h⟩
  | leaf x l args => intro _ _ _ ρ σ τ h; simp only [eval]; split <;> exact ⟨rfl, h⟩
  | read x r =>
    intro o hn _ ρ σ τ h
    have : σ (D.reads r) = τ (D.reads r) := h _ (fun e => hn (o.symm.trans e))
    simp only [eval, this]; exact ⟨trivial, h⟩
  | eff f args =>
    intro o hn _ ρ σ τ h
    have : σ (D.writes f) = τ (D.writes f) := h _ (fun e => hn (o.symm.trans e))
    simp only [eval, this]
    split
    · exact ⟨rfl, h⟩
    · refine ⟨rfl, fun t ht => ?_⟩
      simp only [Store.set]; split
      · rfl
      · exact h t ht
  | seq a b iha ihb =>
    intro o hn he ρ σ τ h
    have h1 := iha n o.1 hn (fun x => he (.inl x)) ρ σ τ h
    rcases q : eval a ρ σ with ⟨r, σ'⟩
    rcases p : eval a ρ τ with ⟨r', τ'⟩
    rw [q, p] at h1
    obtain ⟨e, h1⟩ := h1
    simp only at e h1
    subst e
    cases r with
    | error e => simpa [eval, q, p] using h1
    | ok ρ' => simpa [eval, q, p] using ihb n o.2 hn (fun x => he (.inr x)) ρ' σ' τ' h1
  | branch c x arms ih => intro o hn he ρ σ τ h; exact ih _ n (o _) hn (fun x => he ⟨_, x⟩) ρ σ τ h
  | each x xs y ys body ih =>
    intro o hn he ρ σ τ h
    have := loop_sim (step := fun v σ => pick y (eval body (ρ.set x v) σ)) (fun a b => ∀ t, D.owner t ≠ N → a t = b t)
      (fun a s t h => by
        have h1 := ih n o hn he (ρ.set x a) s t h
        exact ⟨by simp only [pick, h1.1], h1.2⟩) (D.elems (ρ xs)) σ τ h
    simp only [eval]
    generalize loop _ (D.elems (ρ xs)) σ = a at this ⊢
    generalize loop _ (D.elems (ρ xs)) τ = b at this ⊢
    obtain ⟨a, σ'⟩ := a
    obtain ⟨b, τ'⟩ := b
    obtain ⟨e, this⟩ := this
    simp only at e this
    subst e
    cases a <;> exact ⟨rfl, this⟩
  | tryc body x handler ihb ihh =>
    intro o hn he ρ σ τ h
    have h1 := ihb n o.1 hn (fun x => he (.inl x)) ρ σ τ h
    rcases q : eval body ρ σ with ⟨r, σ'⟩
    rcases p : eval body ρ τ with ⟨r', τ'⟩
    rw [q, p] at h1
    obtain ⟨e, h1⟩ := h1
    simp only at e h1
    subst e
    cases r with
    | ok ρ' => simpa [eval, q, p] using h1
    | error e => simpa [eval, q, p] using ihh e.1 n (o.2 _) hn (fun x => he (.inr ⟨_, x⟩)) _ σ' τ' h1
  | invoke x m args body ret ih =>
    intro o _ he ρ σ τ h
    have h1 := ih m o (fun e => he (.inl e)) (fun x => he (.inr x)) (fun i => (args.map ρ).getD i D.unit) σ τ h
    simp only [eval]
    rcases q : eval body (fun i => (args.map ρ).getD i D.unit) σ with ⟨r, σ'⟩
    rcases p : eval body (fun i => (args.map ρ).getD i D.unit) τ with ⟨r', τ'⟩
    rw [q, p] at h1
    obtain ⟨e, h1⟩ := h1
    simp only at e h1
    subst e
    cases r <;> exact ⟨rfl, h1⟩

theorem staleValueBreaks : StaleValueBreaks :=
  ⟨.draft, .cancelled, rfl, by simp [placeByValue], by simp [declaredPlace]⟩

end Hozo.Wiring
