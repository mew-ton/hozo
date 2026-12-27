import Hozo.Model.Table

/-! E-1 配線と決定表の変換。見出しの番号は、issue #878 の命題の ID。 -/
namespace Hozo.Table

/-- 効果が、その後で見る条件を変えなければ、配線の結果は、呼ぶ前の条件で引いた、分類逆算表の答え -/
def SameAsTable : Prop :=
  ∀ {State : Type} (w : World State) (f : Flow), f.Steady w →
    ∀ s, Answers f.table (w.holds s) (f.run w s)

/--
条件を変える効果を挟むと、呼ぶ前の条件で引ける決定表が、一つもないことがある。
効果 `x = y` の後で、条件 `x` を見る配線。効果の後で、表を分ける
-/
def StaleBreaks : Prop :=
  ∃ (w : World (Bool × Bool)) (f : Flow), ¬ ∃ rows : List (Row Result),
    ∀ s, Answers rows (w.holds s) (f.run w s)

/-- 決定表は、同じ答えの配線に直せる -/
def SameAsWiring : Prop :=
  ∀ {State : Type} (w : World State) rows last s out, Answers rows (w.holds s) out →
    (wiring rows last).run w s = out

/-- 1NF: 結論ごとに分けた決定表の答えは、元の答えの、その結論 -/
def Separated : Prop :=
  ∀ {Out Part : Type} (part : Out → Part) rows facts out, Answers rows facts out →
    Answers (only part rows) facts (part out)

/--
2NF: どちらでも答えが変わらない条件は、列ごと除いても、答えが変わらない。行の縮約（`-`）も、同じ。
一つの行が、同じ条件に二つの値を求めるなら、先に、その行を除く
-/
def Irrelevant : Prop :=
  ∀ {Out : Type} (rows : List (Row Out)) c (answer : (Nat → Bool) → Out),
    (∀ row ∈ rows, ¬ ((c, true) ∈ row.tests ∧ (c, false) ∈ row.tests)) →
    (∀ facts, Answers rows facts (answer facts)) →
    (∀ facts value, answer (change facts c value) = answer facts) →
      ∀ facts, Answers (without c rows) facts (answer facts)

/-- 3NF: 条件の組 `group` を、その組を判断するサブ決定の答え `c` に置き換えても、行の当たり方は変わらない -/
def Extracted : Prop :=
  ∀ facts c group rest, facts c = meets facts group →
    meets facts ((c, true) :: rest) = meets facts (group ++ rest)

end Hozo.Table
