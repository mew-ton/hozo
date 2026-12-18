package lsp

import (
	"net/url"
	"path/filepath"
	"strings"

	"github.com/mew-ton/hozo/main/internal/vocab"
)

// pathToURI はプロジェクト内パスを URI に変換する（"hozo:" 語彙パスはそのまま、それ以外は file: URI）。
func pathToURI(root, path string) string {
	if vocab.IsVocab(path) {
		return path
	}
	abs := path
	if !filepath.IsAbs(abs) {
		abs = filepath.Join(root, filepath.FromSlash(path))
	}
	return fileURI(abs)
}

func fileURI(abs string) string {
	p := filepath.ToSlash(abs)
	if !strings.HasPrefix(p, "/") {
		p = "/" + p // Windows のドライブ文字
	}
	u := url.URL{Scheme: "file", Path: p}
	return u.String()
}

// uriToPath は URI をプロジェクト内パスに変換する（"hozo:" はそのまま、root 配下は "/" 区切り相対パス、ルート外は絶対パス）。
func uriToPath(root, uri string) (string, bool) {
	if vocab.IsVocab(uri) {
		return uri, true
	}
	abs, ok := uriToFilePath(uri)
	if !ok {
		return "", false
	}
	rel, err := filepath.Rel(root, abs)
	if err != nil || rel == ".." || strings.HasPrefix(rel, ".."+string(filepath.Separator)) {
		return abs, true
	}
	return filepath.ToSlash(rel), true
}

func uriToFilePath(uri string) (string, bool) {
	u, err := url.Parse(uri)
	if err != nil || u.Scheme != "file" {
		return "", false
	}
	p := u.Path
	if p == "" {
		p = u.Opaque
	}
	if len(p) >= 3 && p[0] == '/' && p[2] == ':' { // /c:/... （Windows）
		p = p[1:]
	}
	return filepath.Clean(filepath.FromSlash(p)), true
}
