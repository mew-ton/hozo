package pwgen

import (
	"slices"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/playwright/e2eapp"
)

// fixedFixtures は、アクターのフィクスチャと当たってはいけない名前（PLAYWRIGHT_REQ21）。
var fixedFixtures = []string{"apps", "databases", "resetDatabase", "browser", "browserName", "context", "page", "request"}

// checkNames は、ユースケースの名前と、アクターのフィクスチャの名前が当たらないことを検査する（PLAYWRIGHT_REQ21）。
func (g *generator) checkNames(pl *plan, flows []*ir.Op) {
	seen := map[string]string{}
	if len(g.seeds) > 0 {
		seen["resetDatabase"] = "database.ts の resetDatabase"
	}
	for _, f := range flows {
		if prev, dup := seen[last(f.Name)]; dup {
			g.errorf(codeNames, f.Name, "名前 %s が当たる: %s とフロー %s（テストのファイルの名前が一つに決まらない）", last(f.Name), prev, f.Name)
			continue
		}
		seen[last(f.Name)] = "フロー " + f.Name
	}
	names := make([]string, 0, len(pl.usecases))
	for n := range pl.usecases {
		names = append(names, n)
	}
	slices.Sort(names)
	for _, n := range names {
		if prev, dup := seen[last(n)]; dup {
			g.errorf(codeNames, n, "名前 %s が当たる: %s と op %s（usecases.ts とテストのファイルの名前が一つに決まらない）", last(n), prev, n)
			continue
		}
		seen[last(n)] = "op " + n
	}
	for _, c := range expected(pl) {
		if prev, dup := seen[last(c)]; dup {
			g.errorf(codeNames, c, "名前 %s が当たる: %s と分類 %s（テストのファイルの名前が一つに決まらない）", last(c), prev, c)
			continue
		}
		seen[last(c)] = "分類 " + c
	}
	actors := map[string]string{}
	for _, f := range fixedFixtures {
		actors[f] = "フィクスチャ " + f
	}
	for _, a := range pl.actors {
		if prev, dup := actors[fixture(a)]; dup {
			g.errorf(codeNames, a, "アクターのフィクスチャの名前 %s が当たる: %s とアクター %s", fixture(a), prev, a)
			continue
		}
		actors[fixture(a)] = "アクター " + a
	}
}

// checkDrivers は、アプリを出すドライバが U にあることを検査する（PLAYWRIGHT_REQ22）。
func (g *generator) checkDrivers(apps []e2eapp.App) {
	for _, a := range apps {
		switch {
		case len(a.Drivers) > 1:
			g.errorf(codeInternal, a.Usecases[0], "まだ実装していない: 二つ以上の媒体（%v）の入口を持つアプリ %s", a.Drivers, a.Name)
		case len(a.Drivers) == 1 && !slices.Contains(g.view.Config.Transpilers, a.Drivers[0]):
			g.errorf(codeDriver, a.Usecases[0], "アプリ %s の一歩を出すドライバ %s が、この単位の transpilers にない（足すのは %s）", a.Name, a.Drivers[0], a.Drivers[0])
		}
	}
}
