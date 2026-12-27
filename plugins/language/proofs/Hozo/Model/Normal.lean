/-!
IR への正規化（`hozo.language.IRSpec.Normalization`）のうち、型の書き方と、`match` の `else`。

言語との違い: 核の型、分類のケース、アームの本体は、番号で指す。
-/
namespace Hozo.Normal

/-- 仕様に書く型 -/
inductive Written where
  | core (c : Nat)
  /-- `T?` と `nullable<T>` -/
  | opt (of : Written)
  /-- `T[]` と `list<T>` -/
  | arr (of : Written)
  /-- `single<T>` -/
  | single (of : Written)

/-- IR の型 -/
inductive Ty where
  | core (c : Nat)
  | opt (of : Ty)
  | arr (of : Ty)

inductive Val where
  | none
  | core (c : Nat)
  | list (n : Nat) (items : Fin n → Val)

def Ty.optional : Ty → Ty
  | .opt T => .opt T
  | T => .opt T

def Written.lower : Written → Ty
  | .core c => .core c
  | .opt T => T.lower.optional
  | .arr T => .arr T.lower
  | .single T => T.lower

/-- IR の型を、そのまま書いたもの -/
def Ty.write : Ty → Written
  | .core c => .core c
  | .opt T => .opt T.write
  | .arr T => .arr T.write

def Written.Has : Written → Val → Prop
  | .core c, .core d => c = d
  | .opt T, v => v = .none ∨ T.Has v
  | .arr T, .list _ items => ∀ i, T.Has (items i)
  | .single T, v => T.Has v
  | _, _ => False

def Ty.Has : Ty → Val → Prop
  | .core c, .core d => c = d
  | .opt T, v => v = .none ∨ T.Has v
  | .arr T, .list _ items => ∀ i, T.Has (items i)
  | _, _ => False

/-- `match` のアーム。受けるケースと、本体 -/
abbrev Arm := List Nat × Nat

/-- ケース `k` を受けるアームの本体。どのアームも受けなければ、`rest` -/
def pick (arms : List Arm) (rest : Option Nat) (k : Nat) : Option Nat :=
  match arms.find? fun arm => arm.1.contains k with
  | some arm => some arm.2
  | none => rest

/-- `else` のアームを、残りのケースを並べたアームにする -/
def spread (cases : List Nat) (arms : List Arm) (rest : Nat) : List Arm :=
  arms ++ [(cases.filter fun k => !arms.any fun arm => arm.1.contains k, rest)]

end Hozo.Normal
