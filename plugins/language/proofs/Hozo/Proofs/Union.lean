import Hozo.Claims.Union

namespace Hozo.Union

theorem roundTrip : RoundTrip := by
  intro L arms tag ⟨lits, models⟩ i a j ha w n
  match a, j, w with
  | .lit l, _, rfl => exact ⟨fun h => lits _ _ _ h ha, fun h => h ▸ ha⟩
  | .model fs, .object o, ⟨wl, wr, wk⟩ =>
    match tag, models with
    | some k, ⟨has, one⟩ =>
      obtain ⟨l, hl⟩ := has i fs ha
      constructor
      · rintro ⟨gs, l', hg, hl', e⟩
        have := (wl k l hl).symm.trans e
        cases this
        exact one _ _ _ _ _ hg ha hl' hl
      · rintro rfl
        exact ⟨fs, l, ha, hl, wl k l hl⟩
    | none, own =>
      constructor
      · rintro ⟨k, ⟨_, only⟩, e⟩
        obtain ⟨t, ht⟩ := wk k e
        exact (only _ _ _ ha ht).symm
      · rintro rfl
        obtain ⟨k, o'⟩ := own n fs ha
        obtain ⟨gs, t, hg, ht, nt⟩ := o'.1
        cases Option.some.inj (ha.symm.trans hg)
        exact ⟨k, o', wr k t ht nt⟩

end Hozo.Union
