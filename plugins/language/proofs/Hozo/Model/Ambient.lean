/-!
`ambient` の型の値が、入れる位置（`hozo.types.TypesSpec.Compatibility`、`TYPE_REQ24`）。

言語との違い: 核の型、リテラル、`ambient` でない scalar は、どれも `plain`。`ambient` の型どうしは、分けない。
-/
namespace Hozo.Ambient

inductive Ty where
  | plain
  | unknown
  | ambient
  /-- model か、union -/
  | decl (n : Nat)
  | opt (of : Ty)
  | arr (of : Ty)
  /-- `of on C.K` -/
  | narrowed (of : Ty)

/-- 型の式に、`ambient` の型を書いている。宣言の中は、たどらない -/
def Ty.Writes : Ty → Prop
  | .ambient => True
  | .opt T | .arr T | .narrowed T => T.Writes
  | _ => False

/-- `parts n` は、宣言 `n` のフィールド、インデックスの値、アームの型 -/
abbrev Decls := Nat → List Ty

/-- 型 `T` の値の中に、`ambient` の型の値がありうる -/
inductive Carries (parts : Decls) : Ty → Prop
  | ambient : Carries parts .ambient
  | decl {n T} : T ∈ parts n → Carries parts T → Carries parts (.decl n)
  | opt {T} : Carries parts T → Carries parts (.opt T)
  | arr {T} : Carries parts T → Carries parts (.arr T)
  | narrowed {T} : Carries parts T → Carries parts (.narrowed T)

/-- 型 `S` の値を、型 `T` の位置へ渡せる。並びリテラルは、要素の型をそろえた並びの値と同じ -/
inductive Into (parts : Decls) : Ty → Ty → Prop
  | same {T} : Into parts T T
  | some {S T} : Into parts S T → Into parts S (.opt T)
  | opt {S T} : Into parts S T → Into parts (.opt S) (.opt T)
  | arr {S T} : Into parts S T → Into parts (.arr S) (.arr T)
  | widen {S T} : Into parts S T → Into parts (.narrowed S) T
  /-- union のアームへ。model も分けずに許すので、言語より広い -/
  | arm {S T n} : T ∈ parts n → Into parts S T → Into parts S (.decl n)
  /-- 規則 15 -/
  | unknown {S} : (∀ T, S ≠ .opt T) → ¬ S.Writes → Into parts S .unknown

end Hozo.Ambient
