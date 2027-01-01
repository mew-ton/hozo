package sqlite

import (
	"strconv"
	"strings"
)

// 状態ストアの文（GOSQL_REQ4〜7）。値の印は ?1、?2… で、渡す値の順。

// ColumnList は、表 t の列を、`"a", "b"` の形で並べる。
func ColumnList(t Table) string {
	names := make([]string, len(t.Columns))
	for i, c := range t.Columns {
		names[i] = Quote(c.Name)
	}
	return strings.Join(names, ", ")
}

// Count は、表 t の行の数を引く文（IsEmpty）。
func Count(t Table) string { return "SELECT COUNT(*) FROM " + Quote(t.Name) }

// Insert は、表 t に、列の順の値で一行を足す文。
func Insert(t Table) string {
	marks := make([]string, len(t.Columns))
	for i := range marks {
		marks[i] = "?" + strconv.Itoa(i+1)
	}
	return "INSERT INTO " + Quote(t.Name) + " (" + ColumnList(t) + ") VALUES (" + strings.Join(marks, ", ") + ")"
}

// Update は、表 t の、キーが同じ行のキーでない列を、列の順の値で書き換える文。
func Update(t Table) string {
	var set, where []string
	for i, c := range t.Columns {
		if c.Key {
			where = append(where, Quote(c.Name)+" IS ?"+strconv.Itoa(i+1))
		} else {
			set = append(set, Quote(c.Name)+" = ?"+strconv.Itoa(i+1))
		}
	}
	return "UPDATE " + Quote(t.Name) + " SET " + strings.Join(set, ", ") + " WHERE " + strings.Join(where, " AND ")
}

// Where は、列 columns がどれも、順に ?1、?2… と同じ、という句（前に空白）。columns がなければ空。
func Where(columns []string) string {
	if len(columns) == 0 {
		return ""
	}
	clauses := make([]string, len(columns))
	for i, c := range columns {
		clauses[i] = Quote(c) + " IS ?" + strconv.Itoa(i+1)
	}
	return " WHERE " + strings.Join(clauses, " AND ")
}

// Select は、表 t から where の行を引く文。find は一行（@db.find）、latest は新しい順に並べる列（@db.latest。なければ空）。
// 並べる列がなければ、list は足した順。
func Select(t Table, where string, find bool, latest string) string {
	order := ""
	switch {
	case latest != "" && find:
		order = " ORDER BY " + Quote(latest) + " DESC, rowid DESC LIMIT 1"
	case latest != "":
		order = " ORDER BY " + Quote(latest) + " DESC, rowid DESC"
	case !find:
		order = " ORDER BY rowid"
	}
	return "SELECT " + ColumnList(t) + " FROM " + Quote(t.Name) + where + order
}

// Delete は、表 t から where の行を消す文。
func Delete(t Table, where string) string { return "DELETE FROM " + Quote(t.Name) + where }

// Orderable は、しまい方 s の列を、新しい順に並べられるか（GOSQL_REQ18）。
func (s *Storage) Orderable() bool {
	switch s.Decorator {
	case "db.datetime", "db.date", "db.time", "db.int", "db.float":
		return true
	}
	return false
}

// Conflict は、一意の制約の違反で SQLite が出すエラーの文が含む文字列（GOSQL_REQ6 の @db.conflict）。
const Conflict = "UNIQUE constraint failed"
