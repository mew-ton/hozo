import Hozo.Model.Wiring

/-!
既存のアプリの処理の形と、配線への書き換え。

既存のアプリの側にあって、配線にないもののうち、**途中の `return`**（`for` や `try` の中を含む）を持つ。
持たないもの: 前の回の値を、次の回が使うローカル変数、件数の決まらない繰り返し、`finally`、並行処理、コールバック。
-/
namespace Hozo.Express
open Hozo.Wiring

/-- 既存のアプリの処理。`ret` のほかは、配線の文と同じ意味 -/
inductive Prog (D : Decls) where
  | skip
  | seq (a b : Prog D)
  | leaf (x : Nat) (l : D.Leaf) (args : List Nat)
  | read (x : Nat) (r : D.Read)
  | eff (f : D.Eff) (args : List Nat)
  | throw (e : D.Exc) (x : Nat)
  /-- どこに書いても、処理の全体を終える -/
  | ret (x : Nat)
  | branch (c : D.Cls) (x : Nat) (arms : D.Case → Prog D)
  | each (x xs y ys : Nat) (body : Prog D)
  | tryc (body : Prog D) (x : Nat) (handler : D.Exc → Prog D)

/-- 途中で終わる理由 -/
inductive Stop (D : Decls) where
  | returned (v : D.Val)
  | raised (e : D.Exc) (v : D.Val)

variable {D : Decls}

def exec : Prog D → Env D → Store D → Except (Stop D) (Env D) × Store D
  | .skip, ρ, σ => (.ok ρ, σ)
  | .seq a b, ρ, σ =>
    match exec a ρ σ with
    | (.error e, σ') => (.error e, σ')
    | (.ok ρ', σ') => exec b ρ' σ'
  | .leaf x l args, ρ, σ =>
    match D.leaf l (args.map ρ) with
    | .error (e, v) => (.error (.raised e v), σ)
    | .ok v => (.ok (ρ.set x v), σ)
  | .read x r, ρ, σ => (.ok (ρ.set x (D.read r (σ (D.reads r)))), σ)
  | .eff f args, ρ, σ =>
    match D.eff f (args.map ρ) (σ (D.writes f)) with
    | .error (e, v) => (.error (.raised e v), σ)
    | .ok rows => (.ok ρ, σ.set (D.writes f) rows)
  | .throw e x, ρ, σ => (.error (.raised e (ρ x)), σ)
  | .ret x, ρ, σ => (.error (.returned (ρ x)), σ)
  | .branch c x arms, ρ, σ => exec (arms (D.classify c (ρ x))) ρ σ
  | .each x xs y ys body, ρ, σ =>
    match loop (fun v σ => pick y (exec body (ρ.set x v) σ)) (D.elems (ρ xs)) σ with
    | (.error e, σ') => (.error e, σ')
    | (.ok vs, σ') => (.ok (ρ.set ys (D.ofList vs)), σ')
  | .tryc body x handler, ρ, σ =>
    match exec body ρ σ with
    | (.error (.raised e v), σ') => exec (handler e) (ρ.set x v) σ'
    | r => r

/-- 処理の全体。`return` に当たらずに終われば、`last` の値を返す -/
def runApp (p : Prog D) (last : Nat) (ρ : Env D) (σ : Store D) : Except (D.Exc × D.Val) D.Val × Store D :=
  match exec p ρ σ with
  | (.ok ρ', σ') => (.ok (ρ' last), σ')
  | (.error (.returned v), σ') => (.ok v, σ')
  | (.error (.raised e v), σ') => (.error (e, v), σ')

/-- 元の宣言に、`return` の代わりの例外を一つ足す（`none`）。葉と効果の中身は、変えない -/
def withReturn (D : Decls) : Decls :=
  { D with
    Exc := Option D.Exc
    leafThrows := fun l e => ∃ e', e = some e' ∧ D.leafThrows l e'
    effThrows := fun f e => ∃ e', e = some e' ∧ D.effThrows f e'
    leaf := fun l args => (D.leaf l args).mapError (fun p => (some p.1, p.2))
    eff := fun f args rows => (D.eff f args rows).mapError (fun p => (some p.1, p.2)) }

/-- 配線への書き換え。`return` は、足した例外を投げる -/
def toWiring : Prog D → Stmt (withReturn D)
  | .skip => .skip
  | .seq a b => .seq (toWiring a) (toWiring b)
  | .leaf x l args => .leaf x l args
  | .read x r => .read x r
  | .eff f args => .eff f args
  | .throw e x => .throw (some e) x
  | .ret x => .throw none x
  | .branch c x arms => .branch c x (fun k => toWiring (arms k))
  | .each x xs y ys body => .each x xs y ys (toWiring body)
  | .tryc body x handler => .tryc (toWiring body) x (fun
      | none => .throw none x
      | some e => toWiring (handler e))

/-- op の本体: 全体を `try` で囲み、足した例外を受けて、値を `last` に入れる -/
def opBody (p : Prog D) (last : Nat) : Stmt (withReturn D) :=
  .tryc (.seq (toWiring p) (.throw none last)) last (fun
    | none => .skip
    | some e => .throw (some e) last)

/-- op を動かし、`last` の値を返す -/
def runOp (s : Stmt D) (last : Nat) (ρ : Env D) (σ : Store D) : Except (D.Exc × D.Val) D.Val × Store D :=
  match eval s ρ σ with
  | (.ok ρ', σ') => (.ok (ρ' last), σ')
  | (.error e, σ') => (.error e, σ')

/-! ## 外が「まだある」と言う間、続ける処理 -/

/-- 残りの件数だけを持つ、外の待ち行列。読めるのは「まだあるか」だけで、件数は読めない。葉と分類は、何でもよい -/
def queue (Leaf Cls Case Exc : Type) (leaf : Leaf → List Nat → Except (Exc × Nat) Nat)
    (classify : Cls → Nat → Case) (elems : Nat → List Nat) (ofList : List Nat → Nat) : Decls where
  Ns := Unit
  State := Unit
  Row := Unit
  Val := Nat
  Leaf := Leaf
  Read := Unit
  Eff := Unit
  Cls := Cls
  Case := Case
  Exc := Exc
  owner _ := ()
  reads _ := ()
  writes _ := ()
  leafThrows _ _ := True
  effThrows _ _ := False
  unit := 0
  leaf := leaf
  read _ rows := if rows () = 0 then 0 else 1
  eff _ _ rows := .ok (fun _ => rows () - 1)
  classify := classify
  elems := elems
  ofList := ofList

end Hozo.Express
