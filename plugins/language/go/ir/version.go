package ir

// Version は IR のプロトコル版。
const Version = "0.40"

// VersionAccepts は host 版が plugin 版を受け入れられるか返す（0.x は完全一致、1.0 以降はメジャー一致かつ plugin.minor <= host.minor）。
func VersionAccepts(host, plugin string) bool {
	hMajor, hMinor, ok := splitVersion(host)
	if !ok {
		return false
	}
	pMajor, pMinor, ok := splitVersion(plugin)
	if !ok || hMajor != pMajor {
		return false
	}
	if hMajor == 0 {
		return pMinor == hMinor
	}
	return pMinor <= hMinor
}

func splitVersion(v string) (major, minor int, ok bool) {
	dot := -1
	for i := 0; i < len(v); i++ {
		switch c := v[i]; {
		case c == '.' && dot < 0:
			dot = i
		case c < '0' || c > '9':
			return 0, 0, false
		}
	}
	if dot <= 0 || dot == len(v)-1 {
		return 0, 0, false
	}
	number := func(s string) (int, bool) {
		n := 0
		for i := 0; i < len(s); i++ {
			n = n*10 + int(s[i]-'0')
			if n > 1<<30 {
				return 0, false
			}
		}
		return n, true
	}
	major, ok1 := number(v[:dot])
	minor, ok2 := number(v[dot+1:])
	return major, minor, ok1 && ok2
}
