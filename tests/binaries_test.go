package tests

import (
	"bytes"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"
)

// TestNoCommittedBinaries は、コミットされたファイルに、実行ファイル（ELF、Mach-O、PE）が、ないこと。main パッケージを一つだけ持つ
// ディレクトリで `go build ./...` を走らせると、そのディレクトリに、実行ファイルができる: 気づかずに、コミットしやすい。
// git がなければ、飛ばす。
func TestNoCommittedBinaries(t *testing.T) {
	if _, err := exec.LookPath("git"); err != nil {
		t.Skip("git がない")
	}
	repo, err := filepath.Abs("..")
	if err != nil {
		t.Fatal(err)
	}
	cmd := exec.Command("git", "ls-files", "-z")
	cmd.Dir = repo
	out, err := cmd.Output()
	if err != nil {
		t.Skipf("git ls-files が失敗した（リポジトリの外）: %v", err)
	}
	magics := [][]byte{{0x7f, 'E', 'L', 'F'}, {0xfe, 0xed, 0xfa, 0xce}, {0xfe, 0xed, 0xfa, 0xcf}, {0xcf, 0xfa, 0xed, 0xfe}, {0xca, 0xfe, 0xba, 0xbe}, {'M', 'Z', 0x90, 0x00}}
	checked := 0
	for _, name := range strings.Split(strings.TrimRight(string(out), "\x00"), "\x00") {
		f, err := os.Open(filepath.Join(repo, filepath.FromSlash(name)))
		if err != nil {
			continue // コミットされているが、作業ツリーにないファイル（消している途中）
		}
		head := make([]byte, 4)
		n, _ := f.Read(head)
		f.Close()
		checked++
		for _, m := range magics {
			if n == 4 && bytes.Equal(head, m) {
				t.Errorf("%s は、実行ファイル。コミットしない（git rm --cached で外す）", name)
			}
		}
	}
	if checked < 100 {
		t.Errorf("見たファイルが %d 個しかない", checked)
	}
}
