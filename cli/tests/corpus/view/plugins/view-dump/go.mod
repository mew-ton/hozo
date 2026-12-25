module github.com/mew-ton/hozo/cli/tests/corpus/view/plugins/view-dump

go 1.24.7

require github.com/mew-ton/hozo/plugins/language v0.0.0

require github.com/mew-ton/hozo/plugins/go/runtime v0.0.0 // indirect

replace (
	github.com/mew-ton/hozo/plugins/go/runtime => ../../../../../../plugins/go/runtime
	github.com/mew-ton/hozo/plugins/language => ../../../../../../plugins/language
)
