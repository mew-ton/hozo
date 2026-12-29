package tests

import (
	"bytes"
	"fmt"
	"path"
	"strings"
	"testing"
)

// testTranspilers は、トランスパイラのブラックボックスのテスト（CONTRIBUTING.md「トランスパイラのテスト」）:
// サンプルの入力を一時ディレクトリに写し、本物の hozo.toml のまま、サンプルの中のプラグインと、リポジトリの plugins/ の
// プラグインのトランスパイラで、hozoc build を一度だけ走らせる。書き出されたファイルを、サブテストが分けて、
// サンプルの期待する出力とバイト単位で比べる。
//
//   - transpilers/<名前>: sample.json の、そのトランスパイラの files が、どれも書き出され、期待する出力と同じ。
//     失敗が、どのトランスパイラのものかが分かり、一つ実装するごとに、その分が通る。
//   - transpilers/all: 出力の全体が同じ。どのトランスパイラの files にもないファイルが書かれていない。期待する出力の
//     ファイルが、すべて書かれている。出力先ごとの記録が同じ。
//
// まだないトランスパイラ（absent）は、ファイルを返さない代役に置き換えて、hozoc build を走らせる（どのトランスパイラも、自分の
// 出力の View だけから応答を作るので、あるトランスパイラの出力は、代役がいても変わらない。plugins/language/spec/plugin-protocol.hozo「起動」）。
// その transpilers/<名前> は、足りないものを名指しして飛ばし、transpilers/all は、トランスパイラがそろった単位の出力先だけを比べる
// （completeOuts。そろった単位がなければ、飛ばす）。本物の hozo.toml で走らせられない（blocked）か、
// 動かせるトランスパイラが一つもなければ、どのサブテストも飛ばす。期待する出力が仕様なので、-update では書き直さない。
func (s *sampleProject) testTranspilers(t *testing.T) {
	var got, want map[string][]byte
	runnable := s.ahead == "" && len(s.blocked) == 0 && len(s.absent) < len(s.files)
	if runnable {
		got, want = s.emit(t), s.expected(t)
	}
	for _, name := range s.names() {
		t.Run(name, func(t *testing.T) {
			s.skipIfAhead(t, "hozoc build を、このサンプルに掛けられない")
			s.skipIfBlocked(t, "hozoc build を、このサンプルに掛けられない")
			if why, absent := s.absent[name]; absent {
				t.Skipf("飛ばす（トランスパイラ %s を動かせない）。足りないもの:\n  - %s\nそろえば、何も変えずに走る", name, why)
			}
			for _, p := range s.files[name] {
				w, inWant := want[p]
				g, inGot := got[p]
				switch {
				case !inWant:
					t.Errorf("%s/%s: %s が出すはずのファイルが、期待する出力にない（%s）", s.dir, p, name, sampleManifestFile)
				case !inGot:
					t.Errorf("%s/%s は期待する出力にあるが、emit は書かない（%s のファイル）", s.dir, p, name)
				case !bytes.Equal(w, g):
					t.Errorf("%s/%s が期待する出力と違う（%s のファイル）:\n%s", s.dir, p, name, firstDiff(string(w), string(g)))
				}
			}
			// このトランスパイラのファイルでないものを、このトランスパイラの名前で書いていないこと（ほかのトランスパイラが代役の間も、
			// 余分なファイルを見逃さない）: 書かれたファイルは、どれも、動かせるどれかのトランスパイラのもの
			if len(s.absent) > 0 {
				for _, p := range sortedKeys(got) {
					if path.Base(p) == outputsFile {
						continue
					}
					if owner := s.owner[p]; owner == "" || s.absent[owner] != "" {
						t.Errorf("%s/%s は emit が書くが、動かせるどのトランスパイラのファイルでもない（%s）", s.dir, p, sampleManifestFile)
					}
				}
			}
		})
	}
	t.Run(transpilersAll, func(t *testing.T) {
		s.skipIfAhead(t, "hozoc build を、このサンプルに掛けられない")
		s.skipIfBlocked(t, "hozoc build を、このサンプルに掛けられない")
		// まだないトランスパイラを持つ単位の出力先は、比べない（その出力先の出力は、そろわないと、同じにならない）。
		// どの単位も、そろっていなければ、飛ばす
		complete, lacking := s.completeOuts()
		if len(complete) == 0 {
			t.Skipf("飛ばす（出力の全体は、トランスパイラがそろった単位の出力先で比べる。そろった単位が、ない）。足りないもの:\n  - %s\nそろえば、何も変えずに走る",
				strings.Join(s.absentReasons(), "\n  - "))
		}
		if len(lacking) > 0 {
			t.Logf("まだないトランスパイラを持つ単位の出力先は、比べていない: %s。足りないもの:\n  - %s\nそろえば、何も変えずに比べる",
				strings.Join(lacking, "、"), strings.Join(s.absentReasons(), "\n  - "))
		}
		for _, p := range sortedKeys(want, got) {
			if s.handwritten[p] {
				continue // 人が書いて置くファイル（sample.json の handwritten）は、出力ではない
			}
			if out := outOf(p, append(append([]string{}, complete...), lacking...)); containsString(lacking, out) {
				continue
			}
			w, inWant := want[p]
			g, inGot := got[p]
			isRecord := path.Base(p) == outputsFile
			switch {
			case !inWant && s.owner[p] == "":
				t.Errorf("%s/%s は emit が書くが、%s のどのトランスパイラのファイルでもない", s.dir, p, sampleManifestFile)
			case !inWant:
				t.Errorf("%s/%s は emit が書くが、期待する出力にない", s.dir, p)
			case !inGot:
				t.Errorf("%s/%s は期待する出力にあるが、emit は書かない", s.dir, p)
			case isRecord && !bytes.Equal(w, g):
				t.Errorf("%s/%s（出力先ごとの記録）が期待する出力と違う:\n%s", s.dir, p, firstDiff(string(w), string(g)))
			}
			// 記録でないファイルの内容の違いは、transpilers/<名前> が、持ち主のトランスパイラの名前で報告する
		}
	})
}

