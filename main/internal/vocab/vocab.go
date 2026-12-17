// Package vocab は、プラグインの語彙の読み込み（main/spec/vocab.hozo「読み込み」）。hozoc が同梱する語彙は、ない（決定 MAIN_ADR1）。
//
// パスの形は plugins/language/spec/ir-spec.hozo「Program」の Span.file: "hozo:plugin/<プラグイン名>/<マニフェストからの相対パス>"。
//
// main/internal/source には依存しない。FileSet への追加は AddPluginTo に fs.Add を包んだ関数を渡す。
package vocab

import (
	"fmt"
	"os"
	"path"
	"path/filepath"
	"strings"
)

// Prefix は語彙のファイルのパスに共通の接頭辞。IR の原則（plugins/language/spec/ir-spec.hozo「原則」）は
// Span.file がこの接頭辞で始まるファイルを語彙のファイルとして、ユーザーのファイルの後ろに並べる。
const Prefix = "hozo:"

// PluginPrefix はプラグインの語彙のパスの接頭辞 "hozo:plugin/"。
const PluginPrefix = Prefix + "plugin/"

// File は語彙のファイル一つ。Path は Span.file の形。
type File struct {
	Path    string
	Content []byte
}

// PluginPath はプラグインの語彙の Span.file の形 "hozo:plugin/<プラグイン名>/<マニフェストからの相対パス>" を作る。
// 相対パスの区切りは OS に関わらず "/" に正規化する。
func PluginPath(plugin, rel string) string {
	return PluginPrefix + plugin + "/" + path.Clean(filepath.ToSlash(rel))
}

// IsVocab は p が語彙のファイル（標準かプラグイン）のパスかどうか。
func IsVocab(p string) bool { return strings.HasPrefix(p, Prefix) }

// PluginFiles はプラグインのマニフェストの vocabulary（plugins/language/spec/plugin-protocol.hozo「マニフェスト」）の .hozo を読む。
// plugin はプラグインの名前、dir はマニフェストのディレクトリ、rels はマニフェストからの相対パス。
// パスは "hozo:plugin/<プラグイン名>/<相対パス>"。ディレクトリの外に出る相対パスはエラー。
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

// AddPluginTo は PluginFiles の結果を add に渡す。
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
