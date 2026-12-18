package runtime

import (
	"fmt"
	"strings"
)

// Effect は効果の FQN（GO_REQ4）。
type Effect string

// Exception は生成例外型が実装するインターフェース（GO_REQ4）。
type Exception interface {
	error
	HozoException() string
}

// Violation は @valid.* 制約違反 1 件（GOVALID_REQ6）。Path はフィールド経路（scalar 自身は ""）。
type Violation struct {
	Path, Constraint string
}

func (v Violation) String() string {
	if v.Path == "" {
		return v.Constraint
	}
	return v.Path + ": " + v.Constraint
}

// ValidationError は Validate が返す非空の制約違反一覧（GOVALID_REQ6）。
type ValidationError struct {
	Violations []Violation
}

func (e *ValidationError) Error() string {
	parts := make([]string, len(e.Violations))
	for i, v := range e.Violations {
		parts[i] = v.String()
	}
	return "validation failed: " + strings.Join(parts, "; ")
}

// ClassificationError は分類で該当ケースなし（Hits 空）または複数該当（Hits 2 件以上）時のエラー（GO_REQ8）。
type ClassificationError struct {
	Classify string
	Hits     []string
}

func (e *ClassificationError) Error() string {
	if len(e.Hits) == 0 {
		return fmt.Sprintf("classification %s: no case matched", e.Classify)
	}
	return fmt.Sprintf("classification %s: %d cases matched (%s)", e.Classify, len(e.Hits), strings.Join(e.Hits, ", "))
}

// PredicateMismatchError は述語が返したケースと値の型が矛盾した際の panic 値（GO_REQ8、Exception 非実装）。
type PredicateMismatchError struct {
	Classify string
	Case     string
}

func (e *PredicateMismatchError) Error() string {
	return fmt.Sprintf("predicate mismatch: %s returned %s for a value that is not of the narrowed type", e.Classify, e.Case)
}

// MustNarrow は述語分類アーム冒頭で値の存在を確認し、偽なら *PredicateMismatchError で panic する。
func MustNarrow(ok bool, classify, cases string) {
	if !ok {
		panic(&PredicateMismatchError{Classify: classify, Case: cases})
	}
}

// MustNarrowTo は述語分類アーム冒頭で union 値が型 T であることを確認し、不一致なら *PredicateMismatchError で panic する。
func MustNarrowTo[T any](v any, classify, cases string) {
	if _, ok := v.(T); !ok {
		panic(&PredicateMismatchError{Classify: classify, Case: cases})
	}
}

// CaseError は効果の入口で絞り込み引数が期待ケースにない際のエラー（GO_REQ7、Exception 非実装）。
type CaseError struct {
	Effect, Param, Classify string
	Want                    []string
	Got                     string
}

func (e *CaseError) Error() string {
	return fmt.Sprintf("effect %s: argument %s is in case %s of %s, want %s", e.Effect, e.Param, e.Got, e.Classify, strings.Join(e.Want, ", "))
}
