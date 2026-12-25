import Hozo.Claims.Express

namespace Hozo.Express
open Hozo.Wiring

variable {D : Decls}

def enc : Stop D → Option D.Exc × D.Val
  | .returned v => (none, v)
  | .raised e v => (some e, v)

theorem loop_map {α β ε ε' σ : Type} (g : ε → ε') {f : α → σ → Except ε β × σ} {h : α → σ → Except ε' β × σ}
    (hs : ∀ a s, h a s = ((f a s).1.mapError g, (f a s).2)) :
    ∀ l s, loop h l s = ((loop f l s).1.mapError g, (loop f l s).2)
  | [], s => rfl
  | a :: l, s => by
    have h1 := hs a s
    rcases q : f a s with ⟨r, s'⟩
    rw [q] at h1
    cases r with
    | error e => simp [loop, q, h1, Except.mapError]
    | ok b =>
      have h2 := loop_map g hs l s'
      rcases q' : loop f l s' with ⟨r', s''⟩
      rw [q'] at h2
      cases r' <;> simp [loop, q, h1, h2, q', Except.mapError]

theorem tryc_ok {b : Stmt D} {x h ρ σ ρ' σ'} (q : eval b ρ σ = (.ok ρ', σ')) :
    eval (.tryc b x h) ρ σ = (.ok ρ', σ') := by simp only [eval, q]

theorem tryc_error {b : Stmt D} {x h ρ σ e v σ'} (q : eval b ρ σ = (.error (e, v), σ')) :
    eval (.tryc b x h) ρ σ = eval (h e) (ρ.set x v) σ' := by simp only [eval, q]

