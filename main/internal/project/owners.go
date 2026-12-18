package project

import (
	"os"
	"path/filepath"
	"strings"

	"github.com/mew-ton/hozo/main/internal/check"
	"github.com/mew-ton/hozo/main/internal/config"
	"github.com/mew-ton/hozo/main/internal/diag"
	hostplugin "github.com/mew-ton/hozo/main/internal/plugin"
	"github.com/mew-ton/hozo/main/internal/vocab"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// vocabularyOwners は、語彙を読むプラグインのうち、ディレクトリに hozo.toml を持つもの（語彙の持ち主）の、語彙が宣言する名前空間の
// 単位の設定を、プラグインの名前の辞書順で返す（CFG_REQ15）。持ち主の設定（単位とその基底）だけを読み、仕様と projects は読まない:
// 持ち主の projects が読む側を読むと、循環するため。設定の誤り（CFG_ の error）のある持ち主と、読む側のルートのプラグインは、使わない。
func (p *Project) vocabularyOwners(env hostplugin.SearchEnv) []ir.VocabularyOwner {
	owners := []ir.VocabularyOwner{}
	if p.NoConfig || p.Sema == nil || p.Sema.Program == nil {
		return owners
	}
	prog := p.Sema.Program
	for _, pl := range p.vocabularyPlugins() {
		if len(pl.Manifest.Vocabulary) == 0 || filepath.Clean(pl.Dir) == filepath.Clean(p.Root) {
			continue
		}
		path := filepath.Join(pl.Dir, config.FileName)
		if _, err := os.Stat(path); err != nil {
			continue
		}
		q := &Project{}
		var diags []diag.Diagnostic
		q.Config, diags = config.Load(path)
		q.Root = q.Config.Root
		diags = append(diags, q.resolveUnits(env)...)
		if configErrors(diags) {
			continue
		}
		q.Config.Contracts = append([]string{}, p.Config.Contracts...)
		// 語彙のファイルと、それが宣言する名前空間。持ち主の単位の対象は、語彙のファイルだけ
		prefix := vocab.PluginPrefix + pl.Name + "/"
		files, declared := []string{}, map[string]bool{}
		seen := map[string]bool{}
		for ni := range prog.Namespaces {
			for _, d := range prog.Namespaces[ni].Decls {
				file := ir.Base(d).Span.File
				if !strings.HasPrefix(file, prefix) {
					continue
				}
				declared[prog.Namespaces[ni].Name] = true
				if !seen[file] {
					seen[file] = true
					files = append(files, file)
				}
			}
		}
		units := q.checkUnits()
		for i := range units {
			units[i].Files = files
		}
		confs := ir.NamespaceConfigs{}
		for ns, list := range check.NamespaceConfigs(prog, q.Config, units) {
			if !declared[ns] {
				continue
			}
			for _, c := range list {
				if c.Base == "" {
					continue
				}
				c.Out = p.dirOf(filepath.Join(q.Root, filepath.FromSlash(c.Out)))
				c.Dir = p.dirOf(filepath.Join(q.Root, filepath.FromSlash(c.Dir)))
				confs[ns] = append(confs[ns], c)
			}
		}
		owners = append(owners, ir.VocabularyOwner{Plugin: pl.Name, Dir: p.dirOf(pl.Dir), Namespaces: confs})
	}
	return owners
}

// configErrors は、diags に、設定の誤り（コードが CFG_ の error）があるか。入っているほかのプラグインのマニフェストの誤りは、数えない。
func configErrors(diags []diag.Diagnostic) bool {
	for _, d := range diags {
		if d.Severity == diag.Error && strings.HasPrefix(d.Code, "CFG_") {
			return true
		}
	}
	return false
}
