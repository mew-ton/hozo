import Hozo.Model.Wiring

/-! 配線についての命題: 人が書く中身が宣言を守る限り、配線は、宣言の外のことをしない。 -/
namespace Hozo.Wiring

/-- 計算した例外のほかは、投げない -/
def ThrowsSound : Prop :=
  ∀ (D : Decls), ThrowsHonest D → ∀ (s : Stmt D) ρ σ e v,
    (eval s ρ σ).1 = .error (e, v) → Throws s e

/-- 名前空間 `N` の op を呼ばなければ、`N` の状態は変わらない -/
def OnlyOwnerWrites : Prop :=
  ∀ (D : Decls) (N n : D.Ns) (s : Stmt D), OwnOnly n s → n ≠ N → ¬ Enters N s →
    ∀ ρ σ t, D.owner t = N → (eval s ρ σ).2 t = σ t

/-- 名前空間 `N` の op を呼ばなければ、`N` の状態がどう違っても、結果と、ほかの状態は同じ -/
def OnlyOwnerReads : Prop :=
  ∀ (D : Decls) (N n : D.Ns) (s : Stmt D), OwnOnly n s → n ≠ N → ¬ Enters N s →
    ∀ ρ σ τ, (∀ t, D.owner t ≠ N → σ t = τ t) →
      (eval s ρ σ).1 = (eval s ρ τ).1 ∧ ∀ t, D.owner t ≠ N → (eval s ρ σ).2 t = (eval s ρ τ).2 t

/-- 行のケースは、本体が起こしうる効果の、宣言した遷移のほかに、進まない -/
def OnlyDeclaredMoves : Prop :=
  ∀ (D : Decls) (K : Type) (kind : D.Val → K) (moves : D.Eff → K → K → Prop), MovesHonest D kind moves →
    ∀ (s : Stmt D) ρ σ t r,
      Path (fun a b => ∃ f, Uses s f ∧ D.writes f = t ∧ moves f a b) (kind (σ t r)) (kind ((eval s ρ σ).2 t r))

/-- 注文のケース -/
inductive Life | draft | placed | cancelled

/-- `place(order: Order on Life.Draft): effects orders.put as Life.Placed` が、**渡した値だけ**を見て書くもの -/
def placeByValue (order : Life) (stored : Life) : Life :=
  match order with
  | .draft => .placed
  | _ => stored

/-- `place` が宣言した遷移 -/
def declaredPlace (before after : Life) : Prop := before = .draft ∧ after = .placed

/-- 渡した値だけを見る効果は、宣言した遷移（下書き → 確定）を守らない: 取り消した行を、確定にする -/
def StaleValueBreaks : Prop :=
  ∃ order stored, order = Life.draft ∧ placeByValue order stored ≠ stored
    ∧ ¬ declaredPlace stored (placeByValue order stored)

end Hozo.Wiring
