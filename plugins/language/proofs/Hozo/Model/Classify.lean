/-!
分類と、`match` のアームの中の型。

型で決まる分類（`decidedBy` が `type`）の値は、ケースの判定が見る所だけを持つ。`A` は、union のアームの型。
-/
namespace Hozo.Classify

inductive Val (A : Type) where
  /-- 値がない -/
  | none
  | bool (b : Bool)
  | arm (a : A)
  | other

/-- ケースの `as` の種類（`CaseTyping.by`） -/
inductive By (A : Type) where
  /-- `T? as T` -/
  | presence
  /-- union の、アームの型 -/
  | variant (a : A)
  /-- `true` か `false` -/
  | literal (b : Bool)
  /-- `as none` -/
  | none
  /-- `as else` -/
  | else

variable {A : Type}

/-- 値が、`as` に書いた型に当たる -/
def By.Holds : By A → Val A → Prop
  | .presence, v => v ≠ .none
  | .variant a, v => v = .arm a
  | .literal b, v => v = .bool b
  | .none, v => v = .none
  | .else, _ => False

/-- 値が当たるケース。`as else` には、ほかのどれにも当たらない値が当たる。ケースは、`as` の型が互いに違うので、`By` で見分ける -/
def Hits (cs : List (By A)) (v : Val A) (c : By A) : Prop :=
  c ∈ cs ∧ (c.Holds v ∨ (c = .else ∧ ∀ c' ∈ cs, ¬ c'.Holds v))

/-- `T? as T` を、値を細かく分ける `as` と混ぜていない -/
def Unmixed (cs : List (By A)) : Prop :=
  .presence ∈ cs → ∀ c ∈ cs, c = .presence ∨ c = .none ∨ c = .else

/-- 値 `v` が、どこかのケースに当たるための、ケースの書き方 -/
def Covers (cs : List (By A)) (v : Val A) : Prop :=
  .else ∈ cs
  ∨ (.presence ∈ cs ∧ .none ∈ cs)
  ∨ ((∃ b, v = .bool b) ∧ ∀ b, .literal b ∈ cs)
  ∨ ((∃ a, v = .arm a) ∧ ∀ a, .variant a ∈ cs)

/-- `as else` の型。ほかのケースが、union のアームを一つだけ残せば、そのアームの型。`v` が、その型に当たる -/
def Remainder (cs : List (By A)) (v : Val A) : Prop :=
  ∀ a, (∀ a', a' ≠ a → .variant a' ∈ cs) → .variant a ∉ cs → v = .arm a

/-! ## `match` のアームの中の型 -/

/-- 分類。型は、値の集合で表す -/
structure Cls (V K : Type) where
  subject : V → Prop
  /-- ケースの `as` の型。書かなければ、ない -/
  asType : K → Option (V → Prop)
  /-- 値のケースの判定。述語で決まる分類では、人が書いた述語 -/
  judge : V → K

/-- 判定したケースの `as` の型に、値が当たる。述語が破ると、`Base.PredicateMismatch` -/
def Cls.Honest {V K : Type} (c : Cls V K) : Prop :=
  ∀ v, c.subject v → ∀ T, c.asType (c.judge v) = some T → T v

/-- アームの中の対象の型 `R`。`X` は外の型、`ks` は受けるケース。どのケースも同じ `as` の型を持てば、その型 -/
inductive Narrowed {V K : Type} (c : Cls V K) (X : V → Prop) (ks : K → Prop) : (V → Prop) → Prop
  | same {T} : (∀ k, ks k → c.asType k = some T) → Narrowed c X ks T
  | keep : Narrowed c X ks X

/-- どのケースも、ちょうど一つのアームが受ける（`MATCH_REQ2`） -/
def EachCaseOnce {K I : Type} (arms : I → K → Prop) : Prop := ∀ k, ∃ i, arms i k ∧ ∀ j, arms j k → j = i

end Hozo.Classify
