/-!
`disjoint` の検査（DISJ_REQ1〜3）が、アームの順によらない結果を守ることの証明。

前提は二つ: 葉が宣言を守ること（`Honors`）と、違う名前が違う行を指すこと（`check_sound` の `inj`）。
二つ目を検査は確かめない。成り立たないときの反例が `alias_breaks`。

アームを、途中で分かれない一つの動きとして扱う。アームの途中が混ざる並列実行と、`disjoint for` は含まない。
-/
namespace Hozo

/-- 状態の名前と行から、値への対応。並びでない状態は、行を一つだけ使う -/
abbrev Store (S R V : Type) := S → R → V

/-- 葉の宣言から決まる、アーム一つの見積もり -/
structure Sig (S R : Type) where
  throwing : Prop
  reads    : S → Prop
  writes   : S → R → Prop

variable {S R V O : Type}

/-- アームの中身。成功すれば値（`some`）、失敗すれば `none`。失敗しても、起きた効果は残る -/
abbrev Act (S R V O : Type) := Store S R V → Option O × Store S R V

/-- 読む状態と、書く行で一致する -/
def Agree (g : Sig S R) (σ τ : Store S R V) : Prop :=
  ∀ s r, g.reads s ∨ g.writes s r → σ s r = τ s r

/-- 葉が、宣言を守る -/
structure Honors (g : Sig S R) (f : Act S R V O) : Prop where
  /-- 宣言した行のほかは、変えない -/
  frame : ∀ σ s r, ¬ g.writes s r → (f σ).2 s r = σ s r
  /-- 結果と、書く値は、読む状態と、書く行の元の値だけで決まる -/
  local_ : ∀ σ τ, Agree g σ τ → (f σ).1 = (f τ).1 ∧ ∀ s r, g.writes s r → (f σ).2 s r = (f τ).2 s r
  /-- 宣言していなければ、失敗しない -/
  total : ¬ g.throwing → ∀ σ, (f σ).1 ≠ none

def Effectful (g : Sig S R) : Prop := ∃ s r, g.writes s r

/-- 二つのアームが、互いに触れない（DISJ_REQ1〜3 の、意味の側） -/
structure Apart (a b : Sig S R) : Prop where
  thr₁ : a.throwing → ¬ Effectful b
  thr₂ : b.throwing → ¬ Effectful a
  rd₁  : ∀ s r, a.writes s r → ¬ b.reads s
  rd₂  : ∀ s r, b.writes s r → ¬ a.reads s
  row  : ∀ s r, a.writes s r → ¬ b.writes s r

theorem Apart.symm {a b : Sig S R} (h : Apart a b) : Apart b a :=
  ⟨h.thr₂, h.thr₁, h.rd₂, h.rd₁, fun s r hb ha => h.row s r ha hb⟩

/-- アーム一つ。`id` は、代入先の `val` の代わり -/
structure Arm (S R V O : Type) where
  id  : Nat
  sig : Sig S R
  act : Act S R V O

/-- 直列に動かす。失敗したら、後ろは動かない。値は、アームごとに覚える -/
def run : List (Arm S R V O) → Store S R V → (Nat → Option O) → Option (Nat → Option O) × Store S R V
  | [], σ, env => (some env, σ)
  | a :: l, σ, env =>
    match a.act σ with
    | (some o, σ') => run l σ' (fun i => if i = a.id then some o else env i)
    | (none, σ') => (none, σ')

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

/-- 互いに触れないアームは、どの順に動かしても、値も、状態も、失敗するかも、同じ -/
theorem run_perm {l l' : List (Arm S R V O)} (p : l.Perm l')
    (hh : ∀ a ∈ l, Honors a.sig a.act)
    (hp : l.Pairwise (fun a b => Apart a.sig b.sig ∧ a.id ≠ b.id)) :
    ∀ σ env, run l σ env = run l' σ env := by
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

/-! ## 検査器が見るもの: 行は、値でなく、名前（`Atom`）で比べる -/

/-- 名前と、フィールドの道。`l.order` は `("l", ["order"])` -/
abbrev Atom := String × List String

/-- 検査器が持つ、アームの見積もり -/
structure ArmUse (S : Type) where
  throwing : Bool
  reads    : List S
  writes   : List (S × Atom)

/-- DISJ_REQ1〜3。行を受け取らない書き込みと、並びでない状態は、この型に書けない（どれも拒否） -/
def check [DecidableEq S] (a b : ArmUse S) : Bool :=
  !(a.throwing && !b.writes.isEmpty) && !(b.throwing && !a.writes.isEmpty)
  && a.writes.all (fun w => !b.reads.contains w.1) && b.writes.all (fun w => !a.reads.contains w.1)
  && a.writes.all (fun w => !b.writes.contains w)

/-- 名前の指す行 `ρ` を決めた、実際の見積もり -/
def ArmUse.sig (ρ : Atom → R) (u : ArmUse S) : Sig S R where
  throwing := u.throwing = true
  reads s := s ∈ u.reads
  writes s r := ∃ x, (s, x) ∈ u.writes ∧ ρ x = r

/-- 検査を通り、違う名前が違う行を指すなら、互いに触れない -/
theorem check_sound [DecidableEq S] (ρ : Atom → R) (inj : ∀ x y, ρ x = ρ y → x = y)
    {a b : ArmUse S} (h : check a b = true) : Apart (a.sig ρ) (b.sig ρ) := by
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

/-! ## 反例: 名前が違っても、同じ行を指せば、順で結果が変わる -/

/-- `touch(a)` と `touch(b)`。検査は通す -/
def ua : ArmUse Unit := ⟨false, [], [((), ("a", []))]⟩
def ub : ArmUse Unit := ⟨false, [], [((), ("b", []))]⟩
example : check ua ub = true := by decide

/-- `a` と `b` が、同じ行 `()` を指すときの、書き込み -/
def put (n : Nat) : Act Unit Unit Nat Unit := fun _ => (some (), fun _ _ => n)

theorem put_honors (n : Nat) (u : ArmUse Unit) (x : Atom) (hx : ((), x) ∈ u.writes) :
    Honors (u.sig (fun _ => ())) (put n) :=
  ⟨fun _ _ _ h => absurd ⟨x, hx, rfl⟩ h, fun _ _ _ => ⟨rfl, fun _ _ _ => rfl⟩, fun _ _ => by simp [put]⟩

/-- 検査を通り、葉も宣言を守るのに、順を替えると、状態が変わる -/
theorem alias_breaks :
    check ua ub = true
    ∧ Honors (ua.sig (fun _ => ())) (put 1) ∧ Honors (ub.sig (fun _ => ())) (put 2)
    ∧ (run [⟨0, ua.sig (fun _ => ()), put 1⟩, ⟨1, ub.sig (fun _ => ()), put 2⟩] (fun _ _ => 0) (fun _ => none)).2 () ()
      ≠ (run [⟨1, ub.sig (fun _ => ()), put 2⟩, ⟨0, ua.sig (fun _ => ()), put 1⟩] (fun _ _ => 0) (fun _ => none)).2 () () :=
  ⟨by decide, put_honors 1 ua ("a", []) (by simp [ua]), put_honors 2 ub ("b", []) (by simp [ub]),
   by simp [run, put]⟩

end Hozo

#print axioms Hozo.run_perm
#print axioms Hozo.check_sound
#print axioms Hozo.alias_breaks
