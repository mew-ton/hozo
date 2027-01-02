package tslang

import "strings"

// OpsFile は、出力 (U, N) の op と実装を受け取る口のファイルの名前（TS_REQ12）。
const OpsFile = "ops.ts"

// 口と関数の名前（TS_REQ12）。
const (
	OpsIface    = "Ops"
	LeavesIface = "Leaves"
	DepsIface   = "Deps"
	CreateFunc  = "create"
	LeavesKey   = "leaves"
	CallsParam  = "calls"
)

// シームの口と、Deps のキー（TS_REQ23）。
const (
	SeamsIface = "Seams"
	SeamsKey   = "seams"
	// AmbientIface と AmbientKey は、配線が読む ambient の値を受け取る口と、その Deps のキー（TS_REQ12）。
	AmbientIface = "Ambient"
	AmbientKey   = "ambient"
)

// SeamMethod は、op の FQN op に付いたデコレータの FQN decorator の、Seams のメソッドの名前（TS_REQ23）: `login` と `rate.limited` は
// `loginRateLimited`。
func SeamMethod(op, decorator string) string {
	name := last(op)
	for _, seg := range strings.Split(decorator, ".") {
		name += upper(seg)
	}
	return name
}

// ParamName は、op、read、効果の引数の名前（TS_REQ3）。
func ParamName(name string) string {
	if reserved[name] {
		return name + "_"
	}
	return name
}

// StateIface は、基本状態 fqn の状態ストアの interface の名前: `users` は `UsersState`。
func StateIface(fqn string) string { return upper(last(fqn)) + "State" }

// CallsIface は、calls の op fqn の口の名前: `checkout` は `CheckoutCalls`。
func CallsIface(fqn string) string { return upper(last(fqn)) + "Calls" }

// NamespaceIface は、別の名前空間 m の口の名前: `shop.admin` は `ShopAdminOps`。
func NamespaceIface(m string) string {
	var b strings.Builder
	for _, s := range strings.Split(m, ".") {
		b.WriteString(upper(s))
	}
	return b.String() + OpsIface
}

// MethodKey は、interface とオブジェクトのリテラルの、メソッドの名前 name の書き方（TS_REQ3）: `new` は、そのままでは interface の
// 構築のシグネチャになるので、文字列で書く。
func MethodKey(name string) string {
	if name == "new" {
		return String(name)
	}
	return name
}

// DepsKey は、別の名前空間 m の、Deps のキー: FQN。`.` を含めば文字列で書く。
func DepsKey(m string) string {
	if strings.Contains(m, ".") {
		return String(m)
	}
	return m
}

// BuiltinMethod は、組み込みの効果の、calls の口のメソッドの名前: `orders.post` は `ordersPost`。
func BuiltinMethod(state, operation string) string { return last(state) + upper(operation) }

func last(fqn string) string { return fqn[strings.LastIndex(fqn, ".")+1:] }

// Upper は、頭の字を大文字にした名前。
func Upper(s string) string { return upper(s) }

func upper(s string) string {
	if s != "" && s[0] >= 'a' && s[0] <= 'z' {
		return string(s[0]-'a'+'A') + s[1:]
	}
	return s
}

// CasesIface は、述語で決まる分類の型の名前 c の、述語の interface の名前（TS_REQ19）: `WarrantyKind` は `WarrantyKindCases`。
func CasesIface(c string) string { return c + "Cases" }

// ClassifyFunc は、述語で決まる分類の型の名前 c の、判定の関数の名前（TS_REQ19）: `WarrantyKind` は `classifyWarrantyKind`。
func ClassifyFunc(c string) string { return "classify" + upper(c) }

// Lower は、頭の字を小文字にした名前（TS_REQ19、TS_REQ20）。
func Lower(s string) string {
	if s != "" && s[0] >= 'A' && s[0] <= 'Z' {
		return string(s[0]-'A'+'a') + s[1:]
	}
	return s
}
