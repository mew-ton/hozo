// 生成したコードの振る舞いのテスト（CONTRIBUTING.md「単体テスト」の `plugins/go`）: 呼び出しに付けた本体のある層が、書いた順に外から
// 動き、包んだ関数の呼び出しが、内の層か、呼び出し先を、呼び出しの引数のまま呼ぶこと、値を返す呼び出しの結果が、そのまま返ること
// （plugins/go/spec/go.hozo の Requirement.GO_REQ11 の「呼び出しに付けたとき」）。plugins/go の TestBehavior が、生成したコードの
// モジュールのルートに置いて走らせる。
package behavior

import (
	"context"
	"errors"
	"reflect"
	"testing"

	"example.com/app/gen/gate"
	"example.com/app/gen/shop"
)

// log は、呼ばれた順。
type log struct{ lines []string }

func (l *log) note(s string) { l.lines = append(l.lines, s) }

// shopLeaves は、shop の、人が書く葉。
type shopLeaves struct{ l *log }

func (x shopLeaves) Mark(_ context.Context, text string) error {
	x.l.note("mark " + text)
	return nil
}
func (x shopLeaves) Lookup(_ context.Context, id string) (shop.Item, error) {
	x.l.note("lookup " + id)
	return shop.Item{Id: id + "!"}, nil
}
func (x shopLeaves) Ring(context.Context) error {
	x.l.note("ring")
	return nil
}

// gateLeaves は、gate の、人が書く葉。
type gateLeaves struct{ l *log }

func (x gateLeaves) Ping(context.Context) error {
	x.l.note("ping")
	return nil
}
func (x gateLeaves) Log(context.Context) error {
	x.l.note("log")
	return nil
}

func TestCallLayers(t *testing.T) {
	ctx := context.Background()
	l := &log{}
	ops := shop.New(shopLeaves{l}, gate.New(gateLeaves{l}))
	item, err := ops.Find(ctx, "x")
	if err != nil || item.Id != "x!" {
		t.Fatalf("Find: got %+v, %v", item, err)
	}
	want := []string{"ring", "lookup x", "mark after", "mark before", "mark t", "ring", "ring", "log", "ping", "mark before", "ring", "ring"}
	if !reflect.DeepEqual(l.lines, want) {
		t.Errorf("Find が呼んだ順:\n  got  %q\n  want %q", l.lines, want)
	}
	l.lines = nil
	err = ops.Stop(ctx)
	var gone shop.Gone
	if !errors.As(err, &gone) {
		t.Fatalf("Stop: got %v, want shop.Gone", err)
	}
	want = []string{"mark before", "ring", "mark before"}
	if !reflect.DeepEqual(l.lines, want) {
		t.Errorf("Stop が呼んだ順:\n  got  %q\n  want %q", l.lines, want)
	}
}
