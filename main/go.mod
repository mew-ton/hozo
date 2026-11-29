module github.com/mew-ton/hozo/main

go 1.24.7

require (
	github.com/mew-ton/hozo/plugins/go/runtime v0.0.0
	github.com/mew-ton/hozo/plugins/language v0.0.0
)

require (
	github.com/BurntSushi/toml v1.5.0
	github.com/tetratelabs/wazero v1.11.0
)

require golang.org/x/sys v0.38.0 // indirect

replace (
	github.com/mew-ton/hozo/plugins/go/runtime => ../plugins/go/runtime
	github.com/mew-ton/hozo/plugins/language => ../plugins/language
)
