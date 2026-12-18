package runtime

import (
	"net/url"
	"strings"
	"time"
)

// CheckFormat は @valid.format(name) の Go 実装（GOVALID_REQ6 / VALID_REQ2）。
// 受け付ける name は "email" / "uri" / "uuid" / "date-time" で、未知の name は false を返す。
func CheckFormat(name, v string) bool {
	switch name {
	case "email":
		return checkEmail(v)
	case "uri":
		return checkURI(v)
	case "uuid":
		return checkUUID(v)
	case "date-time":
		return checkDateTime(v)
	}
	return false
}

func checkEmail(v string) bool {
	at := strings.LastIndexByte(v, '@')
	if at <= 0 || at == len(v)-1 {
		return false
	}
	local, domain := v[:at], v[at+1:]
	if len(local) > 64 || !isDotAtom(local) {
		return false
	}
	return isHostname(domain, true)
}

// isDotAtom は RFC 5322 の dot-atom-text か返す。
func isDotAtom(s string) bool {
	if s == "" || s[0] == '.' || s[len(s)-1] == '.' || strings.Contains(s, "..") {
		return false
	}
	for i := 0; i < len(s); i++ {
		c := s[i]
		if c == '.' || isAlnum(c) || strings.IndexByte("!#$%&'*+-/=?^_`{|}~", c) >= 0 {
			continue
		}
		return false
	}
	return true
}

// isHostname は `.` 区切りのホスト名ラベル列か返す（requireDot 時は 2 ラベル以上）。
func isHostname(s string, requireDot bool) bool {
	if s == "" || len(s) > 253 {
		return false
	}
	labels := strings.Split(s, ".")
	if requireDot && len(labels) < 2 {
		return false
	}
	for _, l := range labels {
		if l == "" || len(l) > 63 || l[0] == '-' || l[len(l)-1] == '-' {
			return false
		}
		for i := 0; i < len(l); i++ {
			if c := l[i]; !isAlnum(c) && c != '-' {
				return false
			}
		}
	}
	return true
}

func isAlnum(c byte) bool {
	return 'a' <= c && c <= 'z' || 'A' <= c && c <= 'Z' || '0' <= c && c <= '9'
}

func checkURI(v string) bool {
	for i := 0; i < len(v); i++ {
		if c := v[i]; c <= ' ' || c >= 0x7f {
			return false
		}
	}
	u, err := url.Parse(v)
	if err != nil || u.Scheme == "" {
		return false
	}
	// scheme = ALPHA *( ALPHA / DIGIT / "+" / "-" / "." )。url.Parse は先頭の数字を通すので確かめる。
	c := u.Scheme[0]
	return 'a' <= c && c <= 'z' || 'A' <= c && c <= 'Z'
}

func checkUUID(v string) bool {
	if len(v) != 36 {
		return false
	}
	for i := 0; i < len(v); i++ {
		c := v[i]
		switch i {
		case 8, 13, 18, 23:
			if c != '-' {
				return false
			}
		default:
			if !('0' <= c && c <= '9' || 'a' <= c && c <= 'f' || 'A' <= c && c <= 'F') {
				return false
			}
		}
	}
	return true
}

func checkDateTime(v string) bool {
	// RFC 3339 §5.6 の NOTE: T と Z は小文字でもよい。time.Parse は大文字しか読まないので直す。
	if len(v) < len("2006-01-02T15:04:05Z") {
		return false
	}
	b := []byte(v)
	if b[10] == 't' {
		b[10] = 'T'
	}
	if last := len(b) - 1; b[last] == 'z' {
		b[last] = 'Z'
	}
	// 閏秒。time.Parse は秒の 60 を拒むので 59 にして形だけ確かめる。
	if b[17] == '6' && b[18] == '0' {
		b[17], b[18] = '5', '9'
	}
	_, err := time.Parse(time.RFC3339Nano, string(b))
	return err == nil
}
