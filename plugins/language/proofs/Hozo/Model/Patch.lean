/-!
Web IDE の書き戻し（`hozo.ide.core.patch`）。

言語との違い: 位置は、行と桁でなく、先頭からの文字数で表す。ファイルは一つ。
-/
namespace Hozo.Patch

/-- `SourcePatch`。`start` から `stop` の手前までを、`text` に置き換える -/
structure Patch (Char : Type) where
  start : Nat
  stop : Nat
  text : List Char

variable {Char : Type}

def Patch.In (p : Patch Char) (source : List Char) : Prop :=
  p.start ≤ p.stop ∧ p.stop ≤ source.length

def Patch.apply (p : Patch Char) (source : List Char) : List Char :=
  source.take p.start ++ p.text ++ source.drop p.stop

/-- `q` を当てた後のファイルでの、`p` の位置 -/
def Patch.after (p q : Patch Char) : Patch Char :=
  if q.stop ≤ p.start then
    { p with
      start := p.start - q.stop + (q.start + q.text.length)
      stop := p.stop - q.stop + (q.start + q.text.length) }
  else p

/-- `p` は `q` の前にあり、重ならない。同じ位置への二つの挿入は、含まない -/
def Before (p q : Patch Char) : Prop :=
  p.stop ≤ q.start ∧ p.start < q.stop

/-- 元のファイルの位置で書いた、前から並ぶ `patches` を、すべて当てる。後ろから当てるので、前の位置はずれない -/
def applyAll (patches : List (Patch Char)) (source : List Char) : List Char :=
  patches.foldr Patch.apply source

/-- `position` から後ろを、`patches` の所だけ置き換え、間は `source` のまま写す -/
def copied (source : List Char) (position : Nat) : List (Patch Char) → List Char
  | [] => source.drop position
  | p :: rest => (source.take p.start).drop position ++ p.text ++ copied source p.stop rest

end Hozo.Patch
