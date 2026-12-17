package project

import (
	"os"
	"path"
	"path/filepath"
	"sort"
	"strings"

	"github.com/mew-ton/hozo/main/internal/config"
)

// matchGlob は "/" 区切りの相対パス name が glob pattern に合うかどうか。
// セグメントごとに path.Match で比べ、"**" のセグメントは 0 個以上のセグメントに合う（main/spec/config.hozo「形」の
// `sources = ["**/*.hozo"]`）。pattern は "./" や余分な "/" を取り除いて比べる。
func matchGlob(pattern, name string) bool {
	return matchSegments(strings.Split(config.CleanRel(pattern), "/"), strings.Split(name, "/"))
}

func matchSegments(p, n []string) bool {
	for len(p) > 0 {
		if p[0] == "**" {
			if len(p) == 1 {
				return true
			}
			for i := 0; i <= len(n); i++ {
				if matchSegments(p[1:], n[i:]) {
					return true
				}
			}
			return false
		}
		if len(n) == 0 {
			return false
		}
		ok, err := path.Match(p[0], n[0])
		if err != nil || !ok {
			return false
		}
		p, n = p[1:], n[1:]
	}
	return len(n) == 0
}

// hasMeta は glob のメタ文字を含むか。含まなければ pattern はただのパス。
func hasMeta(pattern string) bool {
	return strings.ContainsAny(pattern, "*?[")
}

// excluder は除くディレクトリの集合（各単位の out と plugin_dirs。main/spec/config.hozo「形」）。
type excluder []string

// excluded は rel（"/" 区切りの相対パス）が除くディレクトリの下にあるか。
func (e excluder) excluded(rel string) bool {
	for _, d := range e {
		if d == "" {
			continue
		}
		if rel == d || strings.HasPrefix(rel, d+"/") {
			return true
		}
	}
	return false
}

// regularNoLinks は、root の下の相対パス rel（"/" 区切り）が、シンボリックリンクを一つも通らずに届く、普通のファイルか。
func regularNoLinks(root, rel string) bool {
	parts := strings.Split(rel, "/")
	p := root
	for i, part := range parts {
		p = filepath.Join(p, part)
		info, err := os.Lstat(p)
		if err != nil || info.Mode()&os.ModeSymlink != 0 {
			return false
		}
		if i == len(parts)-1 {
			return info.Mode().IsRegular()
		}
		if !info.IsDir() {
			return false
		}
	}
	return false
}

// collectSources は root の下で patterns に合うファイルの相対パス（"/" 区切り）を辞書順に返す。
// メタ文字のない pattern は、そのパスが、シンボリックリンクを通らずに届く普通のファイルかだけを見る（regularNoLinks）。メタ文字のある pattern があれば root を一度だけ歩く。
// 除くディレクトリ（ex）の中には入らない。
func collectSources(root string, patterns []string, ex excluder) ([]string, error) {
	seen := map[string]bool{}
	var walk []string
	for _, pat := range patterns {
		clean := config.CleanRel(pat)
		if clean == "" {
			continue
		}
		if hasMeta(clean) {
			walk = append(walk, clean)
			continue
		}
		// 普通のファイルだけ。シンボリックリンクは、glob と同じく、道の途中のディレクトリでも、合わない（main/spec/config.hozo「in」。決定 MAIN_ADR307）
		if !regularNoLinks(root, clean) || ex.excluded(clean) {
			continue
		}
		seen[clean] = true
	}
	if len(walk) > 0 {
		err := filepath.WalkDir(root, func(p string, d os.DirEntry, err error) error {
			if err != nil {
				if p == root {
					return err
				}
				return nil // 読めないディレクトリは飛ばす
			}
			rel, err := filepath.Rel(root, p)
			if err != nil {
				return nil
			}
			rel = filepath.ToSlash(rel)
			if rel == "." {
				return nil
			}
			if d.IsDir() {
				if ex.excluded(rel) {
					return filepath.SkipDir
				}
				return nil
			}
			if !d.Type().IsRegular() || ex.excluded(rel) {
				return nil
			}
			for _, pat := range walk {
				if matchGlob(pat, rel) {
					seen[rel] = true
					break
				}
			}
			return nil
		})
		if err != nil {
			return nil, err
		}
	}
	out := make([]string, 0, len(seen))
	for p := range seen {
		out = append(out, p)
	}
	sort.Strings(out)
	return out, nil
}

// collectImports は、[hozo].imports の patterns に合うファイルの、root からの相対パス（"/" 区切り。root の外は "../" で始まる）を
// 辞書順に返す（main/spec/config.hozo「別の場所の定義」）。メタ文字のない pattern は、そのパスが、root から、シンボリックリンクを
// 通らずに届く普通のファイルかだけを見る。メタ文字のある pattern は、メタ文字のない先頭のディレクトリを歩く（そのディレクトリまでの
// 道と、歩く中の、シンボリックリンクには、入らない）。除くディレクトリ（ex）の中のファイルは、合わない。読めないディレクトリは、飛ばす。
func collectImports(root string, patterns []string, ex excluder) []string {
	seen := map[string]bool{}
	for _, pat := range patterns {
		clean := config.CleanRel(pat)
		if clean == "" {
			continue
		}
		if !hasMeta(clean) {
			if regularNoLinks(root, clean) && !ex.excluded(clean) {
				seen[clean] = true
			}
			continue
		}
		// メタ文字のない先頭のディレクトリ
		segs := strings.Split(clean, "/")
		n := 0
		for n < len(segs)-1 && !hasMeta(segs[n]) {
			n++
		}
		base := strings.Join(segs[:n], "/")
		if base != "" && !dirNoLinks(root, base) {
			continue
		}
		start := filepath.Join(root, filepath.FromSlash(base))
		_ = filepath.WalkDir(start, func(p string, d os.DirEntry, err error) error {
			if err != nil {
				return nil // 読めないディレクトリは飛ばす
			}
			within, err := filepath.Rel(start, p)
			if err != nil || within == "." {
				return nil
			}
			rel := config.CleanRel(path.Join(base, filepath.ToSlash(within)))
			if d.IsDir() {
				if ex.excluded(rel) {
					return filepath.SkipDir
				}
				return nil
			}
			if d.Type().IsRegular() && !ex.excluded(rel) && matchGlob(clean, rel) {
				seen[rel] = true
			}
			return nil
		})
	}
	out := make([]string, 0, len(seen))
	for p := range seen {
		out = append(out, p)
	}
	sort.Strings(out)
	return out
}

// dirNoLinks は、root からの相対パス rel（"/" 区切り）が、シンボリックリンクを一つも通らずに届く、ディレクトリか。
func dirNoLinks(root, rel string) bool {
	p := root
	for _, part := range strings.Split(rel, "/") {
		p = filepath.Join(p, part)
		info, err := os.Lstat(p)
		if err != nil || info.Mode()&os.ModeSymlink != 0 || !info.IsDir() {
			return false
		}
	}
	return true
}

// matchesAny は rel が patterns のどれかに合い、除くディレクトリの下にないか。overlay のファイルに使う。
func matchesAny(patterns []string, ex excluder, rel string) bool {
	if ex.excluded(rel) {
		return false
	}
	for _, pat := range patterns {
		if matchGlob(pat, rel) {
			return true
		}
	}
	return false
}
