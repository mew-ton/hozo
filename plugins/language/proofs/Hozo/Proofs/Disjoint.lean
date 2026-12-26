import Hozo.Claims.Disjoint
import Hozo.Proofs.Wiring

namespace Hozo.Disjoint
open Hozo.Wiring (Decls Stmt Env ThrowsHonest)

variable {S R V O I : Type}

theorem agree_step {g : Sig S R} {upd : Store S R V → Store S R V} {next : Store S R V → Proc (Store S R V) O}
    (h : Local g (.act upd next)) {σ τ : Store S R V} (a : Agree g σ τ) : Agree g (upd σ) (upd τ) := by
  intro s r q
  by_cases w : g.writes s r
  · exact (h.2.1 σ τ a).2 s r w
  · rw [h.1 σ s r w, h.1 τ s r w]; exact a s r q

theorem run_agree {g : Sig S R} (p : Proc (Store S R V) O) : Local g p → ∀ σ τ, Agree g σ τ →
    (p.run σ).1 = (p.run τ).1 ∧ ∀ s r, g.writes s r → (p.run σ).2 s r = (p.run τ).2 s r := by
  induction p with
  | done o => intro _ σ τ a; exact ⟨rfl, fun s r w => a s r (.inr w)⟩
  | act upd next ih =>
    intro h σ τ a
    simp only [Proc.run, (h.2.1 σ τ a).1]
    exact ih τ (h.2.2 τ) _ _ (agree_step h a)

theorem run_frame {g : Sig S R} (p : Proc (Store S R V) O) : Local g p → ∀ σ s r, ¬ g.writes s r →
    (p.run σ).2 s r = σ s r := by
  induction p with
  | done o => intros; rfl
  | act upd next ih => intro h σ s r w; exact (ih σ (h.2.2 σ) _ s r w).trans (h.1 σ s r w)

/-- 途中のどこでも、残りを挟まずに動かした結果は、始めから挟まずに動かした結果と同じ -/
structure Inv (g : I → Sig S R) (P : I → Proc (Store S R V) O) (σ : Store S R V)
    (c : (I → Proc (Store S R V) O) × Store S R V) : Prop where
  loc : ∀ i, Local (g i) (c.1 i)
  res : ∀ i, ((c.1 i).run c.2).1 = ((P i).run σ).1
  val : ∀ i s r, (g i).writes s r → ((c.1 i).run c.2).2 s r = ((P i).run σ).2 s r
  rest : ∀ s r, (∀ i, ¬ (g i).writes s r) → c.2 s r = σ s r

theorem reach_inv {g : I → Sig S R} {P : I → Proc (Store S R V) O} {σ : Store S R V}
    (hl : ∀ i, Local (g i) (P i)) (ha : ∀ i j, i ≠ j → Apart (g i) (g j)) :
    ∀ {c d}, Reach c d → c = (P, σ) → Inv g P σ d := by
  intro c d h
  induction h with
  | refl => intro e; subst e; exact ⟨hl, fun _ => rfl, fun _ _ _ _ => rfl, fun _ _ _ => rfl⟩
  | @step b d _ st ih =>
    intro e
    have v := ih e
    obtain ⟨i, upd, next, hi, hd, ho, hs⟩ := st
    have li := v.loc i
    rw [hi] at li
    have same : (d.1 i).run d.2 = (b.1 i).run b.2 := by rw [hd, hs, hi]; rfl
    have other : ∀ j, j ≠ i → Agree (g j) d.2 b.2 := by
      intro j hj s r q
      rw [hs]
      refine li.1 b.2 s r fun w => ?_
      exact q.elim ((ha i j (Ne.symm hj)).rd s r w) ((ha i j (Ne.symm hj)).row s r w)
    refine ⟨fun j => ?_, fun j => ?_, fun j s r w => ?_, fun s r w => ?_⟩
    · by_cases hj : j = i
      · subst hj; rw [hd]; exact li.2.2 _
      · rw [ho j hj]; exact v.loc j
    · by_cases hj : j = i
      · subst hj; rw [same]; exact v.res j
      · rw [ho j hj, (run_agree _ (v.loc j) _ _ (other j hj)).1]; exact v.res j
    · by_cases hj : j = i
      · subst hj; rw [same]; exact v.val j s r w
      · rw [ho j hj, (run_agree _ (v.loc j) _ _ (other j hj)).2 s r w]; exact v.val j s r w
    · rw [hs, li.1 b.2 s r (w i)]; exact v.rest s r w

