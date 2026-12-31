.PHONY: build plugins generate vet test test-go test-rust tidy
# 依存順の Go モジュール（ルートはモジュールにしない）
PLUGIN_MODULES := plugins/go/runtime plugins/language plugins/go plugins/rust plugins/valid plugins/db plugins/http plugins/cli plugins/go-valid plugins/go-sqlite plugins/go-http-server plugins/go-cli plugins/go-design plugins/rust-valid plugins/rust-design plugins/rust-cli plugins/ts plugins/playwright plugins/playwright-web-driver plugins/playwright-cli-driver plugins/playwright-http-driver plugins/ts-sqlite plugins/lean
MODULES := $(PLUGIN_MODULES) cli/tests/corpus/view/plugins/view-dump tests tools/selfgen
# Rust クレート（サンプルは TestSamples で実行）
CRATES := plugins/rust/runtime .
# WASM ビルド対象のプラグイン
WASM_PLUGINS := go rust go-valid go-sqlite go-http-server go-cli go-design http valid db cli rust-valid rust-design rust-cli ts playwright playwright-web-driver playwright-cli-driver playwright-http-driver ts-sqlite lean
# golangci-lint は、Go の版（go.mod の go 1.24）でビルドできる最後の版
GOLANGCI := go run github.com/golangci/golangci-lint/v2/cmd/golangci-lint@v2.8.0
# 各モジュールが自身の go.mod 単体でビルドできることを保証する
export GOWORK := off

# WASM プラグイン・全 Go モジュール・Rust workspace・apps/* と IR の型のクレートの WASM ビルドを確認する
build: plugins
	for m in $(MODULES); do (cd $$m && go build -o /dev/null ./...) || exit 1; done
	cargo build --locked
	for c in apps/*/Cargo.toml plugins/language/rust/Cargo.toml; do cargo build --locked --manifest-path $$c --target wasm32-unknown-unknown || exit 1; done
# プラグインを各ディレクトリの plugin.wasm へビルドする。コーパスとサンプルのテスト用のプラグインも（none は、ファイルを返さない代役）
plugins:
	for p in $(WASM_PLUGINS); do (cd plugins/$$p && GOOS=wasip1 GOARCH=wasm go build -o plugin.wasm .) || exit 1; done
	cd cli/tests/corpus/view/plugins/view-dump && GOOS=wasip1 GOARCH=wasm go build -o plugin.wasm .
	for c in calls model; do (cd tests && GOOS=wasip1 GOARCH=wasm go build -o ../cli/tests/corpus/$$c/plugins/none/plugin.wasm ./standin) || exit 1; done
	for d in $(dir $(wildcard tests/samples/*/*/*/main.go)); do (cd $$d && GOOS=wasip1 GOARCH=wasm go build -o plugin.wasm .) || exit 1; done
# IR スキーマと自己生成物を再生成する（一時ディレクトリでビルド検証後に反映）
generate:
	for m in $(MODULES); do (cd $$m && go generate ./...) || exit 1; done
	cd tools/selfgen && go run . -C ../..
# Go vet と golangci-lint（.golangci.yml）、Rust の cargo fmt / clippy（warning をエラー扱い。テストでない関数は、100 行まで）
vet:
	for m in $(MODULES); do (cd $$m && go vet ./... && $(GOLANGCI) run ./...) || exit 1; done
	for c in $(CRATES); do (cd $$c && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings) || exit 1; done
	for c in $(CRATES); do (cd $$c && cargo clippy --locked -- -D clippy::too_many_lines) || exit 1; done
# 全 Go モジュールと Rust クレートのテスト（Rust は warning をエラー扱い）。workspace は、カバレッジを取って走らせ、
# 要求のテストが走ったことを、プロジェクトごとに hozoc coverage-analyze で確かめる（plugin.wasm が要るので、make build の後）
test: test-go test-rust
test-go:
	for m in $(MODULES); do (cd $$m && go test ./...) || exit 1; done
test-rust:
	cd plugins/rust/runtime && RUSTFLAGS="-D warnings" cargo test --locked
	RUSTFLAGS="-D warnings" cargo llvm-cov --locked --workspace --lcov --output-path target/lcov.info
	cargo build --locked -p hozoc
	for t in apps/*/hozo.toml cli/hozo.toml; do (cd $$(dirname $$t) && HOZO_PLUGIN_PATH=$(CURDIR)/plugins $(CURDIR)/target/debug/hozoc coverage-analyze --coverage $(CURDIR)/target/lcov.info > /dev/null) || exit 1; done
# 全 Go モジュールの go.mod / go.sum を整理する
tidy:
	for m in $(MODULES); do (cd $$m && go mod tidy) || exit 1; done
