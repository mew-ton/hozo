import Hozo.Model.Express

/-! 既存のアプリを、Hozo の配線で表現できるか、についての命題。 -/
namespace Hozo.Express
open Hozo.Wiring

/-- `Prog` で書ける処理は、どれも配線に書き換えられ、返す値も、例外も、状態も、元と同じ。葉と効果の中身は、そのまま使う -/
def Expressible : Prop :=
  ∀ (D : Decls) (p : Prog D) (last : Nat) (ρ : Env D) (σ : Store D),
    let r := runApp p last ρ σ
    runOp (D := withReturn D) (opBody p last) last ρ σ = (r.1.mapError (fun q => (some q.1, q.2)), r.2)

/--
外が「まだある」と言う間、取り出し続ける処理（`while (more()) pull();`）は、配線に書けない。
葉、分類、並びの中身をどう選んでも、件数によらず空にできる配線は、ない
-/
def DrainNotExpressible : Prop :=
  ∀ Leaf Cls Case Exc leaf classify elems ofList,
    let D := queue Leaf Cls Case Exc leaf classify elems ofList
    ¬ ∃ (s : Stmt D) (ρ : Env D), ∀ k : Nat, (eval s ρ (fun _ _ => k)).2 = fun _ _ => (0 : Nat)

end Hozo.Express
