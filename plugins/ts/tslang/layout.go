package tslang

import (
	"errors"
	"fmt"
	"path"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// ErrNoHome は、名前空間の型の定義元の出力が、見つからないこと。
var ErrNoHome = errors.New("型の定義元の出力がない")

// Home は、名前空間の型の定義元の出力（TS_REQ2）。
type Home struct {
	// Dir は、出力のディレクトリ（読む側のルートからの相対パス）。
	Dir string
	// Config は、その単位の設定。
	Config ir.NamespaceConfig
}

// HomeOf は、view の単位から見た、名前空間 namespace の型の定義元: 自分の単位、なければ同じベースの最初の単位、
// それもなければ、語彙の持ち主の、同じベースの最初の単位（TS_REQ2）。
func HomeOf(view *ir.View, namespace string) (*Home, error) {
	list := view.Namespaces[namespace]
	for _, c := range list {
		if c.Index == view.Config.Index {
			return &Home{Dir: clean(c.Dir), Config: c}, nil
		}
	}
	for _, c := range list {
		if c.Base == view.Config.Base {
			return &Home{Dir: clean(c.Dir), Config: c}, nil
		}
	}
	for _, o := range view.Program.VocabularyOwners {
		for _, c := range o.Namespaces[namespace] {
			if c.Base == view.Config.Base {
				return &Home{Dir: path.Join(clean(o.Dir), clean(c.Dir)), Config: c}, nil
			}
		}
	}
	return nil, fmt.Errorf("%w: 名前空間 %s", ErrNoHome, namespace)
}

// Import は、ディレクトリ from の types.ts から、ディレクトリ to の types.ts を引く、相対パス（TS_REQ2）。
func Import(from, to string) string {
	f := split(clean(from))
	t := split(clean(to))
	i := 0
	for i < len(f) && i < len(t) && f[i] == t[i] {
		i++
	}
	var parts []string
	for range f[i:] {
		parts = append(parts, "..")
	}
	parts = append(parts, t[i:]...)
	parts = append(parts, strings.TrimSuffix(TypesFile, ".ts")+".js")
	p := strings.Join(parts, "/")
	if !strings.HasPrefix(p, "..") {
		p = "./" + p
	}
	return p
}

func clean(p string) string { return path.Clean(strings.ReplaceAll(p, "\\", "/")) }

func split(p string) []string {
	if p == "." || p == "" {
		return nil
	}
	return strings.Split(p, "/")
}