// completeOuts は、単位の out を、単位のトランスパイラがどれも動かせるもの（complete）と、まだないトランスパイラを持つもの
// （lacking）に分ける（設定の順）。
func (s *sampleProject) completeOuts() (complete, lacking []string) {
	for _, u := range s.cfg.Units {
		missing := false
		for _, name := range u.Transpilers {
			_, absent := s.absent[name]
			missing = missing || absent
		}
		if missing {
			lacking = append(lacking, u.Out)
		} else {
			complete = append(complete, u.Out)
		}
	}
	return complete, lacking
}

// outOf は、パス p を下に持つ、いちばん深い出力先（outs のうち）。なければ ""。
func outOf(p string, outs []string) string {
	best := ""
	for _, out := range outs {
		if pathUnder(p, out) && len(out) > len(best) {
			best = out
		}
	}
	return best
}

// emit は、サンプルの入力を一時ディレクトリに写して hozoc build を走らせ、書き出されたファイル（入力になかったもの）を、
// サンプルのルートからの相対パス → 内容で返す。
func (s *sampleProject) emit(t *testing.T) map[string][]byte {
	t.Helper()
	root, env := s.project(t)
	before := readTree(t, root)
	var stdout, stderr bytes.Buffer
	if code := hozocMainEnv(s.hozoc, root, env, []string{"build"}, &stdout, &stderr); code != 0 {
		t.Fatalf("hozoc build の終了コード %d\n%s%s", code, stdout.String(), stderr.String())
	}
	got := readTree(t, root)
	for p := range before {
		delete(got, p)
	}
	return got
}

// coverageArgs は、カバレッジのファイル file を、求めるテストと突き合わせる引数。
func (c *hozocCommand) coverageArgs(file string) []string {
	return []string{"coverage-analyze", "--coverage", file}
}

// ranTests は、成功の標準出力から、走ったテストを読む。
func (c *hozocCommand) ranTests(stdout []byte) ([]string, error) {
	var ran []string
	for _, line := range strings.Split(string(stdout), "\n") {
		if name, ok := strings.CutPrefix(line, "ran: "); ok {
			ran = append(ran, name)
		}
	}
	return ran, nil
}

// testError は、error の診断の、エラーコードと、メッセージ。
type testError struct{ code, message string }

// testErrors は、終了コード 4 の標準エラーから、error の診断を読む。
func (c *hozocCommand) testErrors(stderr []byte) ([]testError, error) {
	var errors []testError
	for _, line := range strings.Split(string(stderr), "\n") {
		_, rest, ok := strings.Cut(line, ": error[")
		if !ok {
			continue
		}
		code, message, ok := strings.Cut(rest, "]: ")
		if !ok {
			return nil, fmt.Errorf("診断の行でない: %s", line)
		}
		errors = append(errors, testError{code, message})
	}
	return errors, nil
}
