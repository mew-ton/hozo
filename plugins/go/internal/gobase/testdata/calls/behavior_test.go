// 生成したコードの振る舞いのテスト（CONTRIBUTING.md「プラグインの統合テスト」の `plugins/go`）: calls の op（plugins/go/spec/go.hozo の
// Requirement.GO_REQ7 の「calls の op」）と、その単体テストの口（Requirement.GO_REQ12 の「葉の op」の、calls の op の <Op>Case）。
// Ops を通すと、葉の中身が受け取る口が、calls に書いた相手（同じ名前空間の op、read、効果、組み込みの効果、別の名前空間の op）を、
// 配線と同じに呼ぶこと。RunLeaves は、ケースの口を、そのまま中身に渡すこと（ほかの op、状態の単位、別の名前空間を通らない）。
// plugins/go の TestRequirements が、生成したコードのモジュールのルートに置いて走らせる。
package behavior

import (
	"context"
	"errors"
	"reflect"
	"testing"

	"example.com/app/gen/app"
	"example.com/app/gen/app/apptest"
)

// leaves は app.Leaves の実装。中身は、口からだけ、相手を呼ぶ。
type leaves struct{}

func (leaves) PriceOf(_ context.Context, order app.Order) (int64, error) { return order.Total * 2, nil }

// Checkout は、値段を決め、同じ番号の注文があれば Invalid。なければ、足して、請求する。
func (leaves) Checkout(ctx context.Context, calls app.CheckoutCalls, order app.Order) (app.Order, error) {
	price, err := calls.PriceOf(ctx, order)
	if err != nil {
		return app.Order{}, err
	}
	found, err := calls.OrderById(ctx, order.Id)
	if err != nil {
		return app.Order{}, err
	}
	if found != nil {
		return app.Order{}, app.Invalid{}
	}
	order.Total = price
	if err := calls.AddOrder(ctx, order); err != nil {
		return app.Order{}, err
	}
	if err := calls.OrdersPost(ctx, order); err != nil {
		return app.Order{}, err
	}
	receipt, err := calls.Charge(ctx, price)
	if err != nil {
		return app.Order{}, err
	}
	order.Id = receipt
	return order, nil
}

// Retry は、請求を times 回やり直す。
func (leaves) Retry(ctx context.Context, calls app.RetryCalls, times int64) error {
	for i := int64(0); i < times; i++ {
		if _, err := calls.Charge(ctx, i); err != nil {
			return err
		}
	}
	return nil
}

// Batch は、口から、Calls 回、請求する（名前が Calls の引数は、口 calls と別のもの）。
func (leaves) Batch(ctx context.Context, calls app.BatchCalls, Calls int64) error {
	for i := int64(0); i < Calls; i++ {
		if _, err := calls.Charge(ctx, i); err != nil {
			return err
		}
	}
	return nil
}

// Settle は、単位の対象でない calls の op: 口を取らない、ふつうの葉。
func (leaves) Settle(_ context.Context, order app.Order) (string, error) {
	return "settled-" + order.Id, nil
}

