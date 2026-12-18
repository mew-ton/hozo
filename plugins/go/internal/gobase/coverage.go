package gobase

import (
	"fmt"
	"path"
	"strings"

	"github.com/mew-ton/hozo/plugins/go/golang"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
)

// Coverage は coverprofile から要求ファイルの実行済み行範囲を抽出する（GO_REQ12）。
// モジュール名は要求の Outputs から最も深い一致 dir の option module を引き、ファイル自体は読まない。
func Coverage(req *plugin.CoverageRequest) (*plugin.CoverageResponse, error) {
	profile, recognized, err := golang.ReadCoverProfile(req.Coverage.Content)
	if err != nil {
		return nil, fmt.Errorf("%s: %w", req.Coverage.Path, err)
	}
	if !recognized {
		return &plugin.CoverageResponse{Recognized: false}, nil
	}
	resp := &plugin.CoverageResponse{Recognized: true}
	for _, f := range req.Files {
		dir := path.Dir(f)
		module, found := moduleFor(req.Outputs, dir)
		if !found {
			continue
		}
		lines, measured := profile.Lines(golang.ImportPath(module, dir) + "/" + path.Base(f))
		if !measured {
			continue
		}
		resp.Files = append(resp.Files, plugin.CoveredFile{Path: f, Lines: lines})
	}
	return resp, nil
}

// moduleFor は dir を含む最も深い出力設定から option module を返す。
func moduleFor(outputs []ir.NamespaceConfig, dir string) (string, bool) {
	best := -1
	for i := range outputs {
		d := path.Clean(outputs[i].Dir)
		if d != "." && d != dir && !strings.HasPrefix(dir, d+"/") {
			continue
		}
		if best < 0 || len(d) > len(path.Clean(outputs[best].Dir)) {
			best = i
		}
	}
	if best < 0 {
		return "", false
	}
	module, err := golang.ModuleOf(outputs[best])
	return module, err == nil
}
