/-!
型の互換、部分集合、有限に作れるかの判定。

言語との違い:

- レコードリテラル、`none`、並びリテラル、`never`、`ambient`、`union` へ入れる規則（規則 14）を含まない。
- 小数のリテラルは、整数に等しいものだけを持つ。
- 有限に作れるかを見る型（`FTy`）は、`T on C.K` のうち、`T` が `C` の対象の型と等しいものだけを持つ。`M?` の分類で絞った
  `M` のような、対象の型に渡せるだけの `T` を含まない。
-/
namespace Hozo.Types

/-! ## 型の互換 -/

inductive Core where | string | int | float | boolean

inductive Lit where
  | string (s : String)
  | int (n : Int)
  /-- 整数 `n` に等しい小数。`1.0` は `float 1` -/
  | float (n : Int)
  | boolean (b : Bool)

/-- リテラルの型を渡せる核の型 -/
def Lit.Fits : Lit → Core → Prop
  | .string _, .string | .int _, .int | .int _, .float | .float _, .float | .boolean _, .boolean => True
  | _, _ => False

inductive Ty where
  | core (c : Core)
  | lit (l : Lit)
  | scalar (n : Nat)
  | model (n : Nat)
  | opt (of : Ty)
  | arr (of : Ty)
  /-- `of on C.Ks` -/
  | narrowed (cls : Nat) (cases : List Nat) (of : Ty)
  | unknown

/--
`S` の値を、`T` の位置へ渡せる。番号は、仕様の互換規則の番号。`base` は、scalar の元の型。

`strip` は、規則 4 の読み方。偽なら、`T on C.Ks` は `T` にだけ渡せる。真なら、`T` を渡せる所のどこへでも渡せる
-/
inductive Assign (base : Nat → Option Ty) (strip : Bool) : Ty → Ty → Prop
  | r1 {T} : Assign base strip T T
  | r2 {S T} : Assign base strip S T → Assign base strip S (.opt T)
  | r4 {C Ks T} : Assign base strip (.narrowed C Ks T) T
  | r4' {C Ks S T} : strip = true → Assign base strip S T → Assign base strip (.narrowed C Ks S) T
  | r5 {C Ks Ls T} : Ks ⊆ Ls → Assign base strip (.narrowed C Ks T) (.narrowed C Ls T)
  | r6 {S T} : Assign base strip S T → Assign base strip (.arr S) (.arr T)
  | r10 {l c} : Lit.Fits l c → Assign base strip (.lit l) (.core c)
  | r11 {n B T} : base n = some B → Assign base strip B T → Assign base strip (.scalar n) T
  | r12 {S T} : Assign base strip S T → Assign base strip (.opt S) (.opt T)
  | r13 {n} : Assign base strip (.lit (.int n)) (.lit (.float n))
  | r15 {S} : (∀ T, S ≠ .opt T) → Assign base strip S .unknown

/-! ## 値の集合としての型 -/

/-- フィールドの名前から、値への対応 -/
abbrev Rec (V : Type) := String → Option V

/-- model。フィールドの名前から、値の集合への対応 -/
abbrev Model (V : Type) := String → Option (V → Prop)

/-- 値が model に当たる。書いていないフィールドは、問わない -/
def Model.Has {V : Type} (M : Model V) (r : Rec V) : Prop := ∀ f T, M f = some T → ∃ v, r f = some v ∧ T v

/-- `D` が `B` のフィールドをなくさず、`override` したどのフィールドの型も、元の型の部分集合 -/
def Model.Narrows {V : Type} (D B : Model V) : Prop := ∀ f T, B f = some T → ∃ N, D f = some N ∧ ∀ v, N v → T v

/-- フィールド `f` が、アームを分ける。アーム `k` の `f` の値は `L k` の中にあり、`L` どうしは交わらない -/
def Discriminates {V K : Type} (f : String) (arms : K → Rec V → Prop) (L : K → V → Prop) : Prop :=
  (∀ k r, arms k r → ∃ v, r f = some v ∧ L k v) ∧ ∀ j k v, L j v → L k v → j = k

/-! ## 有限に作れる型 -/

/-- 値の木 -/
inductive Tree where
  | none
  | atom
  | nil
  | cons (head tail : Tree)
  | record (n : Nat) (fields : Fin n → Tree)

