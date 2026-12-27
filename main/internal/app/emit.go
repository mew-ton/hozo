package app

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"path/filepath"
	"sort"
	"strings"

	"github.com/mew-ton/hozo/main/internal/config"
	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/main/internal/gen/hozo/compiler"
	hostplugin "github.com/mew-ton/hozo/main/internal/plugin"
	"github.com/mew-ton/hozo/main/internal/project"
	"github.com/mew-ton/hozo/main/internal/testmap"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
	protocol "github.com/mew-ton/hozo/plugins/language/go/plugin"
)

type outputKey struct {
	unit int
	ns   string
}

type output struct {
	path    string
	content []byte
	source  string
	where   string
	dir     string
}

// CollectOutputs は Check 済みのプラグイン応答から出力予定を組み立て、パス検証（PLG_REQ1〜3）と重なりの検査（CFG_REQ1）を行う。
func (a *App) CollectOutputs(ctx context.Context, in compiler.EmitInput, checked compiler.CheckResult) (compiler.EmitPlan, error) {
	a.planned = nil
	p := a.checked
	if p == nil || len(checked.Warnings) != len(p.Diags) {
		return compiler.EmitPlan{}, errors.New("hozoc: CollectOutputs の checked が直前の Check の結果でない")
	}
	if p.NoConfig {
		return compiler.EmitPlan{}, noConfig(p)
	}
	pl, err := a.collect(ctx, p, in.Namespaces)
	if err != nil {
		return compiler.EmitPlan{}, err
	}
	a.planned = pl
	plan := compiler.EmitPlan{Warnings: toDiagnostics(pl.warnings, p.Files), Files: make([]compiler.OutputFile, 0, len(pl.outputs))}
	for _, o := range pl.outputs {
		plan.Files = append(plan.Files, compiler.OutputFile{Path: compiler.Path(o.path), Content: string(o.content)})
	}
	return plan, nil
}

// plannedFor は境界の EmitPlan が直前の CollectOutputs の結果と一致することを検証し、内部の outputPlan を返す。
func (a *App) plannedFor(plan compiler.EmitPlan) (*outputPlan, error) {
	pl := a.planned
	same := pl != nil && len(plan.Files) == len(pl.outputs)
	for i := 0; same && i < len(plan.Files); i++ {
		same = string(plan.Files[i].Path) == pl.outputs[i].path
	}
	if !same {
		return nil, errors.New("hozoc: plan が直前の CollectOutputs の結果でない")
	}
	return pl, nil
}

// VerifyOutputs は出力ファイルの収集と検証のみを行い、ファイルへは書き出さず warning を返す。
// 設定なしの場合は誤りにせず検査の warning のみを返す。
func (a *App) VerifyOutputs(ctx context.Context, in compiler.EmitInput, checked compiler.CheckResult) (compiler.BuildResult, error) {
	a.planned = nil
	p := a.checked
	if p == nil || len(checked.Warnings) != len(p.Diags) {
		return compiler.BuildResult{}, errors.New("hozoc: VerifyOutputs の checked が直前の Check の結果でない")
	}
	warnings := p.Diags
	if !p.NoConfig {
		pl, err := a.collect(ctx, p, in.Namespaces)
		if err != nil {
			return compiler.BuildResult{}, err
		}
		warnings = pl.warnings
	}
	return compiler.BuildResult{Warnings: toDiagnostics(warnings, p.Files), Written: []compiler.Path{}, Removed: []compiler.Path{}}, nil
}

// PlannedChanges は出力予定を書き出し前のプレビュー結果へ変換する（Removed はディスクを読まないため空）。
func (a *App) PlannedChanges(ctx context.Context, plan compiler.EmitPlan) (compiler.BuildResult, error) {
	if err := ctx.Err(); err != nil {
		return compiler.BuildResult{}, err
	}
	if _, err := a.plannedFor(plan); err != nil {
		return compiler.BuildResult{}, err
	}
	result := compiler.BuildResult{Warnings: plan.Warnings, Written: make([]compiler.Path, 0, len(plan.Files)), Removed: []compiler.Path{}}
	for _, f := range plan.Files {
		result.Written = append(result.Written, f.Path)
	}
	return result, nil
}

// noConfig は設定なしで出力しようとした際の CFG_REQ3 例外を返す（未決: #328）。
func noConfig(p *project.Project) error {
	missing := diag.Diagnostic{Severity: diag.Error, Code: "CFG_REQ3", File: config.FileName,
		Message: "hozo.toml が見つからないので、書き出す単位がない（作業ディレクトリから親へ向かって探した。--config か HOZO_CONFIG で指定できる）"}
	return configInvalid(append([]diag.Diagnostic{missing}, p.Diags...), p.Files)
}

