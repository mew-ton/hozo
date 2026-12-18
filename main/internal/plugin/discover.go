package plugin

import (
	"fmt"
	"os"
	"path/filepath"
	"sort"

	"github.com/mew-ton/hozo/main/internal/config"
	"github.com/mew-ton/hozo/main/internal/diag"
)

const PluginPathEnv = "HOZO_PLUGIN_PATH"

// SearchEnv はプロジェクト外のプラグイン探索元。決定的な結果を得るためプロセス環境は直接読まず引数で受け取る。
type SearchEnv struct {
	PluginPath string
	Home       string
}

// Plugin は検出されたプラグイン 1 件。
type Plugin struct {
	Name     string
	Dir      string
	Manifest *Manifest
	// Mismatch は MAN_REQ1 の診断。実際に使うプラグインのみ報告するため Discover の診断へは混ぜずここに保持する。
	Mismatch []diag.Diagnostic
}

func (p *Plugin) ManifestPath() string { return filepath.Join(p.Dir, ManifestFileName) }

// SearchDirs はプラグイン探索ディレクトリを優先順（plugin_dirs → PluginPath → Home/.hozo/plugins）で返す。
func SearchDirs(cfg *config.Config, env SearchEnv) []string {
	var dirs []string
	for _, d := range cfg.Hozo.PluginDirs {
		dirs = append(dirs, filepath.Join(cfg.Root, d))
	}
	for _, d := range filepath.SplitList(env.PluginPath) {
		if d == "" {
			continue
		}
		dirs = append(dirs, d)
	}
	if env.Home != "" {
		dirs = append(dirs, filepath.Join(env.Home, ".hozo", "plugins"))
	}
	return dirs
}

// Discover は SearchDirs から hozo-plugin.toml を優先順・名前辞書順で検出し、MAN_REQ2 / MAN_REQ3 を報告する。
// 同名プラグインは先に見つかったものだけを採用し、MAN_REQ1 は Plugin.Mismatch に保持する。
func Discover(cfg *config.Config, env SearchEnv) ([]*Plugin, []diag.Diagnostic) {
	var plugins []*Plugin
	var diags []diag.Diagnostic
	seen := map[string]bool{}
	for _, d := range SearchDirs(cfg, env) {
		entries, err := os.ReadDir(d)
		if err != nil {
			continue
		}
		names := make([]string, 0, len(entries))
		for _, e := range entries {
			names = append(names, e.Name())
		}
		sort.Strings(names)
		for _, name := range names {
			path := filepath.Join(d, name, ManifestFileName)
			info, err := os.Stat(path)
			if err != nil || info.IsDir() || seen[name] {
				continue
			}
			seen[name] = true
			dir, err := filepath.Abs(filepath.Dir(path))
			if err != nil {
				dir = filepath.Dir(path)
			}
			m, ds := LoadManifest(path)
			if m == nil {
				diags = append(diags, ds...)
				continue
			}
			if m.Name != name {
				diags = append(diags, diag.Diagnostic{Severity: diag.Error, Code: "MAN_REQ2",
					Message: fmt.Sprintf("マニフェストの name %q がディレクトリ名 %q と違う", m.Name, name), File: path})
				continue
			}
			plugins = append(plugins, &Plugin{Name: name, Dir: dir, Manifest: m, Mismatch: ds})
		}
	}
	return plugins, diags
}

// ResolveRequires は各トランスパイラの requires をトランスパイラ依存（Requires）とプラグイン依存（RequiresPlugins）へ振り分ける。
// トランスパイラ名と別プラグイン名が衝突した名前を辞書順で返す（CFG_REQ21）。
func ResolveRequires(plugins []*Plugin) (clashes []string) {
	providers := map[string]map[*Plugin]bool{}
	for _, pl := range plugins {
		if pl.Manifest == nil {
			continue
		}
		for i := range pl.Manifest.Transpilers {
			name := pl.Manifest.Transpilers[i].Name
			if providers[name] == nil {
				providers[name] = map[*Plugin]bool{}
			}
			providers[name][pl] = true
		}
	}
	clashed := map[string]bool{}
	for _, pl := range plugins {
		if pl.Manifest == nil {
			continue
		}
		for i := range pl.Manifest.Transpilers {
			t := &pl.Manifest.Transpilers[i]
			transpilers, others := []string{}, []string{}
			for _, name := range t.Requires {
				if providers[name] == nil {
					others = append(others, name)
					continue
				}
				transpilers = append(transpilers, name)
				for _, other := range plugins {
					if other.Name == name && !providers[name][other] && !clashed[name] {
						clashed[name] = true
						clashes = append(clashes, name)
					}
				}
			}
			t.Requires, t.RequiresPlugins = transpilers, others
		}
	}
	sort.Strings(clashes)
	return clashes
}
