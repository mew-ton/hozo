// 仕様の外の値（app.hozo の ambient）。人が書く（plugins/go/spec/go.hozo の Requirement.GO_REQ4 の「exception」の ambient の行）。

package types

// Fallback は ambient app.fallback。
const Fallback = "fallback"

// Bounds は ambient app.bounds。
var Bounds = Limits{Max: 3}