// TestCallsThroughOps は、Ops の calls の op が、葉の中身に口を渡し、口のメソッドが、calls に書いた相手を呼ぶこと:
// 同じ名前空間の op は Ops を通って葉に、read と効果と組み込みの効果は状態の単位に、別の名前空間の op は BillingOps に行く。
func TestCallsThroughOps(t *testing.T) {
	var f apptest.Fakes
	f.Billing.Charge.Returns("r-1")
	ops := apptest.NewOps(&f, leaves{})
	got, err := ops.Checkout(context.Background(), app.Order{Id: "o-1", Total: 5})
	if err != nil {
		t.Fatalf("Checkout: %v", err)
	}
	if want := (app.Order{Id: "r-1", Total: 10}); got != want {
		t.Errorf("Checkout = %+v, want %+v", got, want)
	}
	placed := app.Order{Id: "o-1", Total: 10}
	checks := []struct {
		what      string
		got, want any
	}{
		{"葉 PriceOf（Ops を通る）", f.Leaves.PriceOf.Calls, []struct{ Order app.Order }{{app.Order{Id: "o-1", Total: 5}}}},
		{"read OrderById", f.Orders.OrderById.Calls, []struct{ Id string }{{"o-1"}}},
		{"効果 AddOrder", f.Orders.AddOrder.Calls, []struct{ Order app.Order }{{placed}}},
		{"組み込みの効果 Post", f.Orders.Post.Calls, []struct{ Value app.Order }{{placed}}},
		{"別の名前空間の Charge", f.Billing.Charge.Calls, []struct{ Amount int64 }{{10}}},
		{"葉 Checkout が覚える引数（口は覚えない）", f.Leaves.Checkout.Calls, []struct{ Order app.Order }{{app.Order{Id: "o-1", Total: 5}}}},
	}
	for _, c := range checks {
		if !reflect.DeepEqual(c.got, c.want) {
			t.Errorf("%s: got %+v, want %+v", c.what, c.got, c.want)
		}
	}
}

// TestCallsExceptionPassesThrough は、口の相手が返した失敗が、そのまま、葉の中身に返ること。
func TestCallsExceptionPassesThrough(t *testing.T) {
	var f apptest.Fakes
	f.Orders.OrderById.Returns(&app.Order{Id: "o-1"})
	ops := apptest.NewOps(&f, leaves{})
	_, err := ops.Checkout(context.Background(), app.Order{Id: "o-1", Total: 5})
	var invalid app.Invalid
	if !errors.As(err, &invalid) {
		t.Fatalf("Checkout の失敗 = %v, want app.Invalid", err)
	}
	if len(f.Orders.AddOrder.Calls) != 0 || len(f.Billing.Charge.Calls) != 0 {
		t.Errorf("失敗の後の相手が呼ばれた: AddOrder %v、Charge %v", f.Orders.AddOrder.Calls, f.Billing.Charge.Calls)
	}
}

// TestRetryPassesItsOwnPort は、戻り値のない calls の op が、Ops から、自分の口と引数を渡されて呼ばれること。
func TestRetryPassesItsOwnPort(t *testing.T) {
	var f apptest.Fakes
	ops := apptest.NewOps(&f, leaves{})
	if err := ops.Retry(context.Background(), 3); err != nil {
		t.Fatalf("Retry: %v", err)
	}
	if want := []struct{ Amount int64 }{{0}, {1}, {2}}; !reflect.DeepEqual(f.Billing.Charge.Calls, want) {
		t.Errorf("Charge の呼び出し = %v, want %v", f.Billing.Charge.Calls, want)
	}
	if want := []struct{ Times int64 }{{3}}; !reflect.DeepEqual(f.Leaves.Retry.Calls, want) {
		t.Errorf("葉 Retry が覚える引数 = %v, want %v", f.Leaves.Retry.Calls, want)
	}
}

// TestOutsideCallsOpIsLeaf は、単位の対象でない calls の op が、配線から、口なしの葉として呼ばれること。
func TestOutsideCallsOpIsLeaf(t *testing.T) {
	var f apptest.Fakes
	ops := apptest.NewOps(&f, leaves{})
	got, err := ops.CloseOrder(context.Background(), app.Order{Id: "o-1"})
	if err != nil {
		t.Fatalf("CloseOrder: %v", err)
	}
	if got != "settled-o-1" {
		t.Errorf("CloseOrder = %q, want settled-o-1", got)
	}
	if want := []struct{ Order app.Order }{{app.Order{Id: "o-1"}}}; !reflect.DeepEqual(f.Leaves.Settle.Calls, want) {
		t.Errorf("葉 Settle が覚える引数 = %v, want %v", f.Leaves.Settle.Calls, want)
	}
}

