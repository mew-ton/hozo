package tslang

import "testing"

func TestOpsNames(t *testing.T) {
	for _, c := range []struct{ got, want string }{
		{StateIface("app.users"), "UsersState"},
		{StateIface("app._rows"), "_rowsState"},
		{CallsIface("app.checkout"), "CheckoutCalls"},
		{NamespaceIface("shop.admin"), "ShopAdminOps"},
		{DepsKey("store"), "store"},
		{DepsKey("shop.admin"), `"shop.admin"`},
		{BuiltinMethod("app.orders", "post"), "ordersPost"},
		{ParamName("in"), "in_"},
		{ParamName("item"), "item"},
	} {
		if c.got != c.want {
			t.Errorf("%q, want %q", c.got, c.want)
		}
	}
}
