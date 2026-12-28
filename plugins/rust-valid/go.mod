module github.com/mew-ton/hozo/plugins/rust-valid

go 1.24.7

require (
	github.com/mew-ton/hozo/plugins/go/runtime v0.0.0
	github.com/mew-ton/hozo/plugins/language v0.0.0
	github.com/mew-ton/hozo/plugins/rust v0.0.0
	github.com/mew-ton/hozo/plugins/valid v0.0.0
)

replace (
	github.com/mew-ton/hozo/plugins/go/runtime => ../go/runtime
	github.com/mew-ton/hozo/plugins/language => ../language
	github.com/mew-ton/hozo/plugins/rust => ../rust
	github.com/mew-ton/hozo/plugins/valid => ../valid
)
