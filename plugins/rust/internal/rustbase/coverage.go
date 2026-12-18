package rustbase

import (
	"fmt"
	"regexp"
	"sort"
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/plugin"
)

// LCOV（cargo llvm-cov --lcov）から要求ファイルの実行済み行範囲を抽出する（RUST_REQ12）。

var lcovTag = regexp.MustCompile(`^[A-Z]+:`)

type lcovRecord struct {
	path  string
	lines map[int64]int64
}

// readLCOV は LCOV 形式を解析する（先頭非空行が TN: / SF: でなければ recognized=false）。
func readLCOV(content string) (records []*lcovRecord, recognized bool, err error) {
	lines := strings.Split(strings.ReplaceAll(content, "\r\n", "\n"), "\n")
	first := true
	var cur *lcovRecord
	for i, line := range lines {
		line = strings.TrimSpace(line)
		if line == "" {
			continue
		}
		if first {
			first = false
			if !strings.HasPrefix(line, "TN:") && !strings.HasPrefix(line, "SF:") {
				return nil, false, nil
			}
		}
		switch {
		case strings.HasPrefix(line, "SF:"):
			cur = &lcovRecord{path: strings.ReplaceAll(strings.TrimPrefix(line, "SF:"), `\`, "/"), lines: map[int64]int64{}}
			records = append(records, cur)
		case strings.HasPrefix(line, "DA:"):
			if cur == nil {
				return nil, true, fmt.Errorf("%d 行目: SF: の前に DA: がある", i+1)
			}
			parts := strings.Split(strings.TrimPrefix(line, "DA:"), ",")
			if len(parts) < 2 || len(parts) > 3 {
				return nil, true, fmt.Errorf("%d 行目: DA: の形が、DA:<行>,<回数>[,<検査の値>] でない: %s", i+1, line)
			}
			n, errLine := strconv.ParseInt(parts[0], 10, 64)
			count, errCount := strconv.ParseInt(parts[1], 10, 64)
			if errLine != nil || errCount != nil || n < 1 || count < 0 {
				return nil, true, fmt.Errorf("%d 行目: DA: の行か回数が、数でない: %s", i+1, line)
			}
			cur.lines[n] += count
		case line == "end_of_record":
			cur = nil
		case lcovTag.MatchString(line):
		default:
			return nil, true, fmt.Errorf("%d 行目: LCOV の行でない: %s", i+1, line)
		}
	}
	return records, !first, nil
}

// Coverage は SF パスが一致または `/<file>` で終わる記録を統合して実行行範囲を返す。
func Coverage(req *plugin.CoverageRequest) (*plugin.CoverageResponse, error) {
	records, recognized, err := readLCOV(req.Coverage.Content)
	if err != nil {
		return nil, fmt.Errorf("%s: %w", req.Coverage.Path, err)
	}
	if !recognized {
		return &plugin.CoverageResponse{Recognized: false}, nil
	}
	resp := &plugin.CoverageResponse{Recognized: true}
	for _, f := range req.Files {
		measured := false
		hit := map[int64]bool{}
		for _, r := range records {
			if r.path != f && !strings.HasSuffix(r.path, "/"+f) {
				continue
			}
			measured = true
			for n, count := range r.lines {
				if count > 0 {
					hit[n] = true
				}
			}
		}
		if !measured {
			continue
		}
		ns := make([]int64, 0, len(hit))
		for n := range hit {
			ns = append(ns, n)
		}
		sort.Slice(ns, func(i, j int) bool { return ns[i] < ns[j] })
		cf := plugin.CoveredFile{Path: f, Lines: []plugin.LineRange{}}
		for _, n := range ns {
			cf.Lines = append(cf.Lines, plugin.LineRange{Start: n, End: n})
		}
		resp.Files = append(resp.Files, cf)
	}
	return resp, nil
}