theorem confluent : Confluent := by
  intro S R V O I g P Q Q' σ τ τ' hl ha h1 d1 h2 d2
  have v1 := reach_inv hl ha h1 rfl
  have v2 := reach_inv hl ha h2 rfl
  constructor
  · funext i
    obtain ⟨o, e⟩ := d1 i
    obtain ⟨o', e'⟩ := d2 i
    have a := v1.res i
    have b := v2.res i
    simp only [e, e', Proc.run] at a b ⊢
    rw [a, b]
  · funext s r
    by_cases w : ∃ i, (g i).writes s r
    · obtain ⟨i, w⟩ := w
      obtain ⟨o, e⟩ := d1 i
      obtain ⟨o', e'⟩ := d2 i
      have a := v1.val i s r w
      have b := v2.val i s r w
      simp only [e, e', Proc.run] at a b
      rw [a, b]
    · have w' : ∀ i, ¬ (g i).writes s r := fun i h => w ⟨i, h⟩
      rw [show τ s r = _ from v1.rest s r w', show τ' s r = _ from v2.rest s r w']

theorem failureIsolated : FailureIsolated := by
  intro S R V O I g P Q σ τ i hl ha h q
  have v := reach_inv hl ha h rfl
  have thr : (g i).throwing := by have := v.loc i; simp only [q] at this; exact this rfl
  refine Prod.ext ?_ ?_
  · have := v.res i; simp only [q, Proc.run] at this; exact this.symm
  · funext s r
    by_cases w : (g i).writes s r
    · have := v.val i s r w; simp only [q, Proc.run] at this; exact this.symm
    · rw [run_frame _ (hl i) σ s r w]
      refine (v.rest s r fun j wj => ?_).symm
      by_cases hj : j = i
      · subst hj; exact w wj
      · exact (ha i j (Ne.symm hj)).thr thr s r wj

/-! ## 配線のアーム -/

variable {D : Decls}

theorem loopProc_run {α β ε σ P : Type} {step : α → σ → Except ε β × σ}
    {stepP : α → (Except ε β → Proc σ P) → Proc σ P}
    (hs : ∀ a k s, (stepP a k).run s = (k (step a s).1).run (step a s).2) :
    ∀ l k s, (loopProc stepP l k).run s = (k (Wiring.loop step l s).1).run (Wiring.loop step l s).2
  | [], _, _ => rfl
  | a :: l, k, s => by
    simp only [loopProc, hs, Wiring.loop]
    rcases step a s with ⟨r, s'⟩
    cases r with
    | error e => rfl
    | ok b =>
      simp only [loopProc_run hs l]
      rcases Wiring.loop step l s' with ⟨r, s''⟩
      cases r <;> rfl

theorem proc_run (s : Stmt D) : ∀ (ρ : Env D) (k : _ → Proc (Wiring.Store D) O) σ,
    (proc s ρ k).run σ = (k (Wiring.eval s ρ σ).1).run (Wiring.eval s ρ σ).2 := by
  induction s with
  | skip | read | throw => intros; rfl
  | leaf x l args =>
    intro ρ k σ
    simp only [proc, Wiring.eval]
    cases D.leaf l (args.map ρ) <;> rfl
  | eff f args =>
    intro ρ k σ
    simp only [proc, Wiring.eval, Proc.run]
    cases D.eff f (args.map ρ) (σ (D.writes f)) <;> rfl
  | seq a b iha ihb =>
    intro ρ k σ
    simp only [proc, Wiring.eval, iha]
    rcases Wiring.eval a ρ σ with ⟨r, σ'⟩
    cases r with
    | error e => rfl
    | ok ρ' => exact ihb ρ' k σ'
  | branch c x arms ih => intro ρ k σ; exact ih _ ρ k σ
  | each x xs y ys body ih =>
    intro ρ k σ
    simp only [proc, Wiring.eval]
    rw [loopProc_run (step := fun v σ => Wiring.pick y (Wiring.eval body (ρ.set x v) σ))
      (fun a k s => by rw [ih]; rfl)]
    rcases Wiring.loop _ (D.elems (ρ xs)) σ with ⟨r, σ'⟩
    cases r <;> rfl
  | tryc body x handler ihb ihh =>
    intro ρ k σ
    simp only [proc, Wiring.eval, ihb]
    rcases Wiring.eval body ρ σ with ⟨r, σ'⟩
    cases r with
    | ok ρ' => rfl
    | error e => exact ihh e.1 _ k σ'
  | invoke x n args body ret ih =>
    intro ρ k σ
    simp only [proc, Wiring.eval, ih]
    rcases Wiring.eval body _ σ with ⟨r, σ'⟩
    cases r <;> rfl

theorem armFaithful : ArmFaithful := fun _ s ρ σ => proc_run s ρ _ σ

theorem loopProc_local {α β ε : Type} {g : Sig S R} {E : ε → Prop}
    {stepP : α → (Except ε β → Proc (Store S R V) O) → Proc (Store S R V) O}
    (hs : ∀ a k, (∀ r, (∀ e, r = .error e → E e) → Local g (k r)) → Local g (stepP a k)) :
    ∀ l k, (∀ r, (∀ e, r = .error e → E e) → Local g (k r)) → Local g (loopProc stepP l k)
  | [], k, h => h _ (by intro e q; cases q)
  | a :: l, k, h => by
    refine hs a _ fun r hr => ?_
    cases r with
    | error e => exact h _ fun e' q => by cases q; exact hr e rfl
    | ok b =>
      refine loopProc_local hs l _ fun r hr => ?_
      cases r with
      | error e => exact h _ fun e' q => by cases q; exact hr e rfl
      | ok bs => exact h _ (by intro e q; cases q)

/-- 続きが受け取る失敗は、計算した例外だけ -/
theorem proc_local (hD : ThrowsHonest D) (g : Sig D.State D.Row) (s : Stmt D) :
    (∀ t, Wiring.Reads s t → g.reads t) → (∀ f, Wiring.Uses s f → ∀ r, g.writes (D.writes f) r) →
    ∀ (ρ : Env D) (k : _ → Proc (Wiring.Store D) O),
      (∀ r, (∀ e : D.Exc × D.Val, r = .error e → Wiring.Throws s e.1) → Local g (k r)) → Local g (proc s ρ k) := by
  induction s with
  | skip => intro _ _ ρ k h; exact h _ (by intro e q; cases q)
  | throw e x => intro _ _ ρ k h; exact h _ (by intro e q; cases q; rfl)
  | leaf x l args =>
    intro _ _ ρ k h
    simp only [proc]
    split
    · rename_i p q; exact h _ (by intro e q'; cases q'; exact hD.leaf l _ _ _ q)
    · exact h _ (by intro e q; cases q)
  | read x r =>
    intro hr _ ρ k h
    refine ⟨fun _ _ _ _ => rfl, fun σ τ a => ⟨?_, fun s r w => a s r (.inr w)⟩, fun σ => h _ (by intro e q; cases q)⟩
    have : σ (D.reads r) = τ (D.reads r) := funext fun q => a _ q (.inl (hr _ rfl))
    simp only [this]
  | eff f args =>
    intro _ hw ρ k h
    have own : ∀ {σ τ : Wiring.Store D}, Agree g σ τ → σ (D.writes f) = τ (D.writes f) :=
      fun a => funext fun q => a _ q (.inr (hw f rfl q))
    refine ⟨fun σ s r w => ?_, fun σ τ a => ⟨by simp only [own a], fun s r w => ?_⟩, fun σ => ?_⟩
    · have : s ≠ D.writes f := fun e => w (e ▸ hw f rfl r)
      cases q : D.eff f (args.map ρ) (σ (D.writes f)) <;> simp [q, Wiring.Store.set, this]
    · simp only [own a]
      cases D.eff f (args.map ρ) (τ (D.writes f)) with
      | error _ => exact a s r (.inr w)
      | ok _ =>
        simp only [Wiring.Store.set]; split
        · rfl
        · exact a s r (.inr w)
    · dsimp only
      split
      · rename_i p q; exact h _ (by intro e q'; cases q'; exact hD.eff f _ _ _ _ q)
      · exact h _ (by intro e q; cases q)
  | seq a b iha ihb =>
    intro hr hw ρ k h
    refine iha (fun t q => hr t (.inl q)) (fun f u => hw f (.inl u)) ρ _ fun r hr' => ?_
    cases r with
    | error e => exact h _ fun e' q => by cases q; exact .inl (hr' _ rfl)
    | ok ρ' => exact ihb (fun t q => hr t (.inr q)) (fun f u => hw f (.inr u)) ρ' k fun r q => h r fun e q' => .inr (q e q')
  | branch c x arms ih =>
    intro hr hw ρ k h
    exact ih _ (fun t q => hr t ⟨_, q⟩) (fun f u => hw f ⟨_, u⟩) ρ k fun r q => h r fun e q' => ⟨_, q e q'⟩
  | each x xs y ys body ih =>
    intro hr hw ρ k h
    refine loopProc_local (E := fun e : D.Exc × D.Val => Wiring.Throws body e.1) (fun a k h' => ?_) _ _ fun r hr' => ?_
    · refine ih hr hw _ _ fun r q => h' _ fun e q' => ?_
      cases r with
      | error e' => cases q'; exact q _ rfl
      | ok ρ' => cases q'
    · cases r with
      | error e => exact h _ fun e' q => by cases q; exact hr' _ rfl
      | ok vs => exact h _ (by intro e q; cases q)
  | tryc body x handler ihb ihh =>
    intro hr hw ρ k h
    simp only [proc]
    refine ihb (fun t q => hr t (.inl q)) (fun f u => hw f (.inl u)) ρ _ fun r hr' => ?_
    cases r with
    | ok ρ' => exact h _ (by intro e q; cases q)
    | error e =>
      exact ihh e.1 (fun t q => hr t (.inr ⟨_, q⟩)) (fun f u => hw f (.inr ⟨_, u⟩)) _ k
        fun r q => h r fun e' q' => ⟨e.1, hr' e rfl, q e' q'⟩
  | invoke x n args body ret ih =>
    intro hr hw ρ k h
    refine ih hr hw _ _ fun r hr' => ?_
    cases r with
    | error e => exact h _ fun e' q => by cases q; exact hr' _ rfl
    | ok ρ' => exact h _ (by intro e q; cases q)

theorem armLocal : ArmLocal := by
  intro D hD s ρ
  refine proc_local hD (sigOf s) s (fun _ h => h) (fun f u _ => ⟨f, u, rfl⟩) ρ _ fun r h => ?_
  cases r with
  | error e => exact fun _ => ⟨e.1, h e rfl⟩
  | ok ρ' => intro q; cases q

/-! ## 検査 -/

theorem check₁_iff [DecidableEq S] {a b : ArmUse S} (h : check₁ a b = true) :
    (a.throwing = true → b.writes = []) ∧ (∀ w ∈ a.writes, w.1 ∉ b.reads) ∧ ∀ w ∈ a.writes, w ∉ b.writes := by
  simp only [check₁, Bool.and_eq_true, List.all_eq_true] at h
  refine ⟨fun t => ?_, fun w hw => by simpa using h.1.2 w hw, fun w hw => by simpa using h.2 w hw⟩
  have := h.1.1
  simpa [t] using this

theorem checkSound : CheckSound := by
  intro S R _ ρ inj a b h
  simp only [check, Bool.and_eq_true] at h
  obtain ⟨h1, h2, h3⟩ := check₁_iff h.1
  refine ⟨?_, ?_, ?_⟩
  · rintro t s r ⟨x, hx, _⟩; rw [h1 t] at hx; cases hx
  · rintro s r ⟨x, hx, _⟩; exact h2 _ hx
  · rintro s r ⟨x, hx, ex⟩ ⟨y, hy, ey⟩
    cases inj x y (ex.trans ey.symm)
    exact h3 _ hx hy

theorem checkForSound : CheckForSound := by
  intro S R I _ v ρ inj b h i j hij
  simp only [checkFor, Bool.and_eq_true, List.all_eq_true] at h
  refine ⟨?_, ?_, ?_⟩
  · rintro t s r ⟨x, hx, _⟩
    have t : b.throwing = true := t
    have : b.writes = [] := by simpa [t] using h.1.1
    rw [this] at hx; cases hx
  · rintro s r ⟨x, hx, _⟩ q
    have := h.1.2 _ hx
    simp at this; exact this q
  · rintro s r ⟨⟨x, p⟩, hx, ex⟩ ⟨⟨y, q⟩, hy, ey⟩
    have a := h.2 _ hx
    have b := h.2 _ hy
    simp only [beq_iff_eq] at a b
    subst a b
    exact inj i j hij p q (ex.trans ey.symm)

theorem aliasBreaks : AliasBreaks := by
  let fin : Bool → Proc (Store Unit Unit Nat) Unit := fun _ => .done (some ())
  let P : Bool → Proc (Store Unit Unit Nat) Unit := fun i => put (if i then 1 else 2)
  have go : ∀ first : Bool, Reach (P, fun _ _ => 0) (fin, fun _ _ => if first then 2 else 1) := by
    intro first
    refine .step (b := (fun i => if i = first then fin i else P i, fun _ _ => if first then 1 else 2))
      (.step .refl ⟨first, fun _ _ _ => if first then 1 else 2, fun _ => .done (some ()), rfl, by simp [fin],
        fun j hj => by simp [hj], rfl⟩)
      ⟨!first, fun _ _ _ => if first then 2 else 1, fun _ => .done (some ()), ?_, rfl, fun j hj => ?_, rfl⟩
    · cases first <;> rfl
    · cases first <;> cases j <;> simp_all
  refine ⟨by decide, fun i => ?_, fin, fin, _, _, go true, fun _ => ⟨_, rfl⟩, go false, fun _ => ⟨_, rfl⟩, ?_⟩
  · refine ⟨fun σ s r w => (w ⟨_, List.mem_singleton.2 rfl, rfl⟩).elim, fun σ τ _ => ⟨rfl, fun _ _ _ => rfl⟩, fun σ q => ?_⟩
    cases q
  · intro h; have := congrFun (congrFun h ()) (); simp at this

end Hozo.Disjoint
