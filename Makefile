.PHONY: build plugins generate vet test tidy
# Go のモジュール（CONTRIBUTING.md「Go モジュール」）。リポジトリのルートは、モジュールではない: どの道具も、モジュールごとに走らせる。
# 並びは、依存の向き（先のものを、後のものが require する）
PLUGIN_MODULES := plugins/go/runtime plugins/language plugins/go plugins/rust plugins/valid plugins/db plugins/http plugins/cli plugins/go-valid plugins/go-sqlite plugins/go-http plugins/go-cli plugins/go-design plugins/rust-valid plugins/rust-design plugins/rust-cli
MODULES := $(PLUGIN_MODULES) main tests tools/selfgen
# Rust のクレートの置き場（CONTRIBUTING.md「Rust クレート」）: クレート hozo-runtime と、作り直す hozoc の workspace（リポジトリのルート）。
# サンプルのクレートは、入れない: tests の TestSamples が動かす
CRATES := plugins/rust/runtime .
# 実装（main パッケージ）を持つプラグイン
WASM_PLUGINS := go rust go-valid go-sqlite go-http go-cli go-design http valid db cli rust-valid rust-design rust-cli
# go.work があっても、使わない: モジュールが、自分の go.mod だけでビルドできることを、確かめる（CONTRIBUTING.md「Go モジュール」）
export GOWORK := off

# hozoc-old（今の実装。決定 REPO_ADR139）を bin/ に作り、このリポジトリのプラグインを、WASM にビルドし、どのモジュールも、ビルドできることを確かめる。
# 作り直す hozoc の workspace をビルドし（hozoc は target/debug/hozoc）、apps/ の下のクレートが、どれも、単体で、wasm32-unknown-unknown に
# ビルドできることを確かめる（決定 REPO_ADR166）
build: plugins
	cd main && go build -o ../bin/ ./cmd/...
	for m in $(MODULES); do (cd $$m && go build -o /dev/null ./...) || exit 1; done
	cargo build --locked
	for c in apps/*/Cargo.toml; do cargo build --locked --manifest-path $$c --target wasm32-unknown-unknown || exit 1; done
# plugins/ のプラグインを、WASM にビルドして、それぞれのディレクトリの plugin.wasm（マニフェストの wasm）に置く
# （plugins/language/docs/plugin-protocol.md「マニフェスト」、CONTRIBUTING.md「プラグインの WASM」。テストと make generate は、自分でビルドする）
plugins:
	for p in $(WASM_PLUGINS); do (cd plugins/$$p && GOOS=wasip1 GOARCH=wasm go build -o plugin.wasm .) || exit 1; done
# 生成物を生成し直す。go generate: IR の JSON スキーマ（plugins/language/schema）と TextMate の文法（editors/vscode/syntaxes）。
# selfgen: 本体と、プラグインと、作り直す hozoc のプロジェクトの生成物（CONTRIBUTING.md「生成物と自己生成（`make generate`）」「自己生成の手順」、CONTRIBUTING.md「生成物の一致」）。
# 一時ディレクトリに生成し、コンパイルできると確かめてから置き換える（生成器の不具合で hozoc 自身がビルドできなくなるのを防ぐ）
generate:
	for m in $(MODULES); do (cd $$m && go generate ./...) || exit 1; done
	cd tools/selfgen && go run . -C ../..
# Rust のクレートは、整形（cargo fmt）と、clippy（warning を誤りにする）
vet:
	for m in $(MODULES); do (cd $$m && go vet ./...) || exit 1; done
	for c in $(CRATES); do (cd $$c && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings) || exit 1; done
# Rust のクレートは、warning を誤りにして、cargo test
test:
	for m in $(MODULES); do (cd $$m && go test ./...) || exit 1; done
	for c in $(CRATES); do (cd $$c && RUSTFLAGS="-D warnings" cargo test --locked) || exit 1; done
# どのモジュールの go.mod と go.sum も、過不足がないようにする
tidy:
	for m in $(MODULES); do (cd $$m && go mod tidy) || exit 1; done
