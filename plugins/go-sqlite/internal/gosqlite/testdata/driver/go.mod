// go-sqlite の単体テストが、生成したコードを本物の SQLite の上で動かすときに使う、database/sql のドライバ（決定 REPO_ADR132）。
// addDriver（fixtures_test.go）が、テストのモジュールに、この require と go.sum を写す。版は、サンプルと別に、ここで決める。
// 版を変えるときは、このディレクトリで go mod tidy を走らせる（driver.go が、ドライバを import している）。
module example.com/driver

go 1.24.0

toolchain go1.24.7

require modernc.org/sqlite v1.46.1

require (
	github.com/dustin/go-humanize v1.0.1 // indirect
	github.com/google/uuid v1.6.0 // indirect
	github.com/mattn/go-isatty v0.0.20 // indirect
	github.com/ncruces/go-strftime v1.0.0 // indirect
	github.com/remyoudompheng/bigfft v0.0.0-20230129092748-24d4a6f8daec // indirect
	golang.org/x/exp v0.0.0-20251023183803-a4bb9ffd2546 // indirect
	golang.org/x/sys v0.37.0 // indirect
	modernc.org/libc v1.67.6 // indirect
	modernc.org/mathutil v1.7.1 // indirect
	modernc.org/memory v1.11.0 // indirect
)
