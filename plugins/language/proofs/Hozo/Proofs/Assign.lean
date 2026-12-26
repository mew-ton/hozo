import Hozo.Claims.Assign

namespace Hozo.Assign

/-- 印と、動かしたときの状態が合う。`c` は、集めている途中でもよい `val` -/
def Fits (c : Nat → Prop) (m : Marks) (s : Slots) : Prop :=
  ∀ x, (m x = .set → s x = .full) ∧ (m x = .unset → s x = .empty ∨ (c x ∧ s x = .gathering))

/-- 次の回の前では、この `for` が集める `val` も、途中でよい -/
def gathers : Stmt → Nat → Prop
  | .each _ g _ => g
  | _ => fun _ => False

def Good (c : Nat → Prop) (o : Out) (r : Res) (s : Slots) : Prop :=
  r = .thrown ∨ (r = .ok ∧ ∃ m, o = .next m ∧ Fits c m s)

theorem Fits.mono {c c' : Nat → Prop} {m s} (h : Fits c m s) (i : ∀ x, c x → c' x) : Fits c' m s :=
  fun x => ⟨(h x).1, fun u => ((h x).2 u).imp id (fun p => ⟨i x p.1, p.2⟩)⟩

theorem Fits.bare {c : Nat → Prop} {m s} (h : Fits (fun x => c x ∨ False) m s) : Fits c m s :=
  h.mono fun _ p => p.elim id False.elim

theorem Fits.give {c d : Nat → Prop} {m s} (h : Fits (fun x => c x ∨ False) m s) : Fits (fun x => c x ∨ d x) m s :=
  h.bare.mono fun _ => .inl

theorem fits_join {c a b s} (h : Fits c a s ∨ Fits c b s) : Fits c (fun x => if a x = b x then a x else .partly) s := by
  intro x
  by_cases e : a x = b x
  · simp only [e, ↓reduceIte]; cases h with
    | inl h => rw [← e]; exact h x
    | inr h => exact h x
  · simp [e]

theorem Good.left {c o o' r s} (h : Good c o r s) : Good c (join o o') r s := by
  rcases h with h | ⟨h, m, rfl, f⟩
  · exact .inl h
  · refine .inr ⟨h, ?_⟩
    cases o' with
    | never => exact ⟨m, rfl, f⟩
    | next b => exact ⟨_, rfl, fits_join (.inl f)⟩

