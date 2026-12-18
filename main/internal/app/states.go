package app

import (
	"context"
	"fmt"
	"os"
	"path/filepath"
	"sort"

	"github.com/mew-ton/hozo/main/internal/config"
	"github.com/mew-ton/hozo/main/internal/gen/hozo/compiler"
	"github.com/mew-ton/hozo/main/internal/project"
	"github.com/mew-ton/hozo/main/internal/source"
)

func (a *App) load(plugins bool) (*project.Project, error) {
	p := project.LoadWith(project.Options{Root: a.Dir, Stderr: a.Stderr, CacheDir: a.cacheDir, PluginPath: a.pluginPath, Home: a.Home, NoPlugins: !plugins})
	if p.RunErr != nil {
		return nil, asProc(p.RunErr)
	}
	if err := classify(p.Diags, p.Files); err != nil {
		return nil, err
	}
	return p, nil
}

// Sources は状態 sources の単位実装を返す。
func (a *App) Sources() compiler.SourcesState { return sourcesState{a} }

type sourcesState struct{ a *App }

// Get は sources の glob に一致する仕様ファイルを語彙ファイル除外・パス昇順で返す（構文エラー時も返す）。
func (s sourcesState) Get(ctx context.Context) ([]compiler.SourceFile, error) {
	if err := ctx.Err(); err != nil {
		return nil, err
	}
	a := s.a
	p := project.LoadWith(project.Options{Root: a.Dir, Stderr: a.Stderr, CacheDir: a.cacheDir, PluginPath: a.pluginPath, Home: a.Home, NoPlugins: true})
	if p.RunErr != nil {
		return nil, asProc(p.RunErr)
	}
	content := map[string]string{}
	for i := 0; i < p.Files.Len(); i++ {
		id := source.FileID(i)
		content[p.Files.Path(id)] = string(p.Files.Content(id))
	}
	out := []compiler.SourceFile{}
	for _, path := range p.Sources {
		out = append(out, compiler.SourceFile{Path: compiler.Path(path), Content: content[path]})
	}
	return out, nil
}

func (s sourcesState) IsEmpty(ctx context.Context) (bool, error) {
	files, err := s.Get(ctx)
	return len(files) == 0, err
}

// Config は状態 config の単位実装を返す。
func (a *App) Config() compiler.ConfigState { return configState{a} }

type configState struct{ a *App }

func (s configState) Get(ctx context.Context) (*compiler.SourceFile, error) {
	if err := ctx.Err(); err != nil {
		return nil, err
	}
	dir := s.a.Dir
	if dir == "" {
		dir = "."
	}
	path, ok := config.Find(dir)
	if !ok {
		return nil, nil
	}
	content, err := os.ReadFile(path)
	if err != nil {
		return nil, fmt.Errorf("hozoc: %s を読めない: %w", config.FileName, err)
	}
	return &compiler.SourceFile{Path: config.FileName, Content: string(content)}, nil
}

func (s configState) IsEmpty(ctx context.Context) (bool, error) {
	file, err := s.Get(ctx)
	return file == nil, err
}

// Outputs は状態 outputs の単位実装を返す。
func (a *App) Outputs() compiler.OutputsState { return outputsState{a} }

type outputsState struct{ a *App }

// Get は各出力先の .hozoc-outputs.json に記録されディスク上に存在する生成ファイルを返す。
// 出力先ディレクトリ外を指す記録パスは安全のため無視する。
func (s outputsState) Get(ctx context.Context) ([]compiler.OutputFile, error) {
	if err := ctx.Err(); err != nil {
		return nil, err
	}
	p, err := s.a.load(false)
	if err != nil {
		return nil, err
	}
	out := []compiler.OutputFile{}
	seen := map[string]bool{}
	for u := range p.Units {
		for _, ns := range p.Covered(u) {
			dir := p.Config.Dir(u, ns)
			paths, err := readOutputsFile(p.Root, dir)
			if err != nil {
				return nil, err
			}
			for _, path := range paths {
				if seen[path] || !config.Under(path, dir) {
					continue
				}
				content, err := os.ReadFile(filepath.Join(p.Root, filepath.FromSlash(path)))
				if err != nil {
					if os.IsNotExist(err) {
						continue
					}
					return nil, fmt.Errorf("hozoc: %s を読めない: %w", path, err)
				}
				seen[path] = true
				out = append(out, compiler.OutputFile{Path: compiler.Path(path), Content: string(content)})
			}
		}
	}
	return out, nil
}

func (s outputsState) IsEmpty(ctx context.Context) (bool, error) {
	files, err := s.Get(ctx)
	return len(files) == 0, err
}

// OutputChanges は出力予定と既存ディスク状態の差分（書き出し予定と削除予定）を副作用なしで計算する。
// Written には内容同一でスキップされるファイルも含める。
func (s outputsState) OutputChanges(ctx context.Context, plan compiler.EmitPlan) (compiler.BuildResult, error) {
	if err := ctx.Err(); err != nil {
		return compiler.BuildResult{}, err
	}
	pl, err := s.a.plannedFor(plan)
	if err != nil {
		return compiler.BuildResult{}, err
	}
	result := compiler.BuildResult{Warnings: plan.Warnings, Written: make([]compiler.Path, 0, len(plan.Files)), Removed: []compiler.Path{}}
	for _, f := range plan.Files {
		result.Written = append(result.Written, f.Path)
	}
	stale, err := pl.stale()
	if err != nil {
		return compiler.BuildResult{}, err
	}
	for _, f := range stale {
		result.Removed = append(result.Removed, compiler.Path(f.path))
	}
	sort.Slice(result.Removed, func(i, j int) bool { return result.Removed[i] < result.Removed[j] })
	return result, nil
}
