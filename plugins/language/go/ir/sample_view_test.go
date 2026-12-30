package ir

import (
	"encoding/json"
)

func sampleView() *View {
	p := sampleProgram()
	return &View{
		Version: Version,
		Viewer:  "browser",
		Config: NamespaceConfig{Index: 1, Language: "go", Base: "go", Out: "gen/browser", Dir: "gen/browser", Transpilers: []string{"go", "go-cli"},
			Options:         TranspilerOptions{"go-cli": {"z": true, "a": json.Number("1"), "nested": map[string]any{"y": "s", "x": json.Number("1.5")}}},
			Seams:           map[string]string{"rate.limited": "go-ratelimit"},
			LanguageOptions: TranspilerOptions{"go-cli": {"fills": []any{"validate"}}}},
		Files: []string{"browser.hozo", "server.hozo", "hozo:plugin/http/spec/http.hozo"},
		// server は二つの単位が出力する（設定の順）。server.admin は server の単位の対象で、Dir(U, server.admin) は
		// <out>/admin（plugins/language/spec/config.hozo「単位の対象」）
		Namespaces: map[string][]NamespaceConfig{
			"browser": {{Index: 1, Language: "go", Base: "go", Out: "gen/browser", Dir: "gen/browser", Transpilers: []string{"go", "go-cli"},
				Options:         TranspilerOptions{"go-cli": {"z": true, "a": json.Number("1"), "nested": map[string]any{"y": "s", "x": json.Number("1.5")}}},
				Seams:           map[string]string{"rate.limited": "go-ratelimit"},
				LanguageOptions: TranspilerOptions{"go-cli": {"fills": []any{"validate"}}}}},
			"server": {
				{Index: 2, Language: "go", Base: "go", Out: "gen/server", Dir: "gen/server", Transpilers: []string{"go", "go-http-server"}},
				{Index: 3, Language: "go", Base: "go", Out: "cmd/gen", Dir: "cmd/gen", Transpilers: []string{"go", "go-cli"}},
			},
			"server.admin": {
				{Index: 2, Language: "go", Base: "go", Out: "gen/server", Dir: "gen/server/admin", Transpilers: []string{"go", "go-http-server"}},
				{Index: 3, Language: "go", Base: "go", Out: "cmd/gen", Dir: "cmd/gen/admin", Transpilers: []string{"go", "go-cli"}},
			},
		},
		Program: *p,
		// 入口ごとの、求めるケース（plugins/language/spec/check.hozo「入口ごとの、求めるケース」）: 形を確かめるための、手で組んだもの
		Entries: []Entry{
			{Op: "browser.open", Normal: true,
				Sources: []EntrySource{
					{Exception: "server.Unauthorized", Kind: SourceExternal, Label: "server.page", Name: "server.page",
						Steps: []EntryStep{{Verb: StepThrows, Kind: StepOp, Name: "server.page", Exception: "server.Unauthorized"}}},
					{Exception: "browser.Stale", Kind: SourceArm, Label: "browser.open@browser.guarded.Shut", Name: "browser.open", Decorator: "browser.guarded",
						Cases: []string{"Shut"}, Steps: []EntryStep{
							{Via: []string{"store"}, Verb: StepNone, Kind: StepRead, Name: "store.first"},
							{Verb: StepIs, Kind: StepClassify, Name: "browser.Gate", Case: "Shut"}}},
					{Exception: "browser.Limited", Kind: SourceDecorator, Label: "browser.open@rate.limited", Name: "browser.open", Decorator: "rate.limited",
						Steps: []EntryStep{{Verb: StepThrows, Kind: StepDecorator, Name: "browser.open", Decorator: "rate.limited", Exception: "browser.Limited"}}},
					{Exception: "browser.Lost", Kind: SourceUnknown, Why: "出どころが、流れの中に、見つからない"},
				},
				Caught: []EntrySource{
					{Exception: "store.Missing", Kind: SourceLeaf, Label: "store.pick", Name: "store.pick", Why: "同じ出どころが、受ける文の外でも、呼ばれる"},
				}},
			{Op: "browser.sync", Blocked: "名前空間 store を出力する、基底 go の単位が、二つ以上ある"},
		},
		Ops: ViewedSignatures{
			"server.page": Viewed(Signature{Exceptions: []string{"server.Unauthorized"}},
				[]OpParam{{Name: "id", Type: Int(), Span: span("server.hozo", 51, 9, 51, 16)}}, nil),
			"server.findUser": Viewed(Must[Op](p.Lookup("server.findUser")).Signature,
				[]OpParam{{Name: "in", Type: Ref("browser.findUser$in"), Span: span("server.hozo", 47, 15, 47, 22)}},
				[]BoundPosition{{Path: []string{"in", "token"}, State: "db"}}),
			"server.notify": {},
			"server.record": Viewed(Must[Op](p.Lookup("server.record")).Signature,
				[]OpParam{{Name: "in", Type: Ref("server.User"), Span: span("server.hozo", 48, 100, 48, 115)}}, nil),
		},
	}
}

// yes は、真の、省略可能な真偽の項目の値。
func yes() *bool {
	v := true
	return &v
}
