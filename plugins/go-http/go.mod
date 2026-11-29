module github.com/mew-ton/hozo/plugins/go-http

go 1.24.7

require (
	github.com/mew-ton/hozo/plugins/go v0.0.0
	github.com/mew-ton/hozo/plugins/go-valid v0.0.0
	github.com/mew-ton/hozo/plugins/http v0.0.0
	github.com/mew-ton/hozo/plugins/language v0.0.0
)

require (
	github.com/BurntSushi/toml v1.5.0 // indirect
	github.com/tetratelabs/wazero v1.11.0 // indirect
	golang.org/x/sys v0.38.0 // indirect
)

require (
	github.com/mew-ton/hozo/main v0.0.0
	github.com/mew-ton/hozo/plugins/go/runtime v0.0.0 // indirect
	github.com/mew-ton/hozo/plugins/valid v0.0.0 // indirect
)

replace (
	github.com/mew-ton/hozo/main => ../../main
	github.com/mew-ton/hozo/plugins/go => ../go
	github.com/mew-ton/hozo/plugins/go-valid => ../go-valid
	github.com/mew-ton/hozo/plugins/go/runtime => ../go/runtime
	github.com/mew-ton/hozo/plugins/http => ../http
	github.com/mew-ton/hozo/plugins/language => ../language
	github.com/mew-ton/hozo/plugins/valid => ../valid
)
