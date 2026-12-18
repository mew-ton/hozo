package gosqlite

import "github.com/mew-ton/hozo/plugins/go/golang"

// 生成する公開識別子同士および基底公開名との衝突検査（GOSQL_REQ14）。

type owned struct {
	what string // メッセージに書く、生んだもの（「model store.Schema」）
	at   string // 診断の位置にする宣言の FQN（宣言が生んだ名前でなければ ""）
	ours bool   // このトランスパイラの名前か（そうでなければ、基底の名前）
}

func (e *emitter) baseNames() map[string]owned {
	names := map[string]owned{}
	for _, n := range golang.PublicNames(e.view) {
		if _, dup := names[n.Name]; !dup {
			names[n.Name] = owned{what: n.What, at: n.Decl}
		}
	}
	return names
}

// checkNames は公開識別子衝突を検査し、衝突元宣言の位置で GOSQL_REQ14 を報告する。
func (e *emitter) checkNames() {
	if len(e.units) == 0 {
		return
	}
	names := e.baseNames()
	type public struct{ name, what, at string }
	ours := []public{
		{"Schema", "go-sqlite の定数 Schema", ""},
		{"CreateTables", "go-sqlite の関数 CreateTables", ""},
		{"Querier", "go-sqlite の型 Querier", ""},
		{"Conn", "go-sqlite の関数 Conn", ""},
	}
	for _, u := range e.units {
		ours = append(ours,
			public{u.goName, "go-sqlite の型 " + u.goName + "（状態 " + u.fqn + "）", u.fqn},
			public{"New" + u.goName, "go-sqlite の関数 New" + u.goName + "（状態 " + u.fqn + "）", u.fqn})
	}
	if len(e.seams) > 0 {
		at := e.seams[0].Op
		ours = append(ours,
			public{"DbSeams", "go-sqlite の型 DbSeams（@db.transaction の継ぎ目）", at},
			public{"NewDbSeams", "go-sqlite の関数 NewDbSeams（@db.transaction の継ぎ目）", at})
	}
	for _, p := range ours {
		prev, taken := names[p.name]
		if !taken {
			names[p.name] = owned{what: p.what, at: p.at, ours: true}
			continue
		}
		at := prev.at
		if at == "" || prev.ours {
			at = p.at
		}
		e.errorf(codeSQLCollision, at, "入口のパッケージ（%s）の名前 %s が当たる: %s と %s（直すのは仕様の名前）", e.view.Config.Dir, p.name, prev.what, p.what)
	}
}
