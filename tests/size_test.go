package tests

import (
	"bytes"
	"io/fs"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// maxLines は、手で書く Go と Rust のファイル一つの、行数の上限。
const maxLines = 500

// oversized は、上限を超えている手書きのファイルと、その行数の上限: 今より増やさない。分けて上限に収めたら、ここから消す。
var oversized = map[string]int{
	"apps/analyzer/src/ambient/hozo/analyzer.rs":             664,
	"apps/analyzer/src/applied.rs":                           603,
	"apps/analyzer/src/arguments.rs":                         529,
	"apps/analyzer/src/bodies/fitting.rs":                    577,
	"apps/analyzer/src/bodies/mod.rs":                        687,
	"apps/analyzer/src/bodies/types.rs":                      541,
	"apps/analyzer/src/built.rs":                             908,
	"apps/analyzer/src/classifies.rs":                        957,
	"apps/analyzer/src/decorators.rs":                        570,
	"apps/analyzer/src/entries.rs":                           991,
	"apps/analyzer/src/grammar.rs":                           1120,
	"apps/analyzer/src/headed.rs":                            958,
	"apps/analyzer/src/lib.rs":                               649,
	"apps/analyzer/src/models.rs":                            723,
	"apps/analyzer/src/names.rs":                             531,
	"apps/analyzer/src/resolve.rs":                           546,
	"apps/analyzer/src/signed/mod.rs":                        836,
	"apps/analyzer/src/wiring.rs":                            873,
	"apps/analyzer/tests/cases/program.rs":                   908,
	"apps/analyzer/tests/cases/req001.rs":                    887,
	"apps/analyzer/tests/cases/req002_004.rs":                592,
	"apps/analyzer/tests/cases/req005_006.rs":                848,
	"apps/analyzer/tests/cases/req008.rs":                    672,
	"apps/analyzer/tests/cases/req013.rs":                    614,
	"apps/analyzer/tests/cases/req014_015.rs":                767,
	"apps/analyzer/tests/cases/req016_018.rs":                605,
	"apps/analyzer/tests/cases/req019_020.rs":                800,
	"apps/analyzer/tests/cases/req021_022.rs":                882,
	"apps/analyzer/tests/cases/req023_026.rs":                775,
	"apps/analyzer/tests/cases/req027_029.rs":                705,
	"apps/analyzer/tests/cases/req030_036.rs":                830,
	"apps/analyzer/tests/cases/req037_042.rs":                775,
	"apps/analyzer/tests/cases/req043_045.rs":                804,
	"apps/analyzer/tests/cases/req046_054.rs":                883,
	"apps/analyzer/tests/cases/req055_058.rs":                766,
	"apps/analyzer/tests/cases/req059_061.rs":                753,
	"apps/analyzer/tests/cases/req062_063.rs":                651,
	"apps/analyzer/tests/cases/req064_065.rs":                720,
	"apps/analyzer/tests/cases/req066_068.rs":                773,
	"apps/analyzer/tests/cases/req069_073.rs":                841,
	"apps/analyzer/tests/cases/req074_085.rs":                869,
	"apps/analyzer/tests/cases/req086_098.rs":                890,
	"apps/analyzer/tests/cases/req099_104.rs":                887,
	"apps/analyzer/tests/cases/req105_111.rs":                763,
	"apps/analyzer/tests/cases/said.rs":                      646,
	"apps/analyzer/tests/cases/trees.rs":                     721,
	"apps/analyzer/tests/cases/wants.rs":                     672,
	"apps/analyzer/tests/common/mod.rs":                      1070,
	"apps/analyzer/tests/testkit.rs":                         1822,
	"apps/config/src/lib.rs":                                 831,
	"apps/config/tests/requirements.rs":                      3940,
	"apps/config/tests/testkit.rs":                           3528,
	"apps/language-server/tests/server.rs":                   799,
	"apps/lint/src/body.rs":                                  680,
	"apps/lint/src/exported.rs":                              520,
	"apps/lint/src/lib.rs":                                   576,
	"apps/lint/src/signed.rs":                                579,
	"apps/lint/tests/requirements.rs":                        2081,
	"apps/lint/tests/testkit.rs":                             2302,
	"apps/plugin-host/tests/requirements.rs":                 747,
	"cli/src/files.rs":                                       541,
	"cli/tests/cases/req011a.rs":                             746,
	"cli/tests/cases/req011b.rs":                             715,
	"cli/tests/cases/req012_014.rs":                          706,
	"cli/tests/cases/req015_021.rs":                          816,
	"cli/tests/cases/req022_026.rs":                          855,
	"cli/tests/requirements.rs":                              756,
	"cli/tests/testkit.rs":                                   1686,
	"plugins/db/dbvocab/dbvocab.go":                          765,
	"plugins/go-cli/internal/gocli/golden_test.go":           632,
	"plugins/go-cli/internal/gocli/render.go":                779,
	"plugins/go-design/internal/godesign/fixtures_test.go":   504,
	"plugins/go-design/internal/godesign/golden_test.go":     689,
	"plugins/go-http/internal/gohttp/fixtures_test.go":       502,
	"plugins/go-http/internal/gohttp/golden_test.go":         719,
	"plugins/go-http/internal/gohttp/testfile.go":            696,
	"plugins/go-http/internal/gohttp/testfile_test.go":       625,
	"plugins/go/golang/shape.go":                             631,
	"plugins/go/internal/gobase/wiring.go":                   2992,
	"plugins/go/runtime/json.go":                             690,
	"plugins/go/runtime/json_test.go":                        607,
	"plugins/http/httpvocab/httpvocab.go":                    724,
	"plugins/language/go/ir/json_test.go":                    1103,
	"plugins/language/go/ir/sample_test.go":                  757,
	"plugins/language/go/sdk/plugin_test.go":                 668,
	"plugins/rust-design/internal/rustdesign/emit.go":        548,
	"plugins/rust-design/internal/rustdesign/golden_test.go": 523,
	"plugins/rust/internal/rustbase/emit.go":                 744,
	"plugins/rust/internal/rustbase/match.go":                859,
	"plugins/rust/internal/rustbase/props_test.go":           685,
	"plugins/rust/internal/rustbase/testkit.go":              727,
	"plugins/rust/internal/rustbase/wiring.go":               690,
	"plugins/rust/runtime/src/cli.rs":                        908,
	"plugins/rust/runtime/src/json.rs":                       1875,
	"tests/samples_test.go":                                  1187,
	"tests/webide_flows_test.go":                             605,
}

// TestFileSizes は、手で書く Go と Rust のファイルが、行数の上限（maxLines。oversized のファイルは、その値）を超えないこと。
// 生成したファイル（先頭の行が `// Code generated`）、テストの入力と期待出力（testdata、サンプル、コーパス）は、数えない。
func TestFileSizes(t *testing.T) {
	root := filepath.Join("..")
	seen := map[string]bool{}
	err := filepath.WalkDir(root, func(path string, d fs.DirEntry, err error) error {
		if err != nil {
			return err
		}
		rel := filepath.ToSlash(strings.TrimPrefix(path, root+string(filepath.Separator)))
		if d.IsDir() {
			switch {
			case strings.HasPrefix(d.Name(), ".") && path != root, d.Name() == "target", d.Name() == "node_modules", d.Name() == "testdata",
				rel == "tests/samples", rel == "cli/tests/corpus":
				return filepath.SkipDir
			}
			return nil
		}
		if ext := filepath.Ext(path); ext != ".go" && ext != ".rs" {
			return nil
		}
		data, err := os.ReadFile(path)
		if err != nil {
			return err
		}
		if bytes.HasPrefix(data, []byte("// Code generated")) {
			return nil
		}
		lines := bytes.Count(data, []byte("\n"))
		limit, listed := oversized[rel]
		seen[rel] = listed
		switch {
		case listed && lines <= maxLines:
			t.Errorf("%s は %d 行で、上限 %d 行に収まっている: oversized から消す", rel, lines, maxLines)
		case listed && lines > limit:
			t.Errorf("%s は %d 行: oversized の上限 %d 行を超えた。足す分は、別のファイルに書く", rel, lines, limit)
		case !listed && lines > maxLines:
			t.Errorf("%s は %d 行: 上限 %d 行を超えた。ファイルを分ける", rel, lines, maxLines)
		}
		return nil
	})
	if err != nil {
		t.Fatal(err)
	}
	for rel := range oversized {
		if !seen[rel] {
			t.Errorf("oversized の %s が、ない", rel)
		}
	}
}
