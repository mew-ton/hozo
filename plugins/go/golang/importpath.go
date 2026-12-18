package golang

import (
	"errors"
	"fmt"
	"path"
	"path/filepath"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// ErrNoModule は設定に Go モジュール名（option module）がないエラー（GO_REQ22）。
var ErrNoModule = errors.New("no Go module name in the options")

// ModuleOf は cfg.Options[cfg.Base]["module"] を返す（go.mod は読まない。未設定時は ErrNoModule: GO_REQ22）。
func ModuleOf(cfg ir.NamespaceConfig) (string, error) {
	v, written := cfg.Options[cfg.Base]["module"]
	if !written {
		return "", fmt.Errorf("%w: [options.%s] に module がない", ErrNoModule, cfg.Base)
	}
	s, isString := v.(string)
	if !isString || s == "" {
		return "", fmt.Errorf("%w: [options.%s] の module が、空でない文字列でない（%v）", ErrNoModule, cfg.Base, v)
	}
	return s, nil
}

// ImportPath は module とプロジェクトルート相対の dir から Go import パスを組み立てる（GO_REQ2）。
func ImportPath(module, dir string) string {
	dir = path.Clean(filepath.ToSlash(dir))
	if dir == "." || dir == "" || dir == "/" {
		return module
	}
	return module + "/" + dir
}
