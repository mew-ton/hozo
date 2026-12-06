.PHONY: build plugins generate vet test tidy
# Go のモジュール（docs/packages.md「モジュール」）。リポジトリのルートは、モジュールではない: どの道具も、モジュールごとに走らせる。
# 並びは、依存の向き（先のものを、後のものが require する）
PLUGIN_MODULES := plugins/go/runtime plugins/language plugins/go plugins/rust plugins/valid plugins/db plugins/http plugins/go-valid plugins/go-sqlite plugins/go-http plugins/go-cli plugins/go-design
MODULES := $(PLUGIN_MODULES) main tests tools/selfgen
# Rust のクレート（docs/packages.md「Rust のクレート」）。サンプルのクレートは、入れない: tests の TestSamples が動かす
CRATES := plugins/rust/runtime
# 実装（main パッケージ）を持つプラグイン
WASM_PLUGINS := go rust go-valid go-sqlite go-http go-cli go-design http valid db
# go.work があっても、使わない: モジュールが、自分の go.mod だけでビルドできることを、確かめる（docs/packages.md「モジュール」）
export GOWORK := off

# hozoc-old（今の実装。決定 REPO_ADR154）を bin/ に作り、このリポジトリのプラグインを、WASM にビルドし、どのモジュールも、ビルドできることを確かめる
build: plugins
	cd main && go build -o ../bin/ ./cmd/...
	for m in $(MODULES); do (cd $$m && go build -o /dev/null ./...) || exit 1; done
# plugins/ のプラグインを、WASM にビルドして、それぞれのディレクトリの plugin.wasm（マニフェストの wasm）に置く
# （plugins/language/docs/plugin-protocol.md「マニフェスト」、docs/testing.md「プラグインの WASM」。テストと make generate は、自分でビルドする）
plugins:
	for p in $(WASM_PLUGINS); do (cd plugins/$$p && GOOS=wasip1 GOARCH=wasm go build -o plugin.wasm .) || exit 1; done
# 生成物を生成し直す。go generate: IR の JSON スキーマ（plugins/language/schema）と TextMate の文法（editors/vscode/syntaxes）。
# selfgen: 本体とプラグインのプロジェクトの生成物（docs/packages.md「生成するもの」「自己生成の手順」、docs/testing.md「生成物の一致」）。
# 一時ディレクトリに生成し、コンパイルできると確かめてから置き換える（生成器の不具合で hozoc 自身がビルドできなくなるのを防ぐ）
generate:
	for m in $(MODULES); do (cd $$m && go generate ./...) || exit 1; done
	cd tools/selfgen && go run . -C ../..
# Rust のクレートは、整形（cargo fmt）と、clippy（warning を誤りにする）
vet:
	for m in $(MODULES); do (cd $$m && go vet ./...) || exit 1; done
	for c in $(CRATES); do (cd $$c && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings) || exit 1; done
# Rust のクレートは、warning を誤りにして、cargo test。plugins/rust/runtime は、serde_json の feature arbitrary_precision を
# 有効にした一回も（数の届き方が変わる。決定 RUST_ADR33。docs/testing.md「CI」の「Rust のクレート」）
test:
	for m in $(MODULES); do (cd $$m && go test ./...) || exit 1; done
	for c in $(CRATES); do (cd $$c && RUSTFLAGS="-D warnings" cargo test --locked) || exit 1; done
	cd plugins/rust/runtime && RUSTFLAGS="-D warnings" cargo test --locked --features serde_json/arbitrary_precision
# どのモジュールの go.mod と go.sum も、過不足がないようにする
tidy:
	for m in $(MODULES); do (cd $$m && go mod tidy) || exit 1; done