theorem toWiring_eval (p : Prog D) : ∀ (ρ : Env D) (σ : Store D),
    eval (D := withReturn D) (toWiring p) ρ σ = ((exec p ρ σ).1.mapError enc, (exec p ρ σ).2) := by
  induction p with
  | skip | read | throw | ret => intros; rfl
  | leaf x l args =>
    intro ρ σ
    simp only [toWiring, eval, exec, withReturn]
    cases D.leaf l (args.map ρ) <;> rfl
  | eff f args =>
    intro ρ σ
    simp only [toWiring, eval, exec, withReturn]
    cases D.eff f (args.map ρ) (σ (D.writes f)) <;> rfl
  | seq a b iha ihb =>
    intro ρ σ
    simp only [toWiring, eval, exec, iha]
    rcases exec a ρ σ with ⟨r, σ'⟩
    cases r with
    | error e => rfl
    | ok ρ' => exact ihb ρ' σ'
  | branch c x arms ih => intro ρ σ; exact ih _ ρ σ
  | each x xs y ys body ih =>
    intro ρ σ
    have := loop_map (ε' := Option D.Exc × D.Val) enc
      (f := fun v σ => pick y (exec body (ρ.set x v) σ))
      (h := fun v σ => pick (D := withReturn D) y (eval (toWiring body) (Env.set (D := withReturn D) ρ x v) σ))
      (fun a s => by
        have h1 := ih (ρ.set x a) s
        have h1' : eval (D := withReturn D) (toWiring body) (Env.set (D := withReturn D) ρ x a) s = _ := h1
        rw [h1']
        rcases exec body (ρ.set x a) s with ⟨r, σ'⟩
        cases r <;> rfl) (D.elems (ρ xs)) σ
    simp only [toWiring, eval, exec]
    erw [this]
    generalize loop _ (D.elems (ρ xs)) σ = q
    rcases q with ⟨r, σ'⟩
    cases r <;> rfl
  | tryc body x handler ihb ihh =>
    intro ρ σ
    have h1 := ihb ρ σ
    simp only [toWiring, exec]
    rcases q : exec body ρ σ with ⟨r, σ'⟩
    rw [q] at h1
    cases r with
    | ok ρ' => exact tryc_ok h1
    | error e =>
      cases e with
      | returned v =>
        refine (tryc_error h1).trans ?_
        show (Except.error (none, if x = x then v else ρ x), σ') = _
        rw [if_pos rfl]; rfl
      | raised e v => exact (tryc_error h1).trans (ihh e (ρ.set x v) σ')

theorem seq_ok {a b : Stmt D} {ρ σ ρ' σ'} (q : eval a ρ σ = (.ok ρ', σ')) :
    eval (.seq a b) ρ σ = eval b ρ' σ' := by simp only [eval, q]

theorem seq_error {a b : Stmt D} {ρ σ e σ'} (q : eval a ρ σ = (.error e, σ')) :
    eval (.seq a b) ρ σ = (.error e, σ') := by simp only [eval, q]

theorem runOp_ok {s : Stmt D} {last ρ σ ρ' σ'} (q : eval s ρ σ = (.ok ρ', σ')) :
    runOp s last ρ σ = (.ok (ρ' last), σ') := by simp only [runOp, q]

theorem runOp_error {s : Stmt D} {last ρ σ e σ'} (q : eval s ρ σ = (.error e, σ')) :
    runOp s last ρ σ = (.error e, σ') := by simp only [runOp, q]

theorem set_same (ρ : Env D) (x : Nat) (v : D.Val) : ρ.set x v x = v := if_pos rfl

theorem expressible : Expressible := by
  intro D p last ρ σ
  have h := toWiring_eval p ρ σ
  simp only [runApp]
  rcases q : exec p ρ σ with ⟨r, σ'⟩
  rw [q] at h
  cases r with
  | ok ρ' =>
    refine (runOp_ok ((tryc_error ((seq_ok h).trans rfl)).trans rfl)).trans ?_
    exact congrArg (fun v => (Except.ok v, σ')) (set_same ρ last _)
  | error e =>
    cases e with
    | returned v =>
      refine (runOp_ok ((tryc_error (seq_error h)).trans rfl)).trans ?_
      exact congrArg (fun v => (Except.ok v, σ')) (set_same ρ last v)
    | raised e v =>
      refine (runOp_error ((tryc_error (seq_error h)).trans rfl)).trans ?_
      exact congrArg (fun v => (Except.error (some e, v), σ')) (set_same ρ last v)

theorem each_ok {b : Stmt D} {x xs y ys ρ σ vs σ'}
    (q : loop (fun v σ => pick y (eval b (ρ.set x v) σ)) (D.elems (ρ xs)) σ = (.ok vs, σ')) :
    eval (.each x xs y ys b) ρ σ = (.ok (ρ.set ys (D.ofList vs)), σ') := by simp only [eval, q]

theorem each_error {b : Stmt D} {x xs y ys ρ σ e σ'}
    (q : loop (fun v σ => pick y (eval b (ρ.set x v) σ)) (D.elems (ρ xs)) σ = (.error e, σ')) :
    eval (.each x xs y ys b) ρ σ = (.error e, σ') := by simp only [eval, q]

theorem invoke_ok {b : Stmt D} {x n args ret ρ σ ρ' σ'}
    (q : eval b (fun i => (args.map ρ).getD i D.unit) σ = (.ok ρ', σ')) :
    eval (.invoke x n args b ret) ρ σ = (.ok (ρ.set x (ρ' ret)), σ') := by simp only [eval, q]

theorem invoke_error {b : Stmt D} {x n args ret ρ σ e σ'}
    (q : eval b (fun i => (args.map ρ).getD i D.unit) σ = (.error e, σ')) :
    eval (.invoke x n args b ret) ρ σ = (.error e, σ') := by simp only [eval, q]

/-- 十分に長い待ち行列では、どの配線も、決まった数 `d` だけ取り出し、同じ結果になる -/
theorem bounded {Leaf Cls Case Exc leaf classify elems ofList}
    (s : Stmt (queue Leaf Cls Case Exc leaf classify elems ofList)) :
    ∀ ρ, ∃ m d o, d ≤ m ∧ ∀ k : Nat, m ≤ k → eval s ρ (fun _ _ => k) = (o, fun _ _ => k - d) := by
  induction s with
  | skip => intro ρ; exact ⟨0, 0, .ok ρ, Nat.le_refl _, fun k _ => rfl⟩
  | throw e x => intro ρ; exact ⟨0, 0, _, Nat.le_refl _, fun k _ => rfl⟩
  | leaf x l args =>
    intro ρ
    cases q : leaf l (args.map ρ) with
    | error e => exact ⟨0, 0, .error e, Nat.le_refl _, fun k _ => by simp [eval, queue, q]⟩
    | ok v => exact ⟨0, 0, .ok (Env.set ρ x v), Nat.le_refl _, fun k _ => by simp [eval, queue, q]⟩
  | read x r =>
    intro ρ
    refine ⟨1, 0, .ok (Env.set ρ x (1 : Nat)), Nat.zero_le _, fun k hk => ?_⟩
    have : k ≠ 0 := by omega
    simp [eval, queue, this]
  | eff f args =>
    intro ρ
    refine ⟨1, 1, .ok ρ, Nat.le_refl _, fun k _ => ?_⟩
    simp only [eval, queue]
    congr 1
  | seq a b iha ihb =>
    intro ρ
    obtain ⟨m, d, o, hd, h⟩ := iha ρ
    cases o with
    | error e => exact ⟨m, d, .error e, hd, fun k hk => seq_error (h k hk)⟩
    | ok ρ' =>
      obtain ⟨m', d', o', hd', h'⟩ := ihb ρ'
      refine ⟨m + m', d + d', o', by omega, fun k hk => ?_⟩
      rw [← Nat.sub_sub]
      exact (seq_ok (h k (by omega))).trans (h' (k - d) (by omega))
  | branch c x arms ih => intro ρ; exact ih _ ρ
  | each x xs y ys body ih =>
    intro ρ
    have : ∀ l : List Nat, ∃ m d o, d ≤ m ∧ ∀ k : Nat, m ≤ k →
        loop (fun v σ => pick y (eval body (Env.set ρ x v) σ)) l (fun _ _ => k) = (o, fun _ _ => k - d) := by
      intro l
      induction l with
      | nil => exact ⟨0, 0, .ok [], Nat.le_refl _, fun k _ => rfl⟩
      | cons a l ihl =>
        obtain ⟨m, d, o, hd, h⟩ := ih (Env.set ρ x a)
        cases o with
        | error e => exact ⟨m, d, .error e, hd, fun k hk => by simp only [loop, pick, Except.map, h k hk]; rfl⟩
        | ok ρ' =>
          obtain ⟨m', d', o', hd', h'⟩ := ihl
          cases o' with
          | error e =>
            exact ⟨m + m', d + d', .error e, by omega, fun k hk => by
              simp only [loop, h k (by omega), pick, Except.map]
              erw [h' (k - d) (by omega)]
              simp only [Nat.sub_sub]; rfl⟩
          | ok vs =>
            exact ⟨m + m', d + d', .ok (ρ' y :: vs), by omega, fun k hk => by
              simp only [loop, h k (by omega), pick, Except.map]
              erw [h' (k - d) (by omega)]
              simp only [Nat.sub_sub]; rfl⟩
    obtain ⟨m, d, o, hd, h⟩ := this (elems (ρ xs))
    cases o with
    | error e => exact ⟨m, d, .error e, hd, fun k hk => each_error (h k hk)⟩
    | ok vs => exact ⟨m, d, .ok (Env.set ρ ys (ofList vs)), hd, fun k hk => each_ok (h k hk)⟩
  | tryc body x handler ihb ihh =>
    intro ρ
    obtain ⟨m, d, o, hd, h⟩ := ihb ρ
    cases o with
    | ok ρ' => exact ⟨m, d, .ok ρ', hd, fun k hk => tryc_ok (h k hk)⟩
    | error e =>
      obtain ⟨m', d', o', hd', h'⟩ := ihh e.1 (Env.set ρ x e.2)
      refine ⟨m + m', d + d', o', by omega, fun k hk => ?_⟩
      rw [← Nat.sub_sub]
      exact (tryc_error (h k (by omega))).trans (h' (k - d) (by omega))
  | invoke x n args body ret ih =>
    intro ρ
    obtain ⟨m, d, o, hd, h⟩ := ih (fun i => (args.map ρ).getD i (0 : Nat))
    cases o with
    | error e => exact ⟨m, d, .error e, hd, fun k hk => invoke_error (h k hk)⟩
    | ok ρ' => exact ⟨m, d, .ok (Env.set ρ x (ρ' ret)), hd, fun k hk => invoke_ok (h k hk)⟩

theorem drainNotExpressible : DrainNotExpressible := by
  intro Leaf Cls Case Exc leaf classify elems ofList D ⟨s, ρ, h⟩
  obtain ⟨m, d, o, hd, hb⟩ := bounded s ρ
  have h1 := h (m + 1)
  rw [hb (m + 1) (by omega)] at h1
  have h2 : m + 1 - d = 0 := congrFun (congrFun h1 ()) ()
  omega

end Hozo.Express
