/-!
型で決まる分類（`decidedBy` が `type`）。

値は、ケースの判定が見る所だけを持つ。`A` は、union のアームの型。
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

end Hozo.Classify
