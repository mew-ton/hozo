import Hozo.Model.Disjoint

/-!
`disjoint` と `disjoint for` についての命題。

issue #878 の C-4。
-/
namespace Hozo.Disjoint
open Hozo.Wiring (Decls Stmt Env ThrowsHonest)

/-- 互いに触れないアームは、どう混ざって動いても、最後まで動けば、アームごとの結果も、状態も、同じ -/
def Confluent : Prop :=
  ∀ {S R V O I : Type} (g : I → Sig S R) (P Q Q' : I → Proc (Store S R V) O) (σ τ τ' : Store S R V),
    (∀ i, Local (g i) (P i)) → (∀ i j, i ≠ j → Apart (g i) (g j)) →
    Reach (P, σ) (Q, τ) → (∀ i, ∃ o, Q i = .done o) →
    Reach (P, σ) (Q', τ') → (∀ i, ∃ o, Q' i = .done o) →
    Q = Q' ∧ τ = τ'

/--
アームが失敗したら、ほかのアームをどこで止めても、状態は、失敗したアームだけを動かしたときと同じ。
失敗するかは、混ざり方によらない
-/
def FailureIsolated : Prop :=
  ∀ {S R V O I : Type} (g : I → Sig S R) (P Q : I → Proc (Store S R V) O) (σ τ : Store S R V) (i : I),
    (∀ i, Local (g i) (P i)) → (∀ i j, i ≠ j → Apart (g i) (g j)) →
    Reach (P, σ) (Q, τ) → Q i = .done none → (P i).run σ = (none, τ)

/-- 文を分けたアームは、挟まずに動かせば、文と同じ -/
def ArmFaithful : Prop :=
  ∀ (D : Decls) (s : Stmt D) (ρ : Env D) σ,
    (arm s ρ).run σ = ((Wiring.eval s ρ σ).1.toOption, (Wiring.eval s ρ σ).2)

/-- 配線のアームは、本体から計算した見積もりの中だけに触れる -/
def ArmLocal : Prop :=
  ∀ (D : Decls), ThrowsHonest D → ∀ (s : Stmt D) (ρ : Env D), Local (sigOf s) (arm s ρ)

/-- `disjoint` の検査を通り、**違う名前が違う行を指すなら**、互いに触れない。二つ目の条件を、検査は確かめない -/
def CheckSound : Prop :=
  ∀ {S R : Type} [DecidableEq S] (ρ : Atom → R), (∀ x y, ρ x = ρ y → x = y) →
    ∀ {a b : ArmUse S}, check a b = true → Apart (a.sig ρ) (b.sig ρ)

/--
`disjoint for` の検査を通り、**違う回の、回の変数から始まる名前が、違う行を指すなら**、回どうしは互いに触れない。
二つ目の条件を、検査は確かめない
-/
def CheckForSound : Prop :=
  ∀ {S R I : Type} [DecidableEq S] (v : String) (ρ : I → Atom → R),
    (∀ i j, i ≠ j → ∀ p q, ρ i (v, p) ≠ ρ j (v, q)) →
    ∀ {b : ArmUse S}, checkFor v b = true → ∀ i j, i ≠ j → Apart (b.sig (ρ i)) (b.sig (ρ j))

/-- 違う名前が同じ行を指すと、検査を通り、アームも見積もりを守るのに、混ざり方で、最後の状態が変わる -/
def AliasBreaks : Prop :=
  let ρ : Atom → Unit := fun _ => ()
  let u : Bool → ArmUse Unit := fun i => ⟨false, [], [((), (if i then "a" else "b", []))]⟩
  let P : Bool → Proc (Store Unit Unit Nat) Unit := fun i => put (if i then 1 else 2)
  check (u true) (u false) = true ∧ (∀ i, Local ((u i).sig ρ) (P i))
    ∧ ∃ Q Q' τ τ', Reach (P, fun _ _ => 0) (Q, τ) ∧ (∀ i, ∃ o, Q i = .done o)
      ∧ Reach (P, fun _ _ => 0) (Q', τ') ∧ (∀ i, ∃ o, Q' i = .done o) ∧ τ ≠ τ'

end Hozo.Disjoint