// checkoutCalls は、ケースごとに書く、app.CheckoutCalls の実装: 同じ番号の注文があるかを、ケースが決める。
type checkoutCalls struct{ existing bool }

func (checkoutCalls) PriceOf(_ context.Context, order app.Order) (int64, error) {
	return order.Total, nil
}
func (c checkoutCalls) OrderById(_ context.Context, id string) (*app.Order, error) {
	if c.existing {
		return &app.Order{Id: id}, nil
	}
	return nil, nil
}
func (checkoutCalls) AddOrder(context.Context, app.Order) error     { return nil }
func (checkoutCalls) OrdersPost(context.Context, app.Order) error   { return nil }
func (checkoutCalls) Charge(context.Context, int64) (string, error) { return "paid", nil }

// retryCalls は、app.RetryCalls の実装: 呼ばれた回数を数える。
type retryCalls struct{ n *int }

func (r retryCalls) Charge(context.Context, int64) (string, error) {
	*r.n++
	return "", nil
}

// leafCases は、apptest.LeafCases の実装。
type leafCases struct{ retried, batched *int }

func (leafCases) PriceOf() apptest.PriceOfCases   { return priceOfCases{} }
func (leafCases) Checkout() apptest.CheckoutCases { return checkoutCases{} }
func (c leafCases) Retry() apptest.RetryCases     { return retryCases{c.retried} }
func (c leafCases) Batch() apptest.BatchCases     { return batchCases{c.batched} }
func (leafCases) Settle() apptest.SettleCases     { return settleCases{} }

type priceOfCases struct{}

func (priceOfCases) OK() apptest.PriceOfCase {
	return apptest.PriceOfCase{Order: app.Order{Total: 2}, Then: func(t *testing.T, got int64, _ error) {
		if got != 4 {
			t.Errorf("PriceOf = %d, want 4", got)
		}
	}}
}

type checkoutCases struct{}

func (checkoutCases) OK() apptest.CheckoutCase {
	return apptest.CheckoutCase{Calls: checkoutCalls{}, Order: app.Order{Id: "o-1", Total: 7}, Then: func(t *testing.T, got app.Order, _ error) {
		if want := (app.Order{Id: "paid", Total: 7}); got != want {
			t.Errorf("Checkout = %+v, want %+v", got, want)
		}
	}}
}

func (checkoutCases) Invalid() apptest.CheckoutCase {
	return apptest.CheckoutCase{Calls: checkoutCalls{existing: true}, Order: app.Order{Id: "o-1"}}
}

type retryCases struct{ n *int }

func (r retryCases) OK() apptest.RetryCase {
	return apptest.RetryCase{Calls: retryCalls{r.n}, Times: 2, Then: func(t *testing.T, _ error) {
		if *r.n != 2 {
			t.Errorf("Charge の回数 = %d, want 2", *r.n)
		}
	}}
}

type batchCases struct{ n *int }

// OK は、口のフィールド Calls と、引数のフィールド Calls_ を、別々に渡す。
func (b batchCases) OK() apptest.BatchCase {
	return apptest.BatchCase{Calls: retryCalls{b.n}, Calls_: 3, Then: func(t *testing.T, _ error) {
		if *b.n != 3 {
			t.Errorf("Charge の回数 = %d, want 3", *b.n)
		}
	}}
}

type settleCases struct{}

func (settleCases) OK() apptest.SettleCase {
	return apptest.SettleCase{Order: app.Order{Id: "o-2"}, Then: func(t *testing.T, got string, _ error) {
		if got != "settled-o-2" {
			t.Errorf("Settle = %q, want settled-o-2", got)
		}
	}}
}

// TestLeafCases は、RunLeaves が、calls の op のケースの口を、中身に、そのまま渡すこと: ケースが決めた相手の結果で、正常と例外の
// どちらのケースも通る。
func TestLeafCases(t *testing.T) {
	var retried, batched int
	apptest.RunLeaves(t, leaves{}, leafCases{retried: &retried, batched: &batched})
}
