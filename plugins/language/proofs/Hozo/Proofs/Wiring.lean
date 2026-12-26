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

theorem readsSound : ReadsSound := by
  intro D s P
  induction s with
  | skip | throw => intro _ _ ρ σ τ h; exact ⟨rfl, h⟩
  | leaf x l args => intro _ _ ρ σ τ h; simp only [eval]; split <;> exact ⟨rfl, h⟩
  | read x r =>
    intro hr _ ρ σ τ h
    have : σ (D.reads r) = τ (D.reads r) := h _ (hr _ rfl)
    simp only [eval, this]; exact ⟨trivial, h⟩
  | eff f args =>
    intro _ hw ρ σ τ h
    have : σ (D.writes f) = τ (D.writes f) := h _ (hw f rfl)
    simp only [eval, this]
    split
    · exact ⟨rfl, h⟩
    · refine ⟨rfl, fun t ht => ?_⟩
      simp only [Store.set]; split
      · rfl
      · exact h t ht
  | seq a b iha ihb =>
    intro hr hw ρ σ τ h
    have h1 := iha (fun t q => hr t (.inl q)) (fun f u => hw f (.inl u)) ρ σ τ h
    rcases q : eval a ρ σ with ⟨r, σ'⟩
    rcases p : eval a ρ τ with ⟨r', τ'⟩
    rw [q, p] at h1
    obtain ⟨e, h1⟩ := h1
    simp only at e h1
    subst e
    cases r with
    | error e => simpa [eval, q, p] using h1
    | ok ρ' => simpa [eval, q, p] using ihb (fun t q => hr t (.inr q)) (fun f u => hw f (.inr u)) ρ' σ' τ' h1
  | branch c x arms ih => intro hr hw ρ σ τ h; exact ih _ (fun t q => hr t ⟨_, q⟩) (fun f u => hw f ⟨_, u⟩) ρ σ τ h
  | each x xs y ys body ih =>
    intro hr hw ρ σ τ h
    have := loop_sim (step := fun v σ => pick y (eval body (ρ.set x v) σ)) (fun a b => ∀ t, P t → a t = b t)
      (fun a s t h => by
        have h1 := ih hr hw (ρ.set x a) s t h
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
    intro hr hw ρ σ τ h
    have h1 := ihb (fun t q => hr t (.inl q)) (fun f u => hw f (.inl u)) ρ σ τ h
    rcases q : eval body ρ σ with ⟨r, σ'⟩
    rcases p : eval body ρ τ with ⟨r', τ'⟩
    rw [q, p] at h1
    obtain ⟨e, h1⟩ := h1
    simp only at e h1
    subst e
    cases r with
    | ok ρ' => simpa [eval, q, p] using h1
    | error e => simpa [eval, q, p] using ihh e.1 (fun t q => hr t (.inr ⟨_, q⟩)) (fun f u => hw f (.inr ⟨_, u⟩)) _ σ' τ' h1
  | invoke x m args body ret ih =>
    intro hr hw ρ σ τ h
    have h1 := ih hr hw (fun i => (args.map ρ).getD i D.unit) σ τ h
    simp only [eval]
    rcases q : eval body (fun i => (args.map ρ).getD i D.unit) σ with ⟨r, σ'⟩
    rcases p : eval body (fun i => (args.map ρ).getD i D.unit) τ with ⟨r', τ'⟩
    rw [q, p] at h1
    obtain ⟨e, h1⟩ := h1
    simp only at e h1
    subst e
    cases r <;> exact ⟨rfl, h1⟩

theorem reads_owner {D : Decls} {N : D.Ns} : ∀ (s : Stmt D) (n : D.Ns), OwnOnly n s → n ≠ N → ¬ Enters N s →
    ∀ t, Reads s t → D.owner t ≠ N := by
  intro s
  induction s with
  | skip | eff | throw | leaf => intro _ _ _ _ _ u; exact u.elim
  | read x r => intro n o hn _ g u; cases u; exact fun e => hn (o.symm.trans e)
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

theorem onlyOwnerReads : OnlyOwnerReads := fun D N n s o hn he =>
  readsSound D s (fun t => D.owner t ≠ N) (reads_owner s n o hn he) (uses_owner s n o hn he)

theorem writesSound : WritesSound := by
  intro D s ρ σ t h
  exact eval_inv (fun a b => b t = a t) (fun _ => rfl) (fun h1 h2 => h2.trans h1) s
    (fun f u args σ rows _ => by simp [Store.set, Ne.symm (h f u)]) ρ σ

theorem pureSound : PureSound := fun D s hr hu ρ σ τ =>
  ⟨funext fun t => writesSound D s ρ σ t fun f u => (hu f u).elim,
   (readsSound D s (fun _ => False) hr (fun f u => (hu f u).elim) ρ σ τ (fun _ h => h.elim)).1⟩

theorem neverStops : NeverStops := by
  intro D l h x args next ρ σ
  obtain ⟨p, q⟩ := h (args.map ρ)
  exact ⟨p, by simp only [eval, q]⟩

/-! ## 起きた効果 -/

theorem loopEffects_mem {α β ε σ ω : Type} {step : α → σ → Except ε β × σ} {one : α → σ → List ω} {f : ω} :
    ∀ l s, f ∈ loopEffects step one l s → ∃ a s, f ∈ one a s
  | [], _, h => by cases h
  | a :: l, s, h => by
    simp only [loopEffects, List.mem_append] at h
    cases h with
    | inl h => exact ⟨a, s, h⟩
    | inr h =>
      split at h
      · cases h
      · exact loopEffects_mem l _ h

theorem effectsSound : EffectsSound := by
  intro D s
  induction s with
  | skip | leaf | read | throw => intro _ _ _ h; cases h
  | eff f args =>
    intro ρ σ g h
    simp only [effects] at h
    split at h
    · cases h
    · exact (List.mem_singleton.1 h).symm
  | seq a b iha ihb =>
    intro ρ σ f h
    simp only [effects, List.mem_append] at h
    cases h with
    | inl h => exact .inl (iha _ _ _ h)
    | inr h =>
      split at h
      · cases h
      · exact .inr (ihb _ _ _ h)
  | branch c x arms ih => intro ρ σ f h; exact ⟨_, ih _ _ _ _ h⟩
  | each x xs y ys body ih => intro ρ σ f h; obtain ⟨_, _, h⟩ := loopEffects_mem _ _ h; exact ih _ _ _ h
  | tryc body x handler ihb ihh =>
    intro ρ σ f h
    simp only [effects, List.mem_append] at h
    cases h with
    | inl h => exact .inl (ihb _ _ _ h)
    | inr h =>
      split at h
      · cases h
      · exact .inr ⟨_, ihh _ _ _ _ h⟩
  | invoke x n args body ret ih => intro ρ σ f h; exact ih _ _ _ h

theorem preventsSound : PreventsSound := by
  intro D hD s ρ σ e v f he hn hf
  refine hn ?_
  clear hn
  induction s generalizing ρ σ e v with
  | skip | leaf | read | throw => cases hf
  | eff g args =>
    simp only [eval] at he
    simp only [effects] at hf
    split at he
    · rename_i q; simp [q] at hf
    · cases he
  | seq a b iha ihb =>
    simp only [effects, List.mem_append] at hf
    rcases q : eval a ρ σ with ⟨r, σ'⟩
    cases r with
    | error p =>
      simp only [eval, q] at he
      simp only [q, List.not_mem_nil, or_false] at hf
      exact .inl (iha ρ σ e v (by rw [q]; exact he) hf)
    | ok ρ' =>
      simp only [eval, q] at he
      simp only [q] at hf
      exact hf.elim (fun h => .inr (.inl ⟨effectsSound D a _ _ _ h, throwsSound D hD b _ _ _ _ he⟩))
        (fun h => .inr (.inr (ihb _ _ _ _ he h)))
  | branch c x arms ih => exact ⟨_, ih _ _ _ _ _ he hf⟩
  | each x xs y ys body ih => exact ⟨effectsSound D (.each x xs y ys body) _ _ _ hf, throwsSound D hD (.each x xs y ys body) _ _ _ _ he⟩
  | tryc body x handler ihb ihh =>
    simp only [effects, List.mem_append] at hf
    rcases q : eval body ρ σ with ⟨r, σ'⟩
    cases r with
    | ok ρ' => simp only [eval, q] at he; cases he
    | error p =>
      simp only [eval, q] at he
      simp only [q] at hf
      refine ⟨p.1, throwsSound D hD body ρ σ p.1 p.2 (by rw [q]), ?_⟩
      exact hf.elim (fun h => .inl ⟨ihb ρ σ p.1 p.2 (by rw [q]) h, throwsSound D hD _ _ _ _ _ he⟩)
        (fun h => .inr (ihh _ _ _ _ _ he h))
  | invoke x n args body ret ih =>
    refine ih (fun i => (args.map ρ).getD i D.unit) σ e v ?_ hf
    simp only [eval] at he
    split at he
    · rename_i q; rw [q]; injection he with he; exact congrArg _ he
    · cases he

theorem loopEffects_error {α β ε σ ω : Type} {step : α → σ → Except ε β × σ} {one : α → σ → List ω} {f : ω} {e : ε}
    (h : ∀ a s, (step a s).1 = .error e → f ∈ one a s) :
    ∀ l s, (loop step l s).1 = .error e → f ∈ loopEffects step one l s
  | [], s, q => by cases q
  | a :: l, s, q => by
    simp only [loopEffects, List.mem_append]
    rcases p : step a s with ⟨r, s'⟩
    cases r with
    | error e' =>
      simp only [loop, p] at q
      exact .inl (h a s (by rw [p]; injection q with q; exact congrArg _ q))
    | ok b =>
      refine .inr (loopEffects_error h l s' ?_)
      simp only [loop, p] at q
      rcases p' : loop step l s' with ⟨r, s''⟩
      rw [p'] at q
      cases r with
      | error e' => exact q
      | ok bs => cases q

theorem kept {D : Decls} (hD : ThrowsHonest D) (f : D.Eff) (s : Stmt D) :
    (∀ ρ σ ρ', (eval s ρ σ).1 = .ok ρ' → Done s f → f ∈ effects s ρ σ)
    ∧ ∀ ρ σ e v, (eval s ρ σ).1 = .error (e, v) → MustBefore s e f → f ∈ effects s ρ σ := by
  induction s with
  | skip | read => exact ⟨fun _ _ _ _ h => by simp [Done] at h, fun _ _ _ _ h _ => by cases h⟩
  | throw e x =>
    refine ⟨fun _ _ _ _ h => by simp [Done] at h, fun _ _ _ _ h m => ?_⟩
    simp only [eval] at h; cases h; simp [MustBefore] at m
  | leaf x l args =>
    refine ⟨fun _ _ _ _ h => by simp [Done] at h, fun ρ σ e v h m => ?_⟩
    simp only [MustBefore] at m
    exact (m (throwsSound D hD (.leaf x l args) ρ σ e v h)).elim
  | eff g args =>
    refine ⟨fun ρ σ ρ' h d => ?_, fun ρ σ e v h m => ?_⟩
    · simp only [Done] at d
      subst d
      simp only [eval] at h
      simp only [effects]
      split at h
      · cases h
      · simp
    · simp only [MustBefore] at m
      exact (m (throwsSound D hD (.eff g args) ρ σ e v h)).elim
  | seq a b iha ihb =>
    refine ⟨fun ρ σ ρ' h d => ?_, fun ρ σ e v h m => ?_⟩
    · simp only [Done] at d
      simp only [effects, List.mem_append]
      rcases q : eval a ρ σ with ⟨r, σ'⟩
      cases r with
      | error p => simp only [eval, q] at h; cases h
      | ok ρ'' =>
        simp only [eval, q] at h
        exact d.imp (iha.1 ρ σ ρ'' (by rw [q])) (ihb.1 _ _ _ h)
    · simp only [MustBefore] at m
      simp only [effects, List.mem_append]
      rcases q : eval a ρ σ with ⟨r, σ'⟩
      cases r with
      | error p => simp only [eval, q] at h; exact .inl (iha.2 ρ σ e v (by rw [q]; exact h) m.1)
      | ok ρ'' =>
        simp only [eval, q] at h
        exact m.2.imp (iha.1 ρ σ ρ'' (by rw [q])) (ihb.2 _ _ _ _ h)
  | branch c x arms ih =>
    refine ⟨fun ρ σ ρ' h d => ?_, fun ρ σ e v h m => ?_⟩
    · simp only [Done] at d; exact (ih _).1 _ _ _ h (d _)
    · simp only [MustBefore] at m; exact (ih _).2 _ _ _ _ h (m _)
  | each x xs y ys body ih =>
    refine ⟨fun _ _ _ _ h => by simp [Done] at h, fun ρ σ e v h m => ?_⟩
    simp only [MustBefore] at m
    refine loopEffects_error (e := (e, v)) (fun a s q => ih.2 (ρ.set x a) s e v ?_ m) _ _ ?_
    · rcases p : eval body (ρ.set x a) s with ⟨r, s'⟩
      rw [p] at q
      cases r with
      | error e' => simpa [pick, Except.map] using q
      | ok ρ' => cases q
    · simp only [eval] at h
      split at h
      · rename_i q; rw [q]; injection h with h; exact congrArg _ h
      · cases h
  | tryc body x handler ihb ihh =>
    refine ⟨fun ρ σ ρ' h d => ?_, fun ρ σ e v h m => ?_⟩
    · simp only [Done] at d
      simp only [effects, List.mem_append]
      rcases q : eval body ρ σ with ⟨r, σ'⟩
      cases r with
      | ok ρ'' => exact .inl (ihb.1 ρ σ ρ'' (by rw [q]) d.1)
      | error p =>
        simp only [eval, q] at h
        exact (d.2 p.1 (throwsSound D hD body ρ σ p.1 p.2 (by rw [q]))).symm.imp
          (ihb.2 ρ σ p.1 p.2 (by rw [q])) ((ihh _).1 _ _ _ h)
    · simp only [MustBefore] at m
      simp only [effects, List.mem_append]
      rcases q : eval body ρ σ with ⟨r, σ'⟩
      cases r with
      | ok ρ'' => simp only [eval, q] at h; cases h
      | error p =>
        simp only [eval, q] at h
        exact (m p.1 (throwsSound D hD body ρ σ p.1 p.2 (by rw [q]))).imp
          (ihb.2 ρ σ p.1 p.2 (by rw [q])) ((ihh _).2 _ _ _ _ h)
  | invoke x n args body ret ih =>
    refine ⟨fun ρ σ ρ' h d => ?_, fun ρ σ e v h m => ?_⟩
    · simp only [Done] at d
      simp only [eval] at h
      split at h
      · cases h
      · rename_i q; exact ih.1 _ σ _ (by rw [q]) d
    · simp only [MustBefore] at m
      simp only [eval] at h
      split at h
      · rename_i q; exact ih.2 _ σ e v (by rw [q]; injection h with h; exact congrArg _ h) m
      · cases h

theorem keepsSound : KeepsSound := fun _ hD s ρ σ e v f => (kept hD f s).2 ρ σ e v
theorem doneSound : DoneSound := fun _ hD s ρ σ ρ' f => (kept hD f s).1 ρ σ ρ'

theorem armCountedAsKeptBreaks : ArmCountedAsKeptBreaks := by
  let D : Decls := {
    Ns := Unit, State := Unit, Row := Unit, Val := Unit, Leaf := Unit, Read := Unit, Eff := Unit
    Cls := Unit, Case := Bool, Exc := Unit
    owner := id, reads := id, writes := id, leafThrows := fun _ _ => False, effThrows := fun _ _ => False
    unit := (), leaf := fun _ _ => .ok (), read := fun _ _ => (), eff := fun _ _ rows => .ok rows
    classify := fun _ _ => false, elems := fun _ => [], ofList := fun _ => () }
  exact ⟨D, (), fun k => if k then .eff () [] else .skip, (), (), fun _ => (), fun _ _ => (),
    ⟨fun _ _ _ _ h => (nomatch h), fun _ _ _ _ _ h => (nomatch h)⟩, ⟨true, by simp [Done]⟩, rfl, List.not_mem_nil⟩

theorem staleValueBreaks : StaleValueBreaks :=
  ⟨.draft, .cancelled, rfl, by simp [placeByValue], by simp [declaredPlace]⟩

end Hozo.Wiring
