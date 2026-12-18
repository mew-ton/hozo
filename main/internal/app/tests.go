package app

import (
	"bytes"
	"context"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"sort"
	"unicode/utf8"

	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/main/internal/gen/hozo/compiler"
	hostplugin "github.com/mew-ton/hozo/main/internal/plugin"
	"github.com/mew-ton/hozo/main/internal/project"
	"github.com/mew-ton/hozo/main/internal/testmap"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
	protocol "github.com/mew-ton/hozo/plugins/language/go/plugin"
)

// MatchTests はテスト対応表とカバレッジ結果を突き合わせ、未実行や陳腐化を検出する（TESTS_REQ1〜3）。
// カバレッジ形式の解釈は各単位の基底プラグイン（direction "coverage"）へ委譲する。
func (a *App) MatchTests(ctx context.Context, in compiler.CoverageInput, checked compiler.CheckResult) (compiler.TestsResult, error) {
	p := a.checked
	if p == nil || len(checked.Warnings) != len(p.Diags) {
		return compiler.TestsResult{}, errors.New("hozoc: MatchTests の checked が直前の Check の結果でない")
	}
	if p.NoConfig {
		return compiler.TestsResult{}, noConfig(p)
	}
	pl, err := a.collect(ctx, p, nil)
	if err != nil {
		return compiler.TestsResult{}, err
	}
	warnings := toDiagnostics(pl.warnings, p.Files)
	result := compiler.TestsResult{Warnings: warnings, Ran: []string{}}
	if len(pl.tests) == 0 {
		return result, nil
	}
	if stale := staleOutputs(pl); len(stale) > 0 {
		return compiler.TestsResult{}, coverageUnusable(append(stale, warnings...))
	}
	covered, unusable, err := a.readCoverage(ctx, p, pl, string(in.Coverage))
	if err != nil {
		return compiler.TestsResult{}, err
	}
	if len(unusable) > 0 {
		return compiler.TestsResult{}, coverageUnusable(append(unusable, warnings...))
	}
	var missing []compiler.Diagnostic
	for i := range pl.tests {
		t := &pl.tests[i]
		switch testmap.Match([]testmap.Test{t.Test}, covered[basePlugin(p, t.unit).Name])[0] {
		case testmap.Ran:
			result.Ran = append(result.Ran, t.Label())
		case testmap.NotRun:
			missing = append(missing, testsDiagnostic("TESTS_REQ1", t.File, int(t.Lines.Start),
				fmt.Sprintf("求めるテスト %s が、走っていない（カバレッジが、%s の %d〜%d 行目を、実行済みと言っていない）", t.Label(), t.File, int(t.Lines.Start), int(t.Lines.End))))
		case testmap.Unmeasured:
			missing = append(missing, testsDiagnostic("TESTS_REQ1", t.File, int(t.Lines.Start),
				fmt.Sprintf("求めるテスト %s が、走ったと確かめられない（カバレッジが、ファイル %s を測っていない）", t.Label(), t.File)))
		}
	}
	if len(missing) > 0 {
		return compiler.TestsResult{}, testsNotRun(append(missing, warnings...))
	}
	return result, nil
}

func testsDiagnostic(code, file string, line int, message string) compiler.Diagnostic {
	d := compiler.Diagnostic{Severity: diag.Error.String(), Code: code, Message: message}
	if file != "" {
		path := compiler.Path(file)
		d.File = &path
	}
	if line >= 1 {
		d.Start = &compiler.Position{Line: int64(line), Col: 1}
	}
	return d
}

// staleOutputs は対応表または対応表が指す出力ファイルがディスク上の内容と異なる場合に TESTS_REQ2 を返す。
func staleOutputs(pl *outputPlan) []compiler.Diagnostic {
	want := map[string]bool{}
	for _, t := range pl.tests {
		want[t.mapPath], want[t.File] = true, true
	}
	var out []compiler.Diagnostic
	for _, o := range pl.outputs {
		if !want[o.path] {
			continue
		}
		disk, err := os.ReadFile(filepath.Join(pl.root, filepath.FromSlash(o.path)))
		switch {
		case err != nil:
			out = append(out, testsDiagnostic("TESTS_REQ2", o.path, 0,
				fmt.Sprintf("%s が、置き場にない（hozoc build をやり直して、テストを走らせ直す）", o.path)))
		case !bytes.Equal(disk, o.content):
			out = append(out, testsDiagnostic("TESTS_REQ2", o.path, 0,
				fmt.Sprintf("置き場の %s が、今の仕様から集めたものと違う（hozoc build をやり直して、テストを走らせ直す）", o.path)))
		}
	}
	return out
}