// outputPlan は境界型 compiler.EmitPlan が持たない出力先ディレクトリ情報を含む内部計画。
type outputPlan struct {
	root string
	// dirs は in で出力対象外になった名前空間の Dir も含む（前回生成物の削除対象とするため）。
	dirs     []string
	outputs  []output
	warnings []diag.Diagnostic
	tests    []plannedTest
}

type plannedTest struct {
	testmap.Test
	mapPath string
	unit    int
	config  ir.NamespaceConfig
}

// record は出力先 dir の .hozoc-outputs.json バイト列を返す（対象ファイルがなければ nil）。
func (pl *outputPlan) record(dir string) []byte {
	var paths []string
	for _, o := range pl.outputs {
		if o.dir == dir {
			paths = append(paths, o.path)
		}
	}
	if len(paths) == 0 {
		return nil
	}
	sort.Strings(paths)
	data, err := json.MarshalIndent(paths, "", "  ")
	if err != nil {
		return nil
	}
	return append(data, '\n')
}

// collect は対象出力のファイルを p.Answers から集め、パス境界（PLG_REQ1〜3）と重なり（CFG_REQ1）を検査する。
func (a *App) collect(ctx context.Context, p *project.Project, namespaces []string) (*outputPlan, error) {
	views := p.Views()

	pl := &outputPlan{root: p.Root}
	var targets []outputKey
	matched := map[string]bool{}
	for u := range p.Units {
		for _, ns := range p.Covered(u) {
			if len(namespaces) > 0 && !underAny(ns, namespaces, matched) {
				continue
			}
			pl.dirs = append(pl.dirs, p.Config.Dir(u, ns))
			if views[u][ns] != nil {
				targets = append(targets, outputKey{u, ns})
			}
		}
	}
	var unknown []string
	for _, n := range namespaces {
		if !matched[n] {
			unknown = append(unknown, n)
		}
	}
	if len(unknown) > 0 {
		return nil, &unknownNamespace{names: unknown}
	}
	where := func(k outputKey) string {
		return fmt.Sprintf("%d 番目の [[emit]] の名前空間 %s", p.Units[k.unit].Index, k.ns)
	}
	// 同一単位内の子孫名前空間に属する出力先 Dir は別出力の領域のため除外判定に使う（PLG_REQ1）。
	otherDirs := func(k outputKey) []string {
		dir := p.Config.Dir(k.unit, k.ns)
		var out []string
		for ns := range views[k.unit] {
			if d := p.Config.Dir(k.unit, ns); ns != k.ns && config.Under(d, dir) {
				out = append(out, d)
			}
		}
		return out
	}

	warnings := append([]diag.Diagnostic{}, p.Diags...)
	var outputs []output

	for _, k := range targets {
		view := views[k.unit][k.ns]
		dir := p.Config.Dir(k.unit, k.ns)
		nested := otherDirs(k)
		for _, t := range p.Units[k.unit].Transpilers {
			if err := ctx.Err(); err != nil {
				return nil, err
			}
			resp := p.Answer(k.unit, k.ns, t.Name)
			if resp == nil {
				return nil, fmt.Errorf("hozoc: %s の、トランスパイラ %s の答えが、ない（直前の Check が、プラグインを起動していない）", where(k), t.Name)
			}
			if len(resp.Errors) > 0 {
				return nil, fmt.Errorf("hozoc: %s の、トランスパイラ %s の答えに errors がある（Check が、CheckFailed にしているはず）", where(k), t.Name)
			}
			seen := map[string]bool{}
			for _, f := range resp.Files {
				rel, ok := pluginPath(f.Path, dir)
				for _, other := range nested {
					ok = ok && rel != other && !config.Under(rel, other)
				}
				if !ok {
					return nil, asProc(&hostplugin.MalformedOutputError{Plugin: t.Plugin.Name,
						Reason: fmt.Sprintf("PLG_REQ1: files の path %q が、%s の出力先 %s の下にない", f.Path, where(k), dir)})
				}
				if seen[rel] {
					return nil, asProc(&hostplugin.MalformedOutputError{Plugin: t.Plugin.Name, Reason: fmt.Sprintf("PLG_REQ2: files の path %q が二度ある", f.Path)})
				}
				seen[rel] = true
				outputs = append(outputs, output{path: rel, content: []byte(f.Content), source: "トランスパイラ " + t.Name, where: where(k), dir: dir})
			}
			for _, f := range resp.Files {
				rel, _ := pluginPath(f.Path, dir)
				if !testmap.IsMap(rel) {
					continue
				}
				// 対応表の file は未正規化パス・正規化済みパスのどちらでも照合する。
				paths := map[string]bool{}
				for _, g := range resp.Files {
					paths[g.Path] = true
				}
				for r := range seen {
					paths[r] = true
				}
				m, err := testmap.Parse(protocol.File{Path: rel, Content: f.Content}, t.Name, paths)
				if err != nil {
					return nil, asProc(&hostplugin.MalformedOutputError{Plugin: t.Plugin.Name,
						Reason: fmt.Sprintf("PLG_REQ3: files の、テストの対応表 %q が、約束の形でない: %v", f.Path, err)})
				}
				for _, e := range m.Tests {
					e.File, _ = pluginPath(e.File, dir)
					pl.tests = append(pl.tests, plannedTest{Test: testmap.Test{Transpiler: t.Name, RequiredTest: e}, mapPath: rel, unit: k.unit, config: view.Config})
				}
			}
		}
	}
	sort.SliceStable(outputs, func(i, j int) bool { return outputs[i].path < outputs[j].path })

	outputs, conflicts := withoutConflicts(outputs)
	pl.outputs, pl.warnings = outputs, append(conflicts, warnings...)
	return pl, nil
}

