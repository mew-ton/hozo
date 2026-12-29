package ir

func span(file string, l1, c1, l2, c2 int) Span {
	return Span{File: file, Start: Pos{Line: int64(l1), Col: int64(c1)}, End: Pos{Line: int64(l2), Col: int64(c2)}}
}