func basePlugin(p *project.Project, unit int) *hostplugin.Plugin {
	u := p.Units[unit]
	for _, t := range u.Transpilers {
		if t.Name == u.Base {
			return t.Plugin
		}
	}
	return nil
}

// readCoverage はカバレッジファイルを基底プラグインへ送り、プラグインごとの実行行一覧を返す（読めない場合は TESTS_REQ3）。
func (a *App) readCoverage(ctx context.Context, p *project.Project, pl *outputPlan, path string) (covered map[string][]protocol.CoveredFile, unusable []compiler.Diagnostic, err error) {
	abs := path
	if !filepath.IsAbs(abs) {
		dir := a.Dir
		if dir == "" {
			if dir, err = os.Getwd(); err != nil {
				return nil, nil, err
			}
		}
		abs = filepath.Join(dir, abs)
	}
	content, readErr := os.ReadFile(abs)
	switch {
	case readErr != nil:
		return nil, []compiler.Diagnostic{testsDiagnostic("TESTS_REQ3", path, 0, fmt.Sprintf("カバレッジのファイル %s を読めない: %v", path, cause(readErr)))}, nil
	case !utf8.Valid(content):
		return nil, []compiler.Diagnostic{testsDiagnostic("TESTS_REQ3", path, 0, fmt.Sprintf("カバレッジのファイル %s が、UTF-8 の文字列でない", path))}, nil
	}

	var plugins []*hostplugin.Plugin
	files := map[string]map[string]bool{}
	outputs := map[string][]ir.NamespaceConfig{}
	seenOutput := map[string]bool{}
	for u := range p.Units {
		for _, t := range pl.tests {
			if t.unit != u {
				continue
			}
			pg := basePlugin(p, u)
			if files[pg.Name] == nil {
				files[pg.Name] = map[string]bool{}
				plugins = append(plugins, pg)
			}
			files[pg.Name][t.File] = true
			if key := pg.Name + "\x00" + t.config.Dir; !seenOutput[key] {
				seenOutput[key] = true
				outputs[pg.Name] = append(outputs[pg.Name], t.config)
			}
		}
	}
	covered = map[string][]protocol.CoveredFile{}
	for _, pg := range plugins {
		if err := ctx.Err(); err != nil {
			return nil, nil, err
		}
		if !pg.Manifest.Coverage.Enabled {
			unusable = append(unusable, testsDiagnostic("TESTS_REQ3", path, 0,
				fmt.Sprintf("基底のプラグイン %s は、カバレッジを読めない（マニフェストの [coverage] enabled が true でない）", pg.Name)))
			continue
		}
		req := protocol.CoverageRequest{Protocol: hostplugin.Protocol, Coverage: protocol.File{Path: abs, Content: string(content)}, Outputs: outputs[pg.Name]}
		for f := range files[pg.Name] {
			req.Files = append(req.Files, f)
		}
		sort.Strings(req.Files)
		var resp protocol.CoverageResponse
		if err := (hostplugin.Runner{Stderr: a.Stderr, CacheDir: a.cacheDir}).Run(pg.Name, pg.Manifest.WasmPath(pg.Dir), &req, &resp); err != nil {
			var pe *hostplugin.PluginError
			if errors.As(err, &pe) {
				d := pe.Diagnostic(p.ManifestPath(pg))
				return nil, nil, configInvalid(append(append([]diag.Diagnostic{}, pl.warnings...), d), p.Files)
			}
			return nil, nil, asProc(err)
		}
		if !resp.Recognized {
			unusable = append(unusable, testsDiagnostic("TESTS_REQ3", path, 0,
				fmt.Sprintf("基底のプラグイン %s は、カバレッジのファイル %s を、読める形と認めなかった", pg.Name, path)))
			continue
		}
		for _, f := range resp.Files {
			if files[pg.Name][f.Path] {
				covered[pg.Name] = append(covered[pg.Name], f)
			}
		}
	}
	return covered, unusable, nil
}

func cause(err error) error {
	if inner := errors.Unwrap(err); inner != nil {
		return inner
	}
	return err
}
