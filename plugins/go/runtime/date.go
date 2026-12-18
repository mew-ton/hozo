package runtime

import (
	"fmt"
	"time"
)

// Date はタイムゾーンを持たない暦日（核の型 date、GO_REQ4）。零値は 0001-01-01、文字列表記は "2006-01-02"。
type Date struct {
	// 零値を 0001-01-01 とするため年・月・日から 1 を引いて保持する。
	year  int32
	month uint8
	day   uint8
}

const dateLayout = "2006-01-02"

// NewDate は年月日 Date を返す（範囲外は time.Date と同様に正規化）。
func NewDate(year int, month time.Month, day int) Date {
	return DateOf(time.Date(year, month, day, 0, 0, 0, 0, time.UTC))
}

// DateOf は t のローカル時刻帯での暦日を返す。
func DateOf(t time.Time) Date {
	y, m, d := t.Date()
	return Date{year: int32(y - 1), month: uint8(m - 1), day: uint8(d - 1)}
}

// ParseDate は "2006-01-02" 形式の文字列から Date を読む。
func ParseDate(s string) (Date, error) {
	t, err := time.Parse(dateLayout, s)
	if err != nil {
		return Date{}, fmt.Errorf("runtime: date %q: 2006-01-02 の形でない", s)
	}
	return DateOf(t), nil
}

func (d Date) Year() int { return int(d.year) + 1 }

func (d Date) Month() time.Month { return time.Month(d.month) + 1 }

func (d Date) Day() int { return int(d.day) + 1 }

// In はその日の loc における 00:00:00 を返す。
func (d Date) In(loc *time.Location) time.Time {
	return time.Date(d.Year(), d.Month(), d.Day(), 0, 0, 0, 0, loc)
}

// Compare は d と o を比較して -1 / 0 / +1 を返す。
func (d Date) Compare(o Date) int {
	switch {
	case d.year != o.year:
		return compareInt(int64(d.year), int64(o.year))
	case d.month != o.month:
		return compareInt(int64(d.month), int64(o.month))
	}
	return compareInt(int64(d.day), int64(o.day))
}

func (d Date) String() string {
	return fmt.Sprintf("%04d-%02d-%02d", d.Year(), int(d.Month()), d.Day())
}

func (d Date) MarshalText() ([]byte, error) { return []byte(d.String()), nil }

func (d *Date) UnmarshalText(text []byte) error {
	v, err := ParseDate(string(text))
	if err != nil {
		return err
	}
	*d = v
	return nil
}

// TimeOfDay はタイムゾーンを持たない一日の中の時刻（核の型 time、GO_REQ4）。零値は 00:00:00、表記は "15:04:05[.fff]"。
type TimeOfDay struct {
	ns int64 // 0 時からのナノ秒。0 以上、一日より小さい
}

const dayNanos = int64(24 * time.Hour)

// NewTimeOfDay は時分秒ナノ秒から TimeOfDay を返す（範囲外は 24 時間で剰余を取る）。
func NewTimeOfDay(hour, minute, second, nanosecond int) TimeOfDay {
	ns := (int64(hour)*int64(time.Hour) + int64(minute)*int64(time.Minute) + int64(second)*int64(time.Second) + int64(nanosecond)) % dayNanos
	if ns < 0 {
		ns += dayNanos
	}
	return TimeOfDay{ns: ns}
}

// TimeOfDayOf は t のローカル時刻帯での時刻を返す。
func TimeOfDayOf(t time.Time) TimeOfDay {
	return NewTimeOfDay(t.Hour(), t.Minute(), t.Second(), t.Nanosecond())
}

// ParseTimeOfDay は "15:04:05"（小数部 0〜9 桁）形式を読む。
func ParseTimeOfDay(s string) (TimeOfDay, error) {
	bad := func() (TimeOfDay, error) {
		return TimeOfDay{}, fmt.Errorf("runtime: time %q: 15:04:05 の形でない", s)
	}
	if len(s) < 8 || s[2] != ':' || s[5] != ':' || len(s) == 9 || len(s) > 18 || (len(s) > 8 && s[8] != '.') {
		return bad()
	}
	t, err := time.Parse("15:04:05.999999999", s)
	if err != nil {
		return bad()
	}
	return TimeOfDayOf(t), nil
}

func (t TimeOfDay) Hour() int { return int(t.ns / int64(time.Hour)) }

func (t TimeOfDay) Minute() int { return int(t.ns % int64(time.Hour) / int64(time.Minute)) }

func (t TimeOfDay) Second() int { return int(t.ns % int64(time.Minute) / int64(time.Second)) }

func (t TimeOfDay) Nanosecond() int { return int(t.ns % int64(time.Second)) }

// SinceMidnight は 00:00:00 からの経過時間を返す。
func (t TimeOfDay) SinceMidnight() time.Duration { return time.Duration(t.ns) }

func (t TimeOfDay) Compare(o TimeOfDay) int { return compareInt(t.ns, o.ns) }

// String は末尾 0 を省いた "15:04:05[.fff]" 形式を返す。
func (t TimeOfDay) String() string {
	s := fmt.Sprintf("%02d:%02d:%02d", t.Hour(), t.Minute(), t.Second())
	if n := t.Nanosecond(); n != 0 {
		frac := fmt.Sprintf("%09d", n)
		for frac[len(frac)-1] == '0' {
			frac = frac[:len(frac)-1]
		}
		s += "." + frac
	}
	return s
}

// Fixed は小数部 9 桁固定の文字列を返す（辞書順が時刻順と一致する）。
func (t TimeOfDay) Fixed() string {
	return fmt.Sprintf("%02d:%02d:%02d.%09d", t.Hour(), t.Minute(), t.Second(), t.Nanosecond())
}

func (t TimeOfDay) MarshalText() ([]byte, error) { return []byte(t.String()), nil }

func (t *TimeOfDay) UnmarshalText(text []byte) error {
	v, err := ParseTimeOfDay(string(text))
	if err != nil {
		return err
	}
	*t = v
	return nil
}

func compareInt(a, b int64) int {
	switch {
	case a < b:
		return -1
	case a > b:
		return 1
	}
	return 0
}
