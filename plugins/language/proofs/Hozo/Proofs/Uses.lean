import Hozo.Claims.Uses

namespace Hozo.Uses

theorem homed : Homed := by
  intro inside types uses home counted homes T mem n writes
  suffices ∀ T n, Writes inside T n → (∀ m, T.Names m → uses m) → uses n from
    homes n (this T n writes (counted.direct T mem))
  intro T n writes
  induction writes with
  | self names => exact fun all => all _ names
  | part names mem _ ih => exact fun all => ih (counted.within _ (all _ names) _ mem)

end Hozo.Uses
