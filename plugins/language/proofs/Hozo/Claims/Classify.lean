import Hozo.Model.Classify

/-! 分類と `match` についての命題。見出しの番号は、issue #878 の命題の ID。 -/
namespace Hozo.Classify

/-! ## B-1 排他と網羅 -/

/-- `T? as T` を、値を細かく分ける `as` と混ぜなければ、値が当たるケースは、多くて一つ -/
def AtMostOne : Prop :=
  ∀ {A : Type} (cs : List (By A)), Unmixed cs → ∀ v c c', Hits cs v c → Hits cs v c' → c = c'

/-- 値を覆う書き方なら、当たるケースがある -/
def SomeCase : Prop :=
  ∀ {A : Type} (cs : List (By A)) v, Covers cs v → ∃ c, Hits cs v c

/--
混ぜると、`as` の型が互いに違っても、一つの値が二つのケースに当たる。
`classify C of boolean? { Yes: boolean? as true; Any: boolean? as boolean; }` の `true`
-/
def MixedBreaks : Prop :=
  let cs : List (By Empty) := [.literal true, .presence]
  cs.Nodup ∧ Hits cs (.bool true) (.literal true) ∧ Hits cs (.bool true) .presence

/-! ## B-2 `match` のアームと、その中の型 -/

/-- どの値にも、動くアームが、ちょうど一つある -/
def OneArm : Prop :=
  ∀ {V K I : Type} (c : Cls V K) (arms : I → K → Prop), EachCaseOnce arms →
    ∀ v, ∃ i, arms i (c.judge v) ∧ ∀ j, arms j (c.judge v) → j = i

/-- 述語が、宣言した `as` を守れば、アームの中の対象は、絞り込んだ型の値 -/
def NarrowedSound : Prop :=
  ∀ {V K : Type} (c : Cls V K), c.Honest → ∀ X ks R, Narrowed c X ks R →
    ∀ v, X v → c.subject v → ks (c.judge v) → R v

/-- 述語が守らなければ、成り立たない -/
def DishonestBreaks : Prop :=
  ∃ (c : Cls Bool Unit) (ks : Unit → Prop) (R : Bool → Prop) (v : Bool),
    Narrowed c (fun _ => True) ks R ∧ c.subject v ∧ ks (c.judge v) ∧ ¬ R v

/-- 対象が union なら、`as else` に当たる値は、残った一つのアームの値 -/
def RemainderSound : Prop :=
  ∀ {A : Type} (cs : List (By A)) (a : A), Hits cs (.arm a) .else → Remainder cs (.arm a)

/--
対象が、省略可能な union なら、成り立たない。`union Level { Low: "low"; High: "high"; }` の `Level?` を
`{ Low: Level? as "low"; Rest: Level? as else; }` で分けると、`Rest` には、`"high"` のほかに、値がないことも当たる
-/
def OptionalRemainderBreaks : Prop :=
  let cs : List (By Bool) := [.variant false, .else]
  Hits cs .none .else ∧ ¬ Remainder cs .none

end Hozo.Classify
