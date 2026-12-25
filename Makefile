.PHONY: build plugins generate vet test tidy
# 依存順の Go モジュール（ルートはモジュールにしない）
PLUGIN_MODULES := plugins/go/runtime plugins/language plugins/go plugins/rust plugins/valid plugins/db plugins/http plugins/cli plugins/go-valid plugins/go-sqlite plugins/go-http plugins/go-cli plugins/go-design plugins/rust-valid plugins/rust-design plugins/rust-cli
MODULES := $(PLUGIN_MODULES) main cli/tests/corpus/view/plugins/view-dump tests tools/selfgen
# Rust クレート（サンプルは TestSamples で実行）
CRATES := plugins/rust/runtime .
# WASM ビルド対象のプラグイン
WASM_PLUGINS := go rust go-valid go-sqlite go-http go-cli go-design http valid db cli rust-valid rust-design rust-cli
# 各モジュールが自身の go.mod 単体でビルドできることを保証する
export GOWORK := off

# hozoc-old・WASM プラグイン・全 Go モジュール・Rust workspace・apps/* と IR の型のクレートの WASM ビルドを確認する
build: plugins
	cd main && go build -o ../bin/ ./cmd/...
	for m in $(MODULES); do (cd $$m && go build -o /dev/null ./...) || exit 1; done
	cargo build --locked
	for c in apps/*/Cargo.toml plugins/language/rust/Cargo.toml; do cargo build --locked --manifest-path $$c --target wasm32-unknown-unknown || exit 1; done
# プラグインを各ディレクトリの plugin.wasm へビルドする
plugins:
	for p in $(WASM_PLUGINS); do (cd plugins/$$p && GOOS=wasip1 GOARCH=wasm go build -o plugin.wasm .) || exit 1; done
# IR スキーマと自己生成物を再生成する（一時ディレクトリでビルド検証後に反映）
generate:
	for m in $(MODULES); do (cd $$m && go generate ./...) || exit 1; done
	cd tools/selfgen && go run . -C ../..
# Go vet と Rust の cargo fmt / clippy（warning をエラー扱い）
vet:
	for m in $(MODULES); do (cd $$m && go vet ./...) || exit 1; done
	for c in $(CRATES); do (cd $$c && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings) || exit 1; done
# 全 Go モジュールと Rust クレートのテスト（Rust は warning をエラー扱い）
test:
	for m in $(MODULES); do (cd $$m && go test ./...) || exit 1; done
	for c in $(CRATES); do (cd $$c && RUSTFLAGS="-D warnings" cargo test --locked) || exit 1; done
# 全 Go モジュールの go.mod / go.sum を整理する
tidy:
	for m in $(MODULES); do (cd $$m && go mod tidy) || exit 1; done
