import Hozo.Model.Types

/-! 型についての命題。見出しの番号は、issue #878 の命題の ID。 -/
namespace Hozo.Types

/-! ## A-1 型の互換 -/

/-- 絞り込み型を、元の型を渡せる所のどこへでも渡せるなら、互換は推移する（反射は、規則 1 のとおり） -/
def AssignTrans : Prop :=
  ∀ base {S T U}, Assign base true S T → Assign base true T U → Assign base true S U

/--
規則 4 を「元の型と等しい型へだけ渡せる」と読むと、推移しない。`Id` が `string` の scalar のとき、
`Id on C.K` は `Id` へ、`Id` は `string` へ渡せるのに、`Id on C.K` は `string` へ渡せない
-/
def Rule4Breaks : Prop :=
  let base : Nat → Option Ty := fun _ => some (.core .string)
  let Id := Ty.scalar 0
  let IdK := Ty.narrowed 0 [0] Id
  Assign base false IdK Id ∧ Assign base false Id (.core .string) ∧ ¬ Assign base false IdK (.core .string)

/-! ## A-2 `union X of T` -/

/-- 一つのフィールドの値がアームを分けるなら、値が当たるアームは、多くて一つ。アームが、別の union でも同じ -/
def ArmUnique : Prop :=
  ∀ {V K : Type} (f : String) (arms : K → Rec V → Prop) (L : K → V → Prop), Discriminates f arms L →
    ∀ r j k, arms j r → arms k r → j = k

/-- どのアームも `T` を狭めた model なら、union の値は、`T` の値 -/
def UnionSubset : Prop :=
  ∀ {V K : Type} (T : Model V) (arms : K → Model V), (∀ k, (arms k).Narrows T) →
    ∀ r, (∃ k, (arms k).Has r) → T.Has r

/-- 違うリテラル `1` と `1.0` は、交わる: `1` は、`1.0` へも、それ自身へも渡せる -/
def IntFloatLiteralsOverlap : Prop :=
  ∀ base strip, Ty.lit (.int 1) ≠ .lit (.float 1)
    ∧ Assign base strip (.lit (.int 1)) (.lit (.int 1)) ∧ Assign base strip (.lit (.int 1)) (.lit (.float 1))

/-! ## A-3 継承と `override` -/

/-- 狭める継承なら、`D` の値は、`B` の値 -/
def InheritSubset : Prop :=
  ∀ {V : Type} (D B : Model V), D.Narrows B → ∀ r, D.Has r → B.Has r

/-- 狭める継承を重ねても、狭める継承 -/
def InheritTrans : Prop :=
  ∀ {V : Type} (E D B : Model V), E.Narrows D → D.Narrows B → E.Narrows B

/-- フィールドの型を広げると（`TYPE_REQ14` が許す `override`）、`D` の値が、`B` の値とは限らない -/
def WidenBreaks : Prop :=
  ∃ (D B : Model Bool) (r : Rec Bool), (∀ f T, B f = some T → ∃ N, D f = some N ∧ ∀ v, T v → N v) ∧ D.Has r ∧ ¬ B.Has r

/-! ## A-4 有限に作れる型 -/

/-- 絞り込み型を書いていなければ、有限に作れると判定することと、値があることは、同じ -/
def FiniteExact : Prop :=
  ∀ Γ : Env, (∀ n i, (Γ.field n i).Plain) → (∀ n, ∀ T ∈ Γ.arms n, T.Plain) →
    ∀ T, T.Plain → (Finite Γ T ↔ ∃ v, Has Γ v T)

/--
絞り込み型を元の型で判定すると、値を一つも作れない型を通す。この型は、輪の中に絞り込み型がある。
`model M { next: M? on C.Yes; }` と `classify C of M? { No: M? as none; Yes: M? as M; }`
-/
def NarrowedFiniteBreaks : Prop :=
  let Γ : Env := {
    arity := fun _ => 1, field := fun _ _ => .narrowed 0 0, arms := fun _ => []
    subject := fun _ => .opt (.model 0), asType := fun _ _ => .model 0 }
  Finite Γ (.model 0) ∧ (¬ ∃ v, Has Γ v (.model 0)) ∧ ¬ ∃ rm ru, Layered Γ rm ru

/--
輪の中に絞り込み型がなく、どの宣言も有限に作れると判定するなら、宣言に書いた型（`FTy`）は、絞り込み型を含めて、どれも値がある。
仮定の一つめは、分類が型で決まり、ケースの `as` の型が、対象の型の部分集合であること
-/
def LayeredFiniteSound : Prop :=
  ∀ (Γ : Env) (rm ru : Nat → Nat), (∀ C K v, Has Γ v (Γ.asType C K) → Has Γ v (Γ.subject C)) → Layered Γ rm ru →
    (∀ n, Finite Γ (.model n)) → (∀ n, Finite Γ (.union n)) → ∀ k T, Below Γ rm ru k T → ∃ v, Has Γ v T

end Hozo.Types
