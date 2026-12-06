package rustlang

import "testing"

// TestNames は、名前の写し方（plugins/rust/spec/rust.hozo の Requirement.RUST_REQ3）のうち、基底のテスト（plugins/rust/internal/rustbase の
// nameForms）が見ない、口と継ぎ目と相乗りの名前。
func TestNames(t *testing.T) {
	for ns, want := range map[string][2]string{
		"store":      {"StoreOps", "store"},
		"shop.admin": {"ShopAdminOps", "shop_admin"},
		"type":       {"TypeOps", "type_"},
		"_1":         {"_1Ops", "_1"},
		"HTTPApi":    {"HttpApiOps", "http_api"},
	} {
		trait, param := DepName(ns)
		if trait != want[0] || param != want[1] {
			t.Errorf("DepName(%q) = %q, %q; want %q, %q", ns, trait, param, want[0], want[1])
		}
	}
	if got := SeamMethod("server.login", "rate.limited"); got != "login_rate_limited" {
		t.Errorf("SeamMethod = %q", got)
	}
	if got := BodyMethod("server.login"); got != "login_body" {
		t.Errorf("BodyMethod = %q", got)
	}
	if got := ClassifyFunc("shop.WarrantyKind"); got != "classify_warranty_kind" {
		t.Errorf("ClassifyFunc = %q", got)
	}
	if got := CasesName("crate::shop::WarrantyKind"); got != "crate::shop::WarrantyKindCases" {
		t.Errorf("CasesName = %q", got)
	}
	if got := CheckedUnitName("pay._1"); got != "Checked1State" {
		t.Errorf("CheckedUnitName = %q", got)
	}
	if got := PiggybackModule("rust-http"); got != "rust_http" {
		t.Errorf("PiggybackModule = %q", got)
	}
	if !IsKeyword("gen") || IsKeyword("types") || !IsPrelude("Result") || IsPrelude("Impl") {
		t.Error("IsKeyword か IsPrelude が、一覧と違う")
	}
}
