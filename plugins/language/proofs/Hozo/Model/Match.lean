import Hozo.Model.Types

/-!
値の `match` と `a ?? b` の型の決め方（`hozo.types.TypesSpec.ExpressionsAndArguments`）。型の互換は、`Types.Assign`。

言語との違い: `none` のほかの、当てはめる先で決まる本体（レコードリテラル、並びリテラル）は、当てはまる型の集合だけを持つ。
-/
namespace Hozo.Match
open Hozo.Types

/-- アームの本体 -/
inductive Body where
  /-- 「返らない」 -/
  | never
  | none
  /-- 型の決まった値 -/
  | typed (S : Ty)
  | lit (l : Lit)
  /-- 当てはめる先で決まる値。`fits` は、当てはまる型 -/
  | loose (fits : Ty → Prop)

abbrev Bases := Nat → Option Ty

/-- 本体の値が、型 `T` に入る -/
def Body.Into (base : Bases) : Body → Ty → Prop
  | .never, _ => True
  | .none, T => ∃ U, T = .opt U
  | .typed S, T => Assign base true S T
  | .lit l, T => Assign base true (.lit l) T
  | .loose fits, T => fits T

/-- 手順 5 で、型を探すときに見ない本体（`none` と、手順 6 で照合する本体） -/
def Body.Typed : Body → Prop
  | .typed _ => True
  | _ => False

/-- `T` に当てはまる値は、`T?` にも、絞り込みを外した型にも、当てはまる -/
def Body.Widens : Body → Prop
  | .loose fits => (∀ T, fits T → fits (.opt T)) ∧ ∀ C Ks T, fits (.narrowed C Ks T) → fits T
  | _ => True

/-- 絞り込みを外す。並びは要素も外し、`optional` の中は残す -/
def drop : Ty → Ty
  | .narrowed _ _ T => T
  | .arr T => .arr (drop T)
  | T => T

/-- 手順 7 の、`none` のアームがあるときの型 -/
def withNone : Ty → Ty
  | .opt U => .opt U
  | .narrowed _ _ (.opt U) => .opt U
  | T => .opt T

/-- `none` のほかの、`p` を満たす本体が、どれも `T` に入る -/
def AllInto (base : Bases) (bs : List Body) (p : Body → Prop) (T : Ty) : Prop :=
  ∀ b ∈ bs, b ≠ .none → p b → b.Into base T

/-- 手順 5.1。型の決まった本体の型から探し、なければ、絞り込みを外して探す -/
def Picked (base : Bases) (bs : List Body) (T : Ty) : Prop :=
  AllInto base bs Body.Typed T ∧ ∃ S, .typed S ∈ bs ∧ (T = S ∨ T = drop S)

/-- 手順 5 と 6 の型。`recv` は、受ける側の型から `optional` を外した型 -/
inductive Settled (base : Bases) (recv : Option Ty) (bs : List Body) : Ty → Prop
  | keep {T} : Picked base bs T → AllInto base bs (¬ ·.Typed) T → Settled base recv bs T
  | widen {T} : Picked base bs T → AllInto base bs (¬ ·.Typed) (drop T) → Settled base recv bs (drop T)
  | core {c} : (∀ b ∈ bs, ¬ b.Typed) → AllInto base bs (¬ ·.Typed) (.core c) → Settled base recv bs (.core c)
  | recv {T} : recv = some T → (∀ b ∈ bs, ¬ b.Typed) → AllInto base bs (¬ ·.Typed) T → Settled base recv bs T

/-- 手順 7 の型。手順 8（受ける側が union）は、本体ごとに受け側の型へ渡すだけなので、扱わない -/
inductive MatchTy (base : Bases) (recv : Option Ty) (bs : List Body) : Ty → Prop
  | plain {T} : .none ∉ bs → Settled base recv bs T → MatchTy base recv bs T
  | none {T} : .none ∈ bs → Settled base recv bs T → MatchTy base recv bs (withNone T)

/-- `a ?? b` の型。`T?` は、絞り込みを外した `a` の型 -/
inductive CoalesceTy (base : Bases) (T : Ty) (b : Body) : Ty → Prop
  | value : b.Into base T → CoalesceTy base T b T
  | optional : ¬ b.Into base T → b.Into base (.opt T) → CoalesceTy base T b (.opt T)

end Hozo.Match
