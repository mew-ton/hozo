import Hozo.Model.Wiring

/-!
`disjoint` と `disjoint for` の、アームの途中が混ざる実行と、`DISJ_REQ1`〜`DISJ_REQ3` の検査。

`disjoint for` は、回の一つずつをアームと見る。
-/
namespace Hozo.Disjoint
open Hozo.Wiring (Decls Stmt Env)

/-- 状態の名前と行から、値への対応 -/
abbrev Store (S R V : Type) := S → R → V

/-- アーム一つの見積もり -/
structure Sig (S R : Type) where
  throwing : Prop
  reads    : S → Prop
  writes   : S → R → Prop

/-- アームの残りの動き。状態に触れる一回ごとに分かれ、その間に、ほかのアームが動ける -/
inductive Proc (σ O : Type) where
  /-- 終わった。失敗は `none` -/
  | done (o : Option O)
  /-- 状態を `upd` で書き換え、書き換える前の状態から、続きが決まる -/
  | act (upd : σ → σ) (next : σ → Proc σ O)

/-- ほかのアームを挟まずに、最後まで動かす -/
def Proc.run {σ O : Type} : Proc σ O → σ → Option O × σ
  | .done o, s => (o, s)
  | .act upd next, s => (next s).run (upd s)

variable {S R V O I : Type}

/-- 読む状態と、書く行で一致する -/
def Agree (g : Sig S R) (σ τ : Store S R V) : Prop :=
  ∀ s r, g.reads s ∨ g.writes s r → σ s r = τ s r

/-- アームが、見積もりの中だけに触れ、見積もりにない失敗をしない -/
def Local (g : Sig S R) : Proc (Store S R V) O → Prop
  | .done o => o = none → g.throwing
  | .act upd next =>
    (∀ σ s r, ¬ g.writes s r → upd σ s r = σ s r)
    ∧ (∀ σ τ, Agree g σ τ → next σ = next τ ∧ ∀ s r, g.writes s r → upd σ s r = upd τ s r)
    ∧ ∀ σ, Local g (next σ)

/-- 二つのアームが、互いに触れない（`DISJ_REQ1`〜`DISJ_REQ3` の、意味の側） -/
structure Apart (a b : Sig S R) : Prop where
  thr : a.throwing → ∀ s r, ¬ b.writes s r
  rd  : ∀ s r, a.writes s r → ¬ b.reads s
  row : ∀ s r, a.writes s r → ¬ b.writes s r

/-- アームのどれか一つが、一回分だけ進む -/
def Step (c d : (I → Proc (Store S R V) O) × Store S R V) : Prop :=
  ∃ i upd next, c.1 i = .act upd next ∧ d.1 i = next c.2 ∧ (∀ j, j ≠ i → d.1 j = c.1 j) ∧ d.2 = upd c.2

/-- どんな順で混ざってもよい、途中までの実行。書いた順の直列も、この一つ -/
inductive Reach : (I → Proc (Store S R V) O) × Store S R V → (I → Proc (Store S R V) O) × Store S R V → Prop
  | refl {c} : Reach c c
  | step {a b c} : Reach a b → Step b c → Reach a c

/-! ## 配線のアーム -/

variable {D : Decls}

/-- `for` を、回ごとの続きで書く -/
def loopProc {α β ε P : Type} (step : α → (Except ε β → P) → P) : List α → (Except ε (List β) → P) → P
  | [], k => k (.ok [])
  | a :: l, k => step a fun
    | .error e => k (.error e)
    | .ok b => loopProc step l fun
      | .error e => k (.error e)
      | .ok bs => k (.ok (b :: bs))

