/-!
配線の出力が使う型（`hozo.language.IRSpec.Uses`）。

言語との違い: 宣言は番号で指す。数えた宣言の並びは、集合として見る。
-/
namespace Hozo.Uses

inductive Ty where
  | core
  | ref (n : Nat)
  | opt (of : Ty)
  | arr (of : Ty)

/-- 型が指す宣言 -/
def Ty.Names : Ty → Nat → Prop
  | .core, _ => False
  | .ref n, m => n = m
  | .opt T, m => T.Names m
  | .arr T, m => T.Names m

/--
配線の本体が、型 `T` の値を作るか読むときに、名前を書きうる宣言。

`inside n` は、宣言 `n` の中の型: model のフィールド、union のアーム、scalar の元、例外の引数
-/
inductive Writes (inside : Nat → List Ty) : Ty → Nat → Prop
  | self {T n} : T.Names n → Writes inside T n
  | part {T n U m} : T.Names n → U ∈ inside n → Writes inside U m → Writes inside T m

/-- `uses` の数え方で、数え終えた宣言。`types` は、配線の引数、戻り値、`val`、呼ぶ op などの型 -/
structure Counted (inside : Nat → List Ty) (types : List Ty) (uses : Nat → Prop) : Prop where
  direct : ∀ T ∈ types, ∀ n, T.Names n → uses n
  within : ∀ n, uses n → ∀ T ∈ inside n, ∀ m, T.Names m → uses m

end Hozo.Uses
