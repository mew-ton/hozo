/-!
`val` に値を入れる文と、集める文の流れ。

言語との違い:

- 値は持たず、`val` が、空か、集めている途中か、入ったかだけを持つ。
- `match` は、二つに分かれる `branch` の入れ子で書く。
- `disjoint` のアームは、どれも、文に入る前の状態から始まる。順によらないことは、`Hozo/Model/Disjoint.lean` で別に扱う。
- `disjoint` の二つのアームが、それぞれの `for` で、同じ `val` に集める仕様は、扱わない。
-/
namespace Hozo.Assign

inductive Stmt where
  /-- 失敗しうる呼び出し -/
  | call
  /-- `val x` を読む -/
  | use (x : Nat)
  /-- `x = 式` -/
  | put (x : Nat)
  /-- `x collect 式` -/
  | collect (x : Nat)
  /-- `throw` か、「返らない」呼び出し -/
  | stop
  | seq (a b : Stmt)
  | branch (a b : Stmt)
  | disjoint (a b : Stmt)
  /-- `for`。`inner` は、本体で宣言した `val`。`gathers` は、この `for` のすぐ外で宣言し、本体で集める `val` -/
  | each (inner gathers : Nat → Prop) (body : Stmt)
  | tryc (body handler : Stmt)

/-! ## 動かしたとき -/

inductive Slot where
  | empty | gathering | full
  deriving DecidableEq

inductive Res where
  | ok
  | thrown
  /-- 値の入っていない `val` を読んだ -/
  | unset
  /-- 値の入った `val` に、また入れたか、集めた -/
  | twice
  deriving DecidableEq

abbrev Slots := Nat → Slot

open Classical in
/-- `p` の所だけ、`a` にする -/
noncomputable def over {α : Type} (p : Nat → Prop) (a : Nat → α) (f : Nat → α) : Nat → α := fun x => if p x then a x else f x

/-- `disjoint` の後の状態。アーム `a` が変えていない所は、アーム `b` の後の値 -/
def merge {α : Type} [DecidableEq α] (before a b : Nat → α) : Nat → α := fun x => if a x = before x then b x else a x

/-- 文を動かす。`undo` は、`catch` に入るとき、`try` の中で入れた値と集めた値を、なかったことにするか -/
inductive Run (undo : Bool) : Stmt → Slots → Res → Slots → Prop
  | call {s} : Run undo .call s .ok s
  | callFail {s} : Run undo .call s .thrown s
  | use {x s} : Run undo (.use x) s (if s x = .full then .ok else .unset) s
  | put {x s} : Run undo (.put x) s (if s x = .empty then .ok else .twice) (over (· = x) (fun _ => .full) s)
  | collect {x s} : Run undo (.collect x) s (if s x = .full then .twice else .ok) (over (· = x) (fun _ => .gathering) s)
  | stop {s} : Run undo .stop s .thrown s
  | seq {a b s s' r s''} : Run undo a s .ok s' → Run undo b s' r s'' → Run undo (.seq a b) s r s''
  | seqFail {a b s r s'} : Run undo a s r s' → r ≠ .ok → Run undo (.seq a b) s r s'
  | left {a b s r s'} : Run undo a s r s' → Run undo (.branch a b) s r s'
  | right {a b s r s'} : Run undo b s r s' → Run undo (.branch a b) s r s'
  | disjoint {a b s sa r sb} : Run undo a s .ok sa → Run undo b s r sb → Run undo (.disjoint a b) s r (merge s sa sb)
  | disjointFail {a b s r sa} : Run undo a s r sa → r ≠ .ok → Run undo (.disjoint a b) s r sa
  /-- 二つのアームが、同じ `val` に入れた -/
  | disjointClash {a b s sa sb x} : Run undo a s .ok sa → Run undo b s .ok sb → s x ≠ .full → sa x = .full → sb x = .full →
      Run undo (.disjoint a b) s .twice (merge s sa sb)
  | eachDone {i g b s} : Run undo (.each i g b) s .ok (over g (fun _ => .full) s)
  | eachNext {i g b s s' r s''} : Run undo b (over i (fun _ => .empty) s) .ok s' →
      Run undo (.each i g b) (over i s s') r s'' → Run undo (.each i g b) s r s''
  | eachFail {i g b s r s'} : Run undo b (over i (fun _ => .empty) s) r s' → r ≠ .ok → Run undo (.each i g b) s r (over i s s')
  | tryOk {b h s r s'} : Run undo b s r s' → r ≠ .thrown → Run undo (.tryc b h) s r s'
  | catch {b h s s' r s''} : Run undo b s .thrown s' → Run undo h (if undo then s else s') r s'' → Run undo (.tryc b h) s r s''

/-! ## 検査（`WIRE_REQ9`、`WIRE_REQ10`、`WIRE_REQ11`、`WIRE_REQ14`） -/

inductive Mark where
  | unset | set
  /-- 分かれ道の、一部だけが入れた。もう、読めず、入れられない -/
  | partly
  deriving DecidableEq

abbrev Marks := Nat → Mark

inductive Out where
  /-- 「返らない」 -/
  | never
  | next (m : Marks)

/-- 分かれ道の合流。「返らない」道は、数えない -/
def join : Out → Out → Out
  | .never, o | o, .never => o
  | .next a, .next b => .next fun x => if a x = b x then a x else .partly

/-- 検査を通る文。`c` は、外の `for` が集めている `val`、`m` は、文の前の印 -/
inductive Check : (c : Nat → Prop) → (m : Marks) → Stmt → Out → Prop
  | call {c m} : Check c m .call (.next m)
  | use {c m x} : m x = .set → Check c m (.use x) (.next m)
  | put {c m x} : ¬ c x → m x = .unset → Check c m (.put x) (.next (over (· = x) (fun _ => .set) m))
  | collect {c m x} : c x → m x = .unset → Check c m (.collect x) (.next m)
  | stop {c m} : Check c m .stop .never
  | seq {c m a b m' o} : Check c m a (.next m') → Check c m' b o → Check c m (.seq a b) o
  | branch {c m a b o o'} : Check c m a o → Check c m b o' → Check c m (.branch a b) (join o o')
  | disjoint {c m a b ma mb} : Check c m a (.next ma) → Check c m b (.next mb) → (∀ x, ma x = m x ∨ mb x = m x) →
      Check c m (.disjoint a b) (.next (merge m ma mb))
  /-- `for` の外の `val` には、集めるだけ。集めた `val` は、`for` を抜けたら、代入が済む -/
  | each {c m i g b m'} : (∀ x, g x → m x = .unset ∧ ¬ i x ∧ ¬ c x) →
      Check (fun x => c x ∨ g x) (over i (fun _ => .unset) m) b (.next m') →
      (∀ x, ¬ i x → m' x = m x) → Check c m (.each i g b) (.next (over g (fun _ => .set) m))
  /-- `catch` は、`try` の前の印から始める -/
  | tryc {c m b h t o} : Check c m b (.next t) → Check c m h o → Check c m (.tryc b h) (join (.next t) o)

end Hozo.Assign
