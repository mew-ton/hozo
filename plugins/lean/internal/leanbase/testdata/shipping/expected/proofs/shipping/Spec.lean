namespace shipping

abbrev Sku := String

structure Item where
  sku : Sku
  gathered : Bool

structure Shipment where
  id : String
  items : List Item
  note : Option String
  first : Option Item

inductive Gathered | Complete | Awaiting

def Gathered.ExactlyOne (is : Gathered → Shipment → Bool) : Prop :=
  ∀ v, ∃ c, is c v ∧ ∀ c', is c' v → c' = c

end shipping
