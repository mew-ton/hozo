import Hozo.Claims.Table

namespace Hozo.Table

variable {State Out : Type}

theorem meets_congr {f g : Nat → Bool} {tests : List (Nat × Bool)}
    (same : ∀ t ∈ tests, f t.1 = g t.1) : meets f tests = meets g tests := by
  induction tests with
  | nil => rfl
  | cons t rest ih =>
    simp only [meets, List.all_cons] at ih ⊢
    rw [same t (by simp), ih fun t mem => same t (by simp [mem])]

theorem tests_table : ∀ (f : Flow), ∀ row ∈ f.table, ∀ t ∈ row.tests, f.Tests t.1
  | .done _, row, mem, t, tested => by
    simp only [Flow.table, List.mem_singleton] at mem; subst mem; simp at tested
  | .act _ next, row, mem, t, tested => by
    simp only [Flow.table, List.mem_map] at mem
    obtain ⟨before, mem, rfl⟩ := mem
    exact tests_table next before mem t tested
  | .branch c yes no, row, mem, t, tested => by
    simp only [Flow.table, List.mem_append, List.mem_map] at mem
    rcases mem with ⟨before, mem, rfl⟩ | ⟨before, mem, rfl⟩ <;>
      rcases List.mem_cons.mp tested with rfl | tested
    · exact .inl rfl
    · exact .inr (.inl (tests_table yes before mem t tested))
    · exact .inl rfl
    · exact .inr (.inr (tests_table no before mem t tested))

theorem sameAsTable : SameAsTable := by
  intro State w f
  induction f with
  | done => intro _ s; simp [Answers, Flow.table, Flow.run, meets]
  | act e next ih =>
    intro ⟨still, steady⟩ s
    obtain ⟨⟨row, mem, hit⟩, all⟩ := ih steady (w.step e s)
    have same : ∀ row ∈ next.table, meets (w.holds (w.step e s)) row.tests = meets (w.holds s) row.tests :=
      fun row mem => meets_congr fun t tested => still _ (tests_table next row mem t tested) s
    refine ⟨⟨_, List.mem_map.mpr ⟨row, mem, rfl⟩, by simpa [same row mem] using hit⟩, ?_⟩
    intro after memAfter hits
    obtain ⟨before, mem, rfl⟩ := List.mem_map.mp memAfter
    have := all before mem (by rw [same before mem]; exact hits)
    simp only [Flow.run, this]
  | branch c yes no yesIh noIh =>
    intro ⟨yesSteady, noSteady⟩ s
    cases value : w.holds s c
    · obtain ⟨⟨row, mem, hit⟩, all⟩ := noIh noSteady s
      refine ⟨⟨_, List.mem_append_right _ (List.mem_map.mpr ⟨row, mem, rfl⟩), ?_⟩, ?_⟩
      · simpa [meets, value] using hit
      · intro after memAfter hits
        simp only [Flow.table, List.mem_append, List.mem_map] at memAfter
        rcases memAfter with ⟨before, mem, rfl⟩ | ⟨before, mem, rfl⟩
        · simp [meets, value] at hits
        · simp only [Flow.run, value]
          exact all before mem (by simpa [meets, value] using hits)
    · obtain ⟨⟨row, mem, hit⟩, all⟩ := yesIh yesSteady s
      refine ⟨⟨_, List.mem_append_left _ (List.mem_map.mpr ⟨row, mem, rfl⟩), ?_⟩, ?_⟩
      · simpa [meets, value] using hit
      · intro after memAfter hits
        simp only [Flow.table, List.mem_append, List.mem_map] at memAfter
        rcases memAfter with ⟨before, mem, rfl⟩ | ⟨before, mem, rfl⟩
        · simp only [Flow.run, value]
          exact all before mem (by simpa [meets, value] using hits)
        · simp [meets, value] at hits

theorem staleBreaks : StaleBreaks := by
  refine ⟨⟨fun s _ => s.1, fun _ s => (s.2, s.2)⟩, .act 0 (.branch 0 (.done 1) (.done 2)), ?_⟩
  intro ⟨rows, answers⟩
  obtain ⟨⟨row, mem, hit⟩, all⟩ := answers (true, true)
  have one := all row mem hit
  have two := (answers (true, false)).2 row mem hit
  rw [one] at two
  exact absurd two (by decide)

theorem run_acts (w : World State) (effects : List Nat) (out : Nat) (s : State) :
    (Flow.acts effects out).run w s = (effects, out) := by
  induction effects generalizing s with
  | nil => rfl
  | cons e rest ih =>
    have := ih (w.step e s)
    simp only [Flow.acts, List.foldr_cons, Flow.run] at this ⊢
    rw [this]

theorem run_when (w : World State) (yes no : Flow) (tests : List (Nat × Bool)) (s : State) :
    (Flow.when yes no tests).run w s =
      if meets (w.holds s) tests then yes.run w s else no.run w s := by
  induction tests with
  | nil => simp [Flow.when, meets]
  | cons t rest ih =>
    obtain ⟨c, value⟩ := t
    cases value <;> cases now : w.holds s c <;>
      simp only [Flow.when, Flow.run, meets, List.all_cons, now] at ih ⊢ <;>
      first | exact ih | rfl

theorem sameAsWiring : SameAsWiring := by
  intro State w rows last s out ⟨⟨row, mem, hit⟩, all⟩
  induction rows with
  | nil => cases mem
  | cons first rest ih =>
    show (Flow.when _ (wiring rest last) first.tests).run w s = out
    rw [run_when, run_acts]
    split
    · next hits => exact all first (by simp) hits
    · next misses =>
      rcases List.mem_cons.mp mem with rfl | mem
      · exact absurd hit misses
      · exact ih mem fun row mem => all row (by simp [mem])

theorem separated : Separated := by
  intro Out Part part rows facts out ⟨⟨row, mem, hit⟩, all⟩
  refine ⟨⟨_, List.mem_map.mpr ⟨row, mem, rfl⟩, hit⟩, ?_⟩
  intro after memAfter hits
  obtain ⟨before, mem, rfl⟩ := List.mem_map.mp memAfter
  exact congrArg part (all before mem hits)

theorem irrelevant : Irrelevant := by
  intro Out rows c answer single answers free facts
  obtain ⟨⟨row, mem, hit⟩, _⟩ := answers facts
  refine ⟨⟨_, List.mem_map.mpr ⟨row, mem, rfl⟩, ?_⟩, ?_⟩
  · simp only [meets, List.all_eq_true] at hit ⊢
    exact fun t tested => hit t (List.mem_filter.mp tested).1
  intro after memAfter hits
  obtain ⟨before, mem, rfl⟩ := List.mem_map.mp memAfter
  let value := decide ((c, true) ∈ before.tests)
  rw [← free facts value]
  refine (answers _).2 before mem ?_
  simp only [meets, List.all_eq_true, List.mem_filter] at hits ⊢
  intro ⟨d, wanted⟩ tested
  by_cases same : d = c
  · subst same
    have := single before mem
    cases wanted <;> simp_all [change, value]
  · simpa [change, same] using hits (d, wanted) ⟨tested, by simp [same]⟩

theorem extracted : Extracted := by
  intro facts c group rest same
  simp only [meets, List.all_cons, List.all_append] at same ⊢
  simp [same]

end Hozo.Table
