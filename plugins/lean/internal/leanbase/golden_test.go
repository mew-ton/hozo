package leanbase

import (
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

func TestGolden(t *testing.T) {
	files, diags := emitViews(t, loadViews(t, "shipping"))
	for _, d := range diags {
		t.Errorf("診断 %s（%s）: %s", d.Code, ir.Val(d.At), d.Message)
	}
	compareTree(t, "shipping", files)
}
