import Hozo.Model.Classify

/-! 型で決まる分類についての命題。見出しの番号は、issue #878 の命題の ID。 -/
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

end Hozo.Classify
