import Lean
import Proofs

open Lean Elab Command in
/-- 定理があり、`sorry` を使っていない -/
def checkProved (n : Name) : CommandElabM Unit := do
  unless (← getEnv).contains n do
    throwError "{n}: 定理がない"
  if (← liftCoreM (collectAxioms n)).contains ``sorryAx then
    throwError "{n}: 証明が終わっていない"

-- shipping.Requirement.STOCK_1
run_cmd checkProved `Proofs.picked_stays

-- shipping.Gathered
example := (Proofs.gathered_exactlyOne : shipping.Gathered.ExactlyOne _)
run_cmd checkProved `Proofs.gathered_exactlyOne
