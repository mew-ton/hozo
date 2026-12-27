/-!
代わりを含む型の検査（`hozo.language.IRSpec.Missing`）。

言語との違い: 核の型とフィールドの名前は番号で指す。型は、名前を辿った先まで開いた木で持つので、自分に戻る型を含まない。
-/
namespace Hozo.Missing

inductive Ty where
  /-- 代わり -/
  | missing
  | core (c : Nat)
  | opt (of : Ty)
  | arr (of : Ty)
  /-- `has f` のフィールド `f` の型が `type f`。`opened` は、`extends` を辿った先が代わりであること -/
  | model (opened : Prop) (has : Nat → Prop) (type : Nat → Ty)
  | union (n : Nat) (arms : Fin n → Ty)

inductive Val where
  | none
  | core (c : Nat)
  | list (n : Nat) (items : Fin n → Val)
  | record (has : Nat → Prop) (value : Nat → Val)

/-- 中を辿った先に、代わりがある -/
def Ty.Unsure : Ty → Prop
  | .missing => True
  | .core _ => False
  | .opt T | .arr T => T.Unsure
  | .model opened has type => opened ∨ ∃ f, has f ∧ (type f).Unsure
  | .union _ arms => ∃ i, (arms i).Unsure

/-- 値を書いた位置が、型の診断にならない。足りないフィールドは、別の診断（`BIND_REQ4`） -/
def Clean : Ty → Val → Prop
  | .missing, _ => True
  | .core c, .core d => c = d
  | .opt _, .none => True
  | .opt T, v => Clean T v
  | .arr T, .list _ items => ∀ i, Clean T (items i)
  | .model opened has type, .record given value =>
    ∀ f, given f → (has f ∧ Clean (type f) (value f)) ∨ (¬ has f ∧ opened)
  | .union _ arms, v =>
    ∃ i, Clean (arms i) v ∧ ((∃ j, (arms j).Unsure) ∨ ∀ j, Clean (arms j) v → j = i)
  | _, _ => False

/-- `T` の代わりを、どれも、決まった型に直したものが `T'` -/
inductive Fixed : Ty → Ty → Prop
  | missing {T} : ¬ T.Unsure → Fixed .missing T
  | core {c} : Fixed (.core c) (.core c)
  | opt {T T'} : Fixed T T' → Fixed (.opt T) (.opt T')
  | arr {T T'} : Fixed T T' → Fixed (.arr T) (.arr T')
  | model {opened has has' type type'} : (∀ f, has f → has' f) → (¬ opened → ∀ f, has' f → has f) →
      (∀ f, has f → Fixed (type f) (type' f)) → (∀ f, has' f → ¬ (type' f).Unsure) → Fixed (.model opened has type) (.model False has' type')
  | union {n arms arms'} : (∀ i, Fixed (arms i) (arms' i)) → Fixed (.union n arms) (.union n arms')

end Hozo.Missing
