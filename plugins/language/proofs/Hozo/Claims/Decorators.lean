import Hozo.Model.Decorators

/-! デコレータについての命題。見出しの番号は、issue #878 の命題の ID。 -/
namespace Hozo.Wiring

/-! ## C-2 例外 -/

/-- 本体のないデコレータを重ねても、計算した例外のほかは、投げない -/
def DecoratedThrowsSound : Prop :=
  ∀ (D : Decls), ThrowsHonest D → ∀ (s : Stmt D) (ds : List (Deco D)), (∀ d ∈ ds, d.Honest) →
    ∀ ρ σ e v, (wrap ds (eval s) ρ σ).1 = .error (e, v) → wrapThrows ds (Throws s) e

/-! ## C-6 書く順によらない計算と、動くときの順 -/

/-- 差を合わせる計算は、デコレータを書く順によらない -/
def MergedOrderFree : Prop :=
  (∀ (D : Decls) (ds ds' : List (Deco D)), ds.Perm ds' → ∀ E e, merged ds E e ↔ merged ds' E e)
  ∧ ∀ (cs cs' : List (Option St)), cs.Perm cs' → ∀ own r, MergedState own cs r ↔ MergedState own cs' r

/--
差を合わせる計算が、どの順に書いても、投げうる例外を漏らさないのは、次のとき、かつ、そのときだけ:
元の型の例外を、あるデコレータが除くなら、ほかのデコレータは、それを足さない
-/
def MergedSoundIff : Prop :=
  ∀ (D : Decls) (ds : List (Deco D)) (E : D.Exc → Prop),
    (∀ ds', ds.Perm ds' → ∀ e, wrapThrows ds' E e → merged ds E e)
    ↔ ∀ e, E e → (∃ d ∈ ds, d.Removes e) → ∀ d ∈ ds, ¬ d.adds e

/--
その条件がないと、型にない例外が出る。内のデコレータが `e` を受け、外のデコレータが、同じ `e` を投げる。
差を合わせた型には `e` がないのに、op は `e` で終わる
-/
def ReaddBreaks : Prop :=
  ∃ (D : Decls) (s : Stmt D) (inner outer : Deco D) (e : D.Exc) (ρ : Env D) (σ : Store D),
    ThrowsHonest D ∧ inner.Honest ∧ outer.Honest ∧ inner.catches e ∧ outer.adds e
    ∧ (wrap [inner, outer] (eval s) ρ σ).1 = .error (e, ρ 0) ∧ ¬ merged [inner, outer] (Throws s) e

end Hozo.Wiring
