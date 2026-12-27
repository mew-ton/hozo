/-!
`bind` が埋める引数（`hozo.check.CheckSpec.BindAndRequiredInputs`）。

言語との違い: 引数の型は、`bind` の位置を印した木。model のフィールドは番号で引く。
-/
namespace Hozo.Bind

inductive Ty where
  /-- `bind` が埋める位置 -/
  | bound
  | plain
  | opt (of : Ty)
  | model (n : Nat) (fields : Fin n → Ty)

/-- 呼び出しに書いた値 -/
inductive Arg where
  | absent
  | none
  | value
  | record (fields : Nat → Arg)

/-- 配線が渡す値。`zero` は、だれも入れていない必須の値 -/
inductive Val where
  | zero
  | none
  | state
  | given
  | record (n : Nat) (fields : Fin n → Val)

/-- 中に、`bind` が埋める位置がある -/
def Ty.HasBound : Ty → Prop
  | .bound => True
  | .plain => False
  | .opt T => T.HasBound
  | .model _ fs => ∃ i, (fs i).HasBound

open Classical in
/-- 配線が作る値。明示した値が、`bind` に勝つ -/
noncomputable def build : Ty → Arg → Val
  | .bound, .absent => .state
  | .plain, .absent => .zero
  | .opt T, .absent => if T.HasBound then build T .absent else .none
  | .opt _, .none => .none
  | .opt T, a => build T a
  | .model n fs, .absent =>
    if (Ty.model n fs).HasBound then .record n fun i => build (fs i) .absent else .zero
  | .model n fs, .record as => .record n fun i => build (fs i) (as i)
  | _, _ => .given

/-- `BIND_REQ4` を通る -/
def Passes : Ty → Arg → Prop
  | .plain, .absent => False
  | .opt T, .absent => T.HasBound → Passes T (.record fun _ => .absent)
  | .opt _, .none => True
  | .opt T, a => Passes T a
  | .model _ _, .absent => False
  | .model _ fs, .record as => ∀ i, Passes (fs i) (as i)
  | _, _ => True

/-- 必須の値が、すべて入っている -/
def Val.Complete : Val → Prop
  | .zero => False
  | .record _ fs => ∀ i, (fs i).Complete
  | _ => True

end Hozo.Bind