theorem Good.right {c o o' r s} (h : Good c o' r s) : Good c (join o o') r s := by
  rcases h with h | ⟨h, m, rfl, f⟩
  · exact .inl h
  · refine .inr ⟨h, ?_⟩
    cases o with
    | never => exact ⟨m, rfl, f⟩
    | next b => exact ⟨_, rfl, fits_join (.inr f)⟩

/-- 検査は、入った印と、一部だけの印を変えない。外の `for` が集めている `val` の印も、変えない -/
theorem Check.stays {c m s o} (h : Check c m s o) : ∀ {m'}, o = .next m' → ∀ x, m x ≠ .unset ∨ c x → m' x = m x := by
  induction h with
  | call | use | collect => intro m' e; cases e; intros; rfl
  | stop => intro m' e; cases e
  | @put c m y n u =>
    intro m' e x p; cases e
    have : x ≠ y := by rintro rfl; exact p.elim (· u) n
    simp [over, this]
  | seq _ _ ia ib =>
    intro m' e x p
    have h := ia rfl x p
    rw [← h]; exact ib e x (p.imp (h ▸ ·) id)
  | @branch c m a b o o' _ _ ia ib | @tryc c m a b o o' _ _ ia ib =>
    intro m' e x p
    first
    | (cases o <;> cases o' <;> simp only [join, Out.next.injEq, reduceCtorEq] at e <;> subst e)
    | (cases o' <;> simp only [join, Out.next.injEq] at e <;> subst e)
    all_goals first
      | exact ia rfl x p
      | exact ib rfl x p
      | simp [ia rfl x p, ib rfl x p]
  | disjoint _ _ _ ia ib => intro m' e x p; cases e; simp [merge, ia rfl x p, ib rfl x p]
  | @each c m i g b _ d _ _ _ =>
    intro m' e x p; cases e
    have : ¬ g x := fun k => p.elim (· (d x k).1) (d x k).2.2
    simp [over, this]

/-- 入った印と、一部だけの印が付いた `val` には、触れない -/
theorem quiet {s st r st'} (run : Run true s st r st') : ∀ {c m o}, Check c m s o → r = .ok → ∀ x, m x ≠ .unset → st' x = st x := by
  induction run with
  | call | callFail | use | stop => intros; rfl
  | @put y st =>
    intro c m o h _ x n; cases h with
    | put _ u => have : x ≠ y := by rintro rfl; exact n u
                 simp [over, this]
  | @collect y st =>
    intro c m o h _ x n; cases h with
    | collect _ u => have : x ≠ y := by rintro rfl; exact n u
                     simp [over, this]
  | seq _ _ ia ib =>
    intro c m o h e x n; cases h with
    | seq ha hb => rw [ib hb e x (ha.stays rfl x (.inl n) ▸ n), ia ha rfl x n]
  | seqFail _ n | disjointFail _ n | eachFail _ n => intro c m o h e; exact absurd e n
  | disjointClash => intro c m o h e; cases e
  | left _ ia => intro c m o h e x n; cases h with | branch ha _ => exact ia ha e x n
  | right _ ib => intro c m o h e x n; cases h with | branch _ hb => exact ib hb e x n
  | disjoint _ _ ia ib =>
    intro c m o h e x n; cases h with
    | disjoint ha hb _ => simp [merge, ia ha rfl x n, ib hb e x n]
  | @eachDone i g b st =>
    intro c m o h _ x n; cases h with
    | each d _ _ => have : ¬ g x := fun k => n (d x k).1
                    simp [over, this]
  | @eachNext i g b st s' r s'' _ _ ib ie =>
    intro c m o h e x n
    rw [ie h e x n]
    cases h with
    | each d hb _ =>
      by_cases k : i x
      · simp [over, k]
      · simpa [over, k] using ib hb rfl x (by simpa [over, k] using n)
  | tryOk _ _ ib => intro c m o h e x n; cases h with | tryc hb _ => exact ib hb e x n
  | «catch» _ _ _ ih => intro c m o h e x n; cases h with | tryc _ hh => exact ih hh e x n

theorem sound {s st r st'} (run : Run true s st r st') : ∀ {c m o}, Check c m s o →
    Fits (fun x => c x ∨ gathers s x) m st → Good c o r st' := by
  induction run with
  | call => intro c m o h f; cases h; exact .inr ⟨rfl, _, rfl, Fits.bare f⟩
  | callFail | stop => intros; exact .inl rfl
  | use =>
    intro c m o h f; cases h with
    | use u => exact .inr ⟨by simp [(f _).1 u], _, rfl, Fits.bare f⟩
  | @put y st =>
    intro c m o h f; cases h with
    | put n u =>
      have e : st y = .empty := ((Fits.bare f y).2 u).elim id fun p => absurd p.1 n
      refine .inr ⟨by simp [e], _, rfl, fun x => ?_⟩
      by_cases h : x = y
      · simp [over, h]
      · simpa [over, h] using Fits.bare f x
  | @collect y st =>
    intro c m o h f; cases h with
    | collect k u =>
      have e : st y ≠ .full := by rcases (Fits.bare f y).2 u with h | h <;> simp [h]
      refine .inr ⟨by simp [e], _, rfl, fun x => ?_⟩
      by_cases h : x = y
      · subst h; simp [over, u, k]
      · simpa [over, h] using Fits.bare f x
  | seq _ _ ia ib => 
    intro c m o h f; cases h with
    | seq ha hb =>
      rcases ia ha (Fits.give (c := _) f) with h | ⟨_, m', e, f'⟩
      · cases h
      · cases e; exact ib hb (f'.mono (fun _ => .inl))
  | seqFail _ n ia =>
    intro c m o h f; cases h with
    | seq ha hb =>
      rcases ia ha (Fits.give (c := _) f) with h | ⟨h, _⟩
      · exact .inl h
      · exact absurd h n
  | left _ ia => intro c m o h f; cases h with | branch ha hb => exact (ia ha (Fits.give (c := _) f)).left
  | right _ ib => intro c m o h f; cases h with | branch ha hb => exact (ib hb (Fits.give (c := _) f)).right
  | @disjoint a b st sa r sb _ _ ia ib =>
    intro c m o h f; cases h with
    | @disjoint _ _ _ _ ma mb ha hb d =>
      rcases ib hb (Fits.give (c := _) f) with h | ⟨h, _, e, fb⟩
      · exact .inl h
      cases e
      rcases ia ha (Fits.give (c := _) f) with h' | ⟨_, _, e, fa⟩
      · cases h'
      cases e
      refine .inr ⟨h, _, rfl, fun x => ?_⟩
      have f := Fits.bare f x
      have fa := fa x
      have fb := fb x
      have ka := ha.stays rfl x
      have kb := hb.stays rfl x
      have d := d x
      simp only [merge]
      by_cases k : c x
      · simp only [ka (.inr k), kb (.inr k), ↓reduceIte] at fa fb ⊢
        split <;> assumption
      · cases em : m x <;> cases ea : ma x <;> cases eb : mb x <;> split <;> simp_all
  | disjointFail _ n ia =>
    intro c m o h f; cases h with
    | disjoint ha hb _ =>
      rcases ia ha (Fits.give (c := _) f) with h | ⟨h, _⟩
      · exact .inl h
      · exact absurd h n
  | @disjointClash a b st sa sb x ra rb n na nb ia ib =>
    intro c m o h f; cases h with
    | disjoint ha hb d =>
      exfalso
      rcases ia ha (Fits.give (c := _) f) with h | ⟨_, _, e, fa⟩
      · cases h
      cases e
      rcases ib hb (Fits.give (c := _) f) with h | ⟨_, _, e, fb⟩
      · cases h
      cases e
      by_cases u : m x = .unset
      · rcases d x with e | e
        · have := (fa x).2 (e.trans u); simp [na] at this
        · have := (fb x).2 (e.trans u); simp [nb] at this
      · exact n (quiet ra ha rfl x u ▸ na)
  | @eachDone i g b st =>
    intro c m o h f; cases h with
    | each d _ _ =>
      refine .inr ⟨rfl, _, rfl, fun x => ?_⟩
      by_cases k : g x
      · simp [over, k]
      · simpa [over, k, gathers] using f x
  | @eachNext i g b st s' r s'' _ _ ib ie =>
    intro c m o h f; cases h with
    | each d hb k =>
      have start : Fits (fun x => (c x ∨ g x) ∨ gathers b x) (over i (fun _ => .unset) m) (over i (fun _ => .empty) st) := by
        refine Fits.mono (c := fun x => c x ∨ g x) (fun x => ?_) (fun _ => .inl)
        by_cases h : i x
        · simp [over, h]
        · simpa [over, h, gathers] using f x
      rcases ib hb start with h | ⟨_, _, e, f'⟩
      · cases h
      cases e
      refine ie (.each d hb k) fun x => ?_
      by_cases h : i x
      · simpa [over, h] using f x
      · simpa [over, h, k x h, gathers] using f' x
  | @eachFail i g b st r s' _ n ib =>
    intro c m o h f; cases h with
    | each d hb k =>
      have start : Fits (fun x => (c x ∨ g x) ∨ gathers b x) (over i (fun _ => .unset) m) (over i (fun _ => .empty) st) := by
        refine Fits.mono (c := fun x => c x ∨ g x) (fun x => ?_) (fun _ => .inl)
        by_cases h : i x
        · simp [over, h]
        · simpa [over, h, gathers] using f x
      rcases ib hb start with h | ⟨h, _⟩
      · exact .inl h
      · exact absurd h n
  | tryOk _ n ib =>
    intro c m o h f; cases h with
    | tryc hb hh => exact (ib hb (Fits.give (c := _) f)).left
  | «catch» _ _ ib ih =>
    intro c m o h f; cases h with
    | tryc hb hh => exact (ih hh (Fits.give (c := _) f)).right

theorem undoAssignedOnce : UndoAssignedOnce := fun _ _ _ _ h run =>
  (sound run h fun _ => ⟨nofun, fun _ => .inl rfl⟩).elim .inr fun p => .inl p.1

theorem keepBreaks : KeepBreaks := by
  intro h
  have c : Check (fun _ => False) (fun _ => .unset) (.tryc (.seq (.put 0) .call) (.put 0)) _ :=
    .tryc (.seq (.put id rfl) .call) (.put id rfl)
  have r := Run.catch (undo := false) (.seq (.put (x := 0) (s := fun _ => .empty)) .callFail) (.put (x := 0))
  have := h _ _ _ _ c r
  simp [over] at this

theorem keepMixes : KeepMixes := by
  refine ⟨⟨_, .tryc (.seq (.put id rfl) .call) (.each (by simp) (.collect (.inr rfl) (by simp [over])) (by simp [over]))⟩, ?_⟩
  have r := Run.collect (undo := false) (x := 0) (s := over (fun _ => False) (fun _ => .empty) (over (· = 0) (fun _ => .full) fun _ => .empty))
  rw [if_pos (by simp [over])] at r
  exact ⟨_, .catch (.seq .put .callFail) (.eachFail r nofun)⟩

end Hozo.Assign
