package runtime

import "database/sql"

// DBTxKey は ctx が運ぶ *sql.Tx の context キー（GOSQL_REQ8）。
// 複数名前空間の出力パッケージ間で同じ *sql.DB のトランザクションを共有するため runtime に置く。
type DBTxKey struct {
	DB *sql.DB
}