/-- 有限に作れるかだけを見る型。核の型、リテラル、scalar、インデックスの model は、どれも `atom` -/
inductive FTy where
  | atom
  | model (n : Nat)
  | union (n : Nat)
  | opt (of : FTy)
  | arr (of : FTy)
  /-- 分類 `C` の対象の型を、ケース `K` に絞り込んだ型。`C` は、型で決まる分類 -/
  | narrowed (cls case : Nat)

/-- 型の宣言 -/
structure Env where
  /-- model の必須のフィールドの数 -/
  arity : Nat → Nat
  field : (n : Nat) → Fin (arity n) → FTy
  arms : Nat → List FTy
  /-- 分類の対象の型 -/
  subject : Nat → FTy
  /-- 分類のケースの、`as` の型 -/
  asType : Nat → Nat → FTy

/-- 値が型に当たる。絞り込み型の値は、元の型にも、ケースの `as` の型にも当たる -/
inductive Has (Γ : Env) : Tree → FTy → Prop
  | atom : Has Γ .atom .atom
  | none {T} : Has Γ .none (.opt T)
  | some {v T} : Has Γ v T → Has Γ v (.opt T)
  | nil {T} : Has Γ .nil (.arr T)
  | cons {h t T} : Has Γ h T → Has Γ t (.arr T) → Has Γ (.cons h t) (.arr T)
  | record {n fs} : (∀ i, Has Γ (fs i) (Γ.field n i)) → Has Γ (.record _ fs) (.model n)
  | arm {v n T} : T ∈ Γ.arms n → Has Γ v T → Has Γ v (.union n)
  | narrowed {v C K} : Has Γ v (Γ.subject C) → Has Γ v (Γ.asType C K) → Has Γ v (.narrowed C K)

/-- 有限に作れるという判定（`TYPE_REQ18` の最小不動点）。絞り込み型は、元の型で判定する -/
inductive Finite (Γ : Env) : FTy → Prop
  | atom : Finite Γ .atom
  | opt {T} : Finite Γ (.opt T)
  | arr {T} : Finite Γ (.arr T)
  | model {n} : (∀ i, Finite Γ (Γ.field n i)) → Finite Γ (.model n)
  | union {n T} : T ∈ Γ.arms n → Finite Γ T → Finite Γ (.union n)
  | narrowed {C K} : Finite Γ (Γ.subject C) → Finite Γ (.narrowed C K)

/--
型 `T` がたどる宣言の段が、`k` 以下。絞り込み型の先は、`k` より低い。`rm`、`ru` は、model と union の段
-/
inductive Below (Γ : Env) (rm ru : Nat → Nat) : Nat → FTy → Prop
  | atom {k} : Below Γ rm ru k .atom
  | model {k n} : rm n ≤ k → Below Γ rm ru k (.model n)
  | union {k n} : ru n ≤ k → Below Γ rm ru k (.union n)
  | opt {k T} : Below Γ rm ru k T → Below Γ rm ru k (.opt T)
  | arr {k T} : Below Γ rm ru k T → Below Γ rm ru k (.arr T)
  | narrowed {j k C K} : j < k → Below Γ rm ru j (Γ.subject C) → Below Γ rm ru j (Γ.asType C K) →
      Below Γ rm ru k (.narrowed C K)

/--
輪の中に、絞り込み型がない。絞り込み型からは、分類の対象の型と、ケースの `as` の型の、両方をたどる。
宣言に段を付けて、型をたどると段が上がらず、絞り込み型をたどると必ず下がるようにできる。
輪を一周すると段は元に戻るので、輪の中に絞り込み型があれば、付けられない
-/
def Layered (Γ : Env) (rm ru : Nat → Nat) : Prop :=
  (∀ n i, Below Γ rm ru (rm n) (Γ.field n i)) ∧ ∀ n, ∀ T ∈ Γ.arms n, Below Γ rm ru (ru n) T

/-- 型の中に、絞り込み型を書いていない -/
def FTy.Plain : FTy → Prop
  | .atom | .model _ | .union _ => True
  | .opt T | .arr T => T.Plain
  | .narrowed .. => False

end Hozo.Types
