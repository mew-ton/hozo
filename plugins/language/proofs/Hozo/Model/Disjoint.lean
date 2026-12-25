/-!
`disjoint` のアームと、`DISJ_REQ1`〜`DISJ_REQ3` の検査の定義。

アームを、途中で分かれない一つの動きとして扱う。アームの途中が混ざる並列実行と、`disjoint for` は含まない。
-/
namespace Hozo.Disjoint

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

/-- `touch(a)` と `touch(b)`。検査は通す -/
def ua : ArmUse Unit := ⟨false, [], [((), ("a", []))]⟩
def ub : ArmUse Unit := ⟨false, [], [((), ("b", []))]⟩
/-- `a` と `b` が、同じ行 `()` を指すときの、書き込み -/
def put (n : Nat) : Act Unit Unit Nat Unit := fun _ => (some (), fun _ _ => n)

end Hozo.Disjoint
