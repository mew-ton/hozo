// Package source はソースファイル集合とバイトオフセット／1 始まり行・列（コードポイント単位）の相互変換を担う。
package source

import (
	"sort"
	"unicode/utf8"
)

type FileID int

type Offset int

// Span はファイル内の半開バイト区間 [Start, End)。
type Span struct {
	File  FileID
	Start Offset
	End   Offset
}

// Pos は 1 始まりの行番号と Unicode コードポイント単位の列番号。
type Pos struct {
	Line int
	Col  int
}

type file struct {
	path    string
	content []byte
	lines   []Offset // 各行の先頭バイトオフセット（lines[0] == 0）
}

// FileSet は登録済みファイルの集合（ゼロ値で使用可能）。
type FileSet struct {
	files []*file
}

func NewFileSet() *FileSet {
	return &FileSet{}
}

// Add はファイルを登録し、0 始まりの FileID を返す。
func (fs *FileSet) Add(path string, content []byte) FileID {
	f := &file{path: path, content: content, lines: []Offset{0}}
	for i, b := range content {
		if b == '\n' {
			f.lines = append(f.lines, Offset(i+1))
		}
	}
	fs.files = append(fs.files, f)
	return FileID(len(fs.files) - 1)
}

func (fs *FileSet) Len() int {
	return len(fs.files)
}

func (fs *FileSet) Path(id FileID) string {
	if f := fs.get(id); f != nil {
		return f.path
	}
	return ""
}

func (fs *FileSet) Content(id FileID) []byte {
	if f := fs.get(id); f != nil {
		return f.content
	}
	return nil
}

// Position はバイトオフセットを 1 始まりの行・列へ変換する（範囲外はファイル末尾へクランプ）。
func (fs *FileSet) Position(id FileID, off Offset) Pos {
	f := fs.get(id)
	if f == nil {
		return Pos{Line: 1, Col: 1}
	}
	if off < 0 {
		off = 0
	}
	if int(off) > len(f.content) {
		off = Offset(len(f.content))
	}
	i := sort.Search(len(f.lines), func(i int) bool { return f.lines[i] > off }) - 1
	start := f.lines[i]
	col := utf8.RuneCount(f.content[start:off]) + 1
	return Pos{Line: i + 1, Col: col}
}

// Offset は 1 始まりの行・列（コードポイント単位）をバイトオフセットへ逆変換する（範囲外は行末／ファイル末尾へクランプ）。
func (fs *FileSet) Offset(id FileID, pos Pos) Offset {
	f := fs.get(id)
	if f == nil {
		return 0
	}
	line := pos.Line
	if line < 1 {
		line = 1
	}
	if line > len(f.lines) {
		return Offset(len(f.content))
	}
	off := int(f.lines[line-1])
	for col := 1; col < pos.Col && off < len(f.content); col++ {
		if f.content[off] == '\n' {
			break
		}
		_, n := utf8.DecodeRune(f.content[off:])
		off += n
	}
	return Offset(off)
}

func (fs *FileSet) get(id FileID) *file {
	if int(id) < 0 || int(id) >= len(fs.files) {
		return nil
	}
	return fs.files[id]
}
