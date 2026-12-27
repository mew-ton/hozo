import Hozo.Model.Patch

/-! E-2 Web IDE の書き戻し。見出しの番号は、issue #878 の命題の ID。 -/
namespace Hozo.Patch

/-- 重ならない `SourcePatch[]` を当てても、その外の文字は、すべて元のまま、元の順で残る -/
def Kept : Prop :=
  ∀ {Char : Type} (source : List Char) (patches : List (Patch Char)),
    (∀ p ∈ patches, p.In source) → patches.Pairwise Before →
      applyAll patches source = copied source 0 patches

/-- 重ならない二つの `SourcePatch` は、どちらを先に当てても、同じ結果になる -/
def AnyOrder : Prop :=
  ∀ {Char : Type} (source : List Char) (p q : Patch Char), p.In source → q.In source → Before p q →
    (q.after p).apply (p.apply source) = (p.after q).apply (q.apply source)

end Hozo.Patch
