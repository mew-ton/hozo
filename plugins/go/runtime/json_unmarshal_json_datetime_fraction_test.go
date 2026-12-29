package runtime

import (
	"math"
	"testing"
	"time"
)

// 約束 Base.JSON の datetime の行（time.Time と、元が datetime の scalar）。plugins/rust/runtime の src/json.rs の
// datetime_fractions_have_at_most_nine_digits と、同じ値
func TestUnmarshalJSONDatetimeFraction(t *testing.T) {
	for in, want := range map[string]time.Time{
		`"2026-01-02T03:04:05Z"`:           time.Date(2026, 1, 2, 3, 4, 5, 0, time.UTC),
		`"2026-01-02T03:04:05.123456789Z"`: time.Date(2026, 1, 2, 3, 4, 5, 123456789, time.UTC),
		`"2026-01-02T03:04:05.100+09:00"`:  time.Date(2026, 1, 2, 3, 4, 5, 1e8, time.FixedZone("", 9*3600)),
	} {
		var at time.Time
		if err := UnmarshalJSON([]byte(in), &at); err != nil || !at.Equal(want) {
			t.Errorf("datetime %s: %v, %v（want %v）", in, at, err, want)
		}
		var stamp jsonStamp
		if err := UnmarshalJSON([]byte(in), &stamp); err != nil || !time.Time(stamp).Equal(want) {
			t.Errorf("Stamp %s: %v, %v（want %v）", in, time.Time(stamp), err, want)
		}
	}
	for _, in := range []string{`"2026-01-02T03:04:05.1234567890Z"`, `"2026-01-02T03:04:05.1234567891+09:00"`, `"2026-01-02T03:04:05.Z"`} {
		var at time.Time
		if err := UnmarshalJSON([]byte(in), &at); err == nil {
			t.Errorf("datetime %s: %v（読めない値でない）", in, at)
		}
		var stamp jsonStamp
		if err := UnmarshalJSON([]byte(in), &stamp); err == nil {
			t.Errorf("Stamp %s: %v（読めない値でない）", in, time.Time(stamp))
		}
	}
}

// 約束 Base.JSON の datetime の行（決定 LANG_ADR80）: RFC 3339 でない形と、小文字の t、z、秒の 60 は、読めない値
// （time.Time と、元が datetime の scalar）。plugins/rust/runtime の src/json.rs の datetime_outside_the_form_is_unreadable と、同じ値
func TestUnmarshalJSONDatetimeForm(t *testing.T) {
	for _, in := range []string{`"2024-01-02T03:04:05,5Z"`, `"2024-01-02T3:04:05Z"`, `"2024-01-02T03:04:05+09:60"`, `"2024-01-02T03:04:05+24:00"`, `"2024-01-02t03:04:05z"`, `"2024-01-02T03:04:60Z"`} {
		var at time.Time
		if err := UnmarshalJSON([]byte(in), &at); err == nil {
			t.Errorf("datetime %s: %v（読めない値でない）", in, at)
		}
		var stamp jsonStamp
		if err := UnmarshalJSON([]byte(in), &stamp); err == nil {
			t.Errorf("Stamp %s: %v（読めない値でない）", in, time.Time(stamp))
		}
	}
}

// 約束 Base.JSON の float の行（決定 LANG_ADR80）。plugins/rust/runtime の src/json.rs の non_finite_floats_cannot_be_written と、
// 同じ値
func TestJSONNonFiniteFloats(t *testing.T) {
	for _, f := range []float64{math.NaN(), math.Inf(1), math.Inf(-1)} {
		if out, err := MarshalJSON(f); err == nil {
			t.Errorf("MarshalJSON(%v) = %s（失敗しない）", f, out)
		}
		if out, err := MarshalJSON([]float64{1, f}); err == nil {
			t.Errorf("MarshalJSON([1, %v]) = %s（失敗しない）", f, out)
		}
	}
	for _, in := range []string{`1e400`, `-1e400`} {
		var f float64
		if err := UnmarshalJSON([]byte(in), &f); err == nil {
			t.Errorf("float %s: %v（読めない値でない）", in, f)
		}
	}
	var f float64
	if err := UnmarshalJSON([]byte(`1e-400`), &f); err != nil || f != 0 {
		t.Errorf("float 1e-400: %v, %v", f, err)
	}
}

// 約束 Base.JSON の、リテラルの型の行（決定 LANG_ADR80）。plugins/rust/runtime の src/json.rs の
// literal_numbers_are_compared_exactly と、同じ値
func TestJSONSameComparesNumbersExactly(t *testing.T) {
	for _, c := range [][2]string{{`2`, `2`}, {`2.0`, `2`}, {`2e0`, `2`}, {`20e-1`, `2`}, {`0.50`, `0.5`}, {`5E-1`, `0.5`}, {`-0`, `0`}, {`0e99999999999999999999`, `0`}, {`9007199254740993`, `9007199254740993`}, {`123456789012345678901234567890`, `123456789012345678901234567890`}} {
		if !jsonSame([]byte(c[0]), c[1]) {
			t.Errorf("jsonSame(%s, %s) = false, want true", c[0], c[1])
		}
	}
	for _, c := range [][2]string{{`9007199254740993`, `9007199254740992`}, {`9007199254740993.0`, `9007199254740992`}, {`2.0000000000000001`, `2`}, {`0.50000000000000001`, `0.5`}, {`123456789012345678901234567891`, `123456789012345678901234567890`}, {`-2`, `2`}, {`1e99999999999999999999`, `1`}, {`"2"`, `2`}, {`true`, `1`}} {
		if jsonSame([]byte(c[0]), c[1]) {
			t.Errorf("jsonSame(%s, %s) = true, want false", c[0], c[1])
		}
	}
}
