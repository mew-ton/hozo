module github.com/mew-ton/hozo/plugins/playwright-http-driver

go 1.24.7

require (
	github.com/mew-ton/hozo/plugins/language v0.0.0
	github.com/mew-ton/hozo/plugins/playwright v0.0.0
	github.com/mew-ton/hozo/plugins/ts v0.0.0
)

require github.com/mew-ton/hozo/plugins/go/runtime v0.0.0 // indirect

replace (
	github.com/mew-ton/hozo/plugins/go/runtime => ../go/runtime
	github.com/mew-ton/hozo/plugins/language => ../language
	github.com/mew-ton/hozo/plugins/playwright => ../playwright
	github.com/mew-ton/hozo/plugins/ts => ../ts
)