/-- 文を、状態に触れる所で分ける。`k` は、文の後ろの続き -/
def proc : Stmt D → Env D → (Except (D.Exc × D.Val) (Env D) → Proc (Wiring.Store D) O) → Proc (Wiring.Store D) O
  | .skip, ρ, k => k (.ok ρ)
  | .seq a b, ρ, k => proc a ρ fun
    | .error e => k (.error e)
    | .ok ρ' => proc b ρ' k
  | .leaf x l args, ρ, k =>
    match D.leaf l (args.map ρ) with
    | .error e => k (.error e)
    | .ok v => k (.ok (ρ.set x v))
  | .read x r, ρ, k => .act id fun σ => k (.ok (ρ.set x (D.read r (σ (D.reads r)))))
  | .eff f args, ρ, k =>
    .act
      (fun σ => match D.eff f (args.map ρ) (σ (D.writes f)) with
        | .error _ => σ
        | .ok rows => Wiring.Store.set σ (D.writes f) rows)
      (fun σ => match D.eff f (args.map ρ) (σ (D.writes f)) with
        | .error e => k (.error e)
        | .ok _ => k (.ok ρ))
  | .throw e x, ρ, k => k (.error (e, ρ x))
  | .branch c x arms, ρ, k => proc (arms (D.classify c (ρ x))) ρ k
  | .each x xs y ys body, ρ, k =>
    loopProc (fun v k => proc body (ρ.set x v) fun r => k (r.map (· y))) (D.elems (ρ xs)) fun
      | .error e => k (.error e)
      | .ok vs => k (.ok (ρ.set ys (D.ofList vs)))
  | .tryc body x handler, ρ, k => proc body ρ fun
    | .ok ρ' => k (.ok ρ')
    | .error (e, v) => proc (handler e) (ρ.set x v) k
  | .invoke x _ args body ret, ρ, k => proc body (fun i => (args.map ρ).getD i D.unit) fun
    | .error e => k (.error e)
    | .ok ρ' => k (.ok (ρ.set x (ρ' ret)))

/-- 文一つのアーム -/
def arm (s : Stmt D) (ρ : Env D) : Proc (Wiring.Store D) (Env D) := proc s ρ fun r => .done r.toOption

/-- 本体から計算する、アームの見積もり。書く行は、状態のすべてと見る -/
def sigOf (s : Stmt D) : Sig D.State D.Row where
  throwing := ∃ e, Wiring.Throws s e
  reads := Wiring.Reads s
  writes t _ := ∃ f, Wiring.Uses s f ∧ D.writes f = t

/-! ## 検査器が見るもの: 行は、値でなく、名前（`Atom`）で比べる -/

/-- 名前と、フィールドの道。`l.order` は `("l", ["order"])` -/
abbrev Atom := String × List String

/-- 検査器が持つ、アームの見積もり。並びでない状態と、行を受け取らない書き込みは、どれも拒否なので、書けない -/
structure ArmUse (S : Type) where
  throwing : Bool
  reads    : List S
  writes   : List (S × Atom)

/-- 名前の指す行 `ρ` を決めた、実際の見積もり -/
def ArmUse.sig (ρ : Atom → R) (u : ArmUse S) : Sig S R where
  throwing := u.throwing = true
  reads s := s ∈ u.reads
  writes s r := ∃ x, (s, x) ∈ u.writes ∧ ρ x = r

/-- 片方の向きの `DISJ_REQ1`〜`DISJ_REQ3` -/
def check₁ [DecidableEq S] (a b : ArmUse S) : Bool :=
  !(a.throwing && !b.writes.isEmpty)
  && a.writes.all (fun w => !b.reads.contains w.1)
  && a.writes.all (fun w => !b.writes.contains w)

/-- `disjoint` の、二つのアーム -/
def check [DecidableEq S] (a b : ArmUse S) : Bool := check₁ a b && check₁ b a

/-- `disjoint for (val v of …)` のブロック -/
def checkFor [DecidableEq S] (v : String) (b : ArmUse S) : Bool :=
  !(b.throwing && !b.writes.isEmpty)
  && b.writes.all (fun w => !b.reads.contains w.1)
  && b.writes.all (fun w => w.2.1 == v)

/-- ただ一つの行に、`n` を書くアーム -/
def put (n : Nat) : Proc (Store Unit Unit Nat) Unit := .act (fun _ _ _ => n) fun _ => .done (some ())

end Hozo.Disjoint