// RunEmit は指定プラグインを WASM サンドボックスで起動して emit 要求を送る。
func (a *App) RunEmit(ctx context.Context, plugin compiler.Plugin, req compiler.EmitRequest) (compiler.EmitResponse, error) {
	if err := ctx.Err(); err != nil {
		return compiler.EmitResponse{}, err
	}
	if plugin.Wasm == "" {
		return compiler.EmitResponse{}, asProc(&hostplugin.CrashedError{Plugin: plugin.Name, ExitCode: -1, Err: errors.New("wasm が空")})
	}
	var resp protocol.EmitResponse
	if err := (hostplugin.Runner{Stderr: a.Stderr, CacheDir: a.cacheDir}).Run(plugin.Name, string(plugin.Wasm), &req, &resp); err != nil {
		return compiler.EmitResponse{}, asProc(err)
	}
	out := compiler.EmitResponse{Outputs: []compiler.OutputResult{}}
	for _, o := range resp.Outputs {
		output := compiler.OutputResult{Results: []compiler.TranspilerResult{}}
		for _, r := range o.Results {
			result := compiler.TranspilerResult{Files: []compiler.OutputFile{}, Warnings: []compiler.PluginWarning{}, Errors: []compiler.PluginError{}}
			for _, f := range r.Files {
				result.Files = append(result.Files, compiler.OutputFile{Path: compiler.Path(f.Path), Content: f.Content})
			}
			for _, w := range r.Warnings {
				result.Warnings = append(result.Warnings, compiler.PluginWarning{Code: ir.Val(w.Code), At: ir.Val(w.At), Message: w.Message})
			}
			for _, e := range r.Errors {
				result.Errors = append(result.Errors, compiler.PluginError{Code: e.Code, At: ir.Val(e.At), Message: e.Message})
			}
			output.Results = append(output.Results, result)
		}
		out.Outputs = append(out.Outputs, output)
	}
	return out, nil
}

// underAny は ns が names のいずれかまたはその子孫かを判定し、一致した全要素を matched に記録する。
func underAny(ns string, names []string, matched map[string]bool) bool {
	hit := false
	for _, n := range names {
		if ns == n || strings.HasPrefix(ns, n+".") {
			matched[n] = true
			hit = true
		}
	}
	return hit
}

// pluginPath は出力パスを正規化し、dir 配下の相対パスであることを検証する（PLG_REQ1）。
func pluginPath(p, dir string) (string, bool) {
	if p == "" || filepath.IsAbs(p) || strings.HasPrefix(p, "/") || strings.HasPrefix(p, "\\") || filepath.VolumeName(p) != "" {
		return "", false
	}
	clean := config.CleanRel(p)
	if !config.Under(clean, dir) {
		return "", false
	}
	return clean, true
}

// withoutConflicts はパス昇順の outputs の、同じパスのものを、最後の一つにまとめ、まとめたパスごとの CFG_REQ1 を返す。
func withoutConflicts(outputs []output) ([]output, []diag.Diagnostic) {
	var diags []diag.Diagnostic
	var kept []output
	for i := 0; i < len(outputs); {
		j := i + 1
		for j < len(outputs) && outputs[j].path == outputs[i].path {
			j++
		}
		if j-i > 1 {
			var sources []string
			for _, o := range outputs[i:j] {
				sources = append(sources, fmt.Sprintf("%s（%s）", o.source, o.where))
			}
			diags = append(diags, diag.Diagnostic{Severity: diag.Warning, Code: "CFG_REQ1", File: outputs[i].path,
				Message: fmt.Sprintf("%s に二つ以上の出どころが書こうとした: %s", outputs[i].path, strings.Join(sources, "、"))})
		}
		kept = append(kept, outputs[j-1])
		i = j
	}
	return kept, diags
}
