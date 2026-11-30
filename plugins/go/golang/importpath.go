package golang

import (
	"errors"
	"fmt"
	"path"
	"path/filepath"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// ErrNoModule は、出力の設定に、Go のモジュールの名前（基底へのオプション module）がないこと。基底のプラグインは GO_REQ22 にする
// （plugins/go/spec/go.hozo の Requirement.GO_REQ22）。
var ErrNoModule = errors.New("no Go module name in the options")

// ModuleOf は、出力の設定 cfg の、Go のモジュールの名前（plugins/go/hozo-plugin.tomlのオプション module:
// cfg.Options[cfg.Base]["module"]）。書かれていない、文字列でない、空なら ErrNoModule を包んだ誤り（GO_REQ22）。
// ファイル（go.mod）は、読まない（決定 LANG_ADR64）。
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

// ImportPath は、モジュール module の、ディレクトリ dir（プロジェクトのルートからの相対パス。出力先 Dir(U, N) か、その下）に置く
// パッケージの import パス（plugins/go/spec/go.hozo の Requirement.GO_REQ2 の「パッケージと import パス」）: module に、dir を `/` でつないだもの。dir がルート
// そのもの（"."、""）なら module。モジュールのルートは、プロジェクトのルート。
func ImportPath(module, dir string) string {
	dir = path.Clean(filepath.ToSlash(dir))
	if dir == "." || dir == "" || dir == "/" {
		return module
	}
	return module + "/" + dir
}
