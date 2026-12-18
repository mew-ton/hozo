// Package vocab はプラグイン配布の語彙ファイル読み込みと仮想パス（"hozo:plugin/<名前>/<相対パス>"）生成を担う。
package vocab

import (
	"fmt"
	"os"
	"path"
	"path/filepath"
	"strings"
)

const (
	Prefix       = "hozo:"
	PluginPrefix = Prefix + "plugin/"
)

// File は仮想パスと内容の組。
type File struct {
	Path    string
	Content []byte
}

// PluginPath は語彙ファイルの仮想パス "hozo:plugin/<plugin>/<rel>" を返す。
func PluginPath(plugin, rel string) string {
	return PluginPrefix + plugin + "/" + path.Clean(filepath.ToSlash(rel))
}

// IsVocab は p が語彙ファイルの仮想パスかを返す。
func IsVocab(p string) bool { return strings.HasPrefix(p, Prefix) }

// PluginFiles は dir 配下の語彙ファイルを読み込む（dir 外を指す相対パスはエラー）。
func PluginFiles(plugin, dir string, rels []string) ([]File, error) {
	var files []File
	for _, rel := range rels {
		clean := filepath.Clean(filepath.FromSlash(rel))
		if filepath.IsAbs(clean) || clean == ".." || strings.HasPrefix(clean, ".."+string(filepath.Separator)) {
			return nil, fmt.Errorf("vocab: プラグイン %s の vocabulary %q はマニフェストのディレクトリの外を指す", plugin, rel)
		}
		content, err := os.ReadFile(filepath.Join(dir, clean))
		if err != nil {
			return nil, fmt.Errorf("vocab: プラグイン %s の vocabulary %q を読めない: %w", plugin, rel, err)
		}
		files = append(files, File{Path: PluginPath(plugin, rel), Content: content})
	}
	return files, nil
}

// AddPluginTo は PluginFiles で読み込んだ語彙ファイルを add へ渡す。
func AddPluginTo(add func(path string, content []byte), plugin, dir string, rels []string) error {
	files, err := PluginFiles(plugin, dir, rels)
	if err != nil {
		return err
	}
	for _, f := range files {
		add(f.Path, f.Content)
	}
	return nil
}
