package diag

import (
	"sort"
	"strings"

	"github.com/mew-ton/hozo/main/internal/source"
)

// FileOrder はファイルパスの比較関数（a < b なら負、等しければ 0、a > b なら正）。
type FileOrder func(a, b string) int

// PathOrder はユーザーファイルを辞書順、その後に語彙ファイル（"hozo:" 始まり）を辞書順で並べる。
func PathOrder(a, b string) int {
	av, bv := strings.HasPrefix(a, "hozo:"), strings.HasPrefix(b, "hozo:")
	if av != bv {
		if av {
			return 1
		}
		return -1
	}
	return strings.Compare(a, b)
}

// FileSetOrder は FileSet 登録順で並べ、未登録パスを後方に辞書順で並べる FileOrder を返す。
func FileSetOrder(fs *source.FileSet) FileOrder {
	index := make(map[string]int, fs.Len())
	for i := 0; i < fs.Len(); i++ {
		p := fs.Path(source.FileID(i))
		if _, ok := index[p]; !ok {
			index[p] = i
		}
	}
	return func(a, b string) int {
		ai, aok := index[a]
		bi, bok := index[b]
		switch {
		case aok && bok:
			return ai - bi
		case aok:
			return -1
		case bok:
			return 1
		}
		return strings.Compare(a, b)
	}
}

// Sort は診断をファイル順（ファイルなし先頭）→ 位置なし先頭 → Start → Code → Message の順で安定ソートする。
// order が nil なら PathOrder を使う。
func Sort(diags []Diagnostic, fs *source.FileSet, order FileOrder) {
	if order == nil {
		order = PathOrder
	}
	sort.SliceStable(diags, func(i, j int) bool {
		return compare(&diags[i], &diags[j], fs, order) < 0
	})
}

func compare(a, b *Diagnostic, fs *source.FileSet, order FileOrder) int {
	ap, bp := a.Path(fs), b.Path(fs)
	if ap != bp {
		switch {
		case ap == "":
			return -1
		case bp == "":
			return 1
		}
		if c := order(ap, bp); c != 0 {
			return c
		}
	}
	switch {
	case a.Span == nil && b.Span != nil:
		return -1
	case a.Span != nil && b.Span == nil:
		return 1
	case a.Span != nil && b.Span != nil && a.Span.Start != b.Span.Start:
		return int(a.Span.Start - b.Span.Start)
	}
	if c := strings.Compare(a.Code, b.Code); c != 0 {
		return c
	}
	return strings.Compare(a.Message, b.Message)
}
