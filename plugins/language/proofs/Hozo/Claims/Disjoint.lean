import Hozo.Model.Disjoint

/-! `disjoint` についての命題。 -/
namespace Hozo.Disjoint

/-- 互いに触れないアームは、どの順に動かしても、値も、状態も、失敗するかも、同じ -/
def OrderFree : Prop :=
  ∀ {S R V O : Type} {l l' : List (Arm S R V O)}, l.Perm l' →
    (∀ a ∈ l, Honors a.sig a.act) →
    l.Pairwise (fun a b => Apart a.sig b.sig ∧ a.id ≠ b.id) →
    ∀ σ env, run l σ env = run l' σ env

/-- 検査を通り、**違う名前が違う行を指すなら**、互いに触れない。二つ目の条件を、検査は確かめない -/
def CheckSound : Prop :=
  ∀ {S R : Type} [DecidableEq S] (ρ : Atom → R), (∀ x y, ρ x = ρ y → x = y) →
    ∀ {a b : ArmUse S}, check a b = true → Apart (a.sig ρ) (b.sig ρ)

/-- 違う名前が同じ行を指すと、検査を通り、葉も宣言を守るのに、順を替えると状態が変わる -/
def AliasBreaks : Prop :=
  let ρ : Atom → Unit := fun _ => ()
  let a : Arm Unit Unit Nat Unit := ⟨0, ua.sig ρ, put 1⟩
  let b : Arm Unit Unit Nat Unit := ⟨1, ub.sig ρ, put 2⟩
  check ua ub = true ∧ Honors a.sig a.act ∧ Honors b.sig b.act
    ∧ (run [a, b] (fun _ _ => 0) (fun _ => none)).2 () () ≠ (run [b, a] (fun _ _ => 0) (fun _ => none)).2 () ()

end Hozo.Disjoint
