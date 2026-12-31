package gohttp

import (
	"fmt"
	"strings"

	"github.com/mew-ton/hozo/plugins/go/golang"
)

func (f *testFile) made(s *source, want, head string) string {
	var b strings.Builder
	b.WriteString("k := cases.OK()\n")
	switch {
	case !f.g.kit.HasFakes():
		fmt.Fprintf(&b, "res := %sk)\n", head)
	case len(s.Steps) == 0:
		fmt.Fprintf(&b, "res, _ := %sk, nil)\n", head)
	default:
		fmt.Fprintf(&b, "res, _ := %sk, func(f *Fakes) {\n%s", head, f.steps(s))
		b.WriteString("})\n")
	}
	b.WriteString(want)
	return b.String()
}

func (f *testFile) steps(s *source) string {
	var b strings.Builder
	for _, st := range s.Steps {
		at := "f." + strings.Join(st.Path, ".")
		switch st.Verb {
		case golang.StepThrows:
			ns := f.g.declNS[st.Exception]
			fmt.Fprintf(&b, "%s.Throws(%s%s{})\n", at, f.im.Qualifier(ns), golang.TypeName(st.Exception, ns))
		case golang.StepReturnsNone:
			fmt.Fprintf(&b, "%s.Returns(nil)\n", at)
		case golang.StepReturnsBool:
			fmt.Fprintf(&b, "%s.Returns(%t)\n", at, st.Bool)
		case golang.StepIs:
			ns := f.g.declNS[st.Classify]
			fmt.Fprintf(&b, "%s.Is(%s%s)\n", at, f.im.Qualifier(ns), golang.CaseConst(golang.TypeName(st.Classify, ns), st.Case))
		}
	}
	return b.String()
}

// madeCaught は捕捉経路の自動生成テストを書く（正常ケースの Then は捕捉経路で成立するとは限らないため呼ばない）。
func (f *testFile) madeCaught(e *entry, s *source, head string) string {
	var b strings.Builder
	b.WriteString("k := cases.OK()\n")
	switch {
	case !f.g.kit.HasFakes():
		fmt.Fprintf(&b, "res := %sk)\n", head)
	case len(s.Steps) == 0:
		fmt.Fprintf(&b, "res, _ := %sk, nil)\n", head)
	default:
		fmt.Fprintf(&b, "res, _ := %sk, func(f *Fakes) {\n%s})\n", head, f.steps(s))
	}
	if e.hasValue() {
		fmt.Fprintf(&b, "var got %s\n", golang.GoType(e.op.Returns, f.im))
	}
	b.WriteString(f.wantOK(e))
	return b.String()
}

func (f *testFile) helpers(entries []entry) string {
	var path, header, query, body, headerObj, queryObj, bodyObj bool
	var badRequest, thrown, internal bool
	for i := range entries {
		for _, x := range entries[i].inputs() {
			switch x.decorator {
			case httpPath:
				path = true
			case httpHeader:
				header = true
			case httpQuery:
				query = true
			case httpBody:
				body = true
			case httpHeaderObj:
				headerObj = true
			case httpQueryObj:
				queryObj = true
			case httpBodyObj:
				bodyObj = true
			}
		}
		badRequest = badRequest || entries[i].hasBad
		for _, gr := range entries[i].groups {
			if gr.status {
				thrown = true
			} else {
				internal = true
			}
		}
	}
	header, query = header || headerObj, query || queryObj

	unions := f.g.codec()
	var b strings.Builder
	add := func(on bool, h helper) {
		if !on {
			return
		}
		if unions {
			h = withUnions(h)
		}
		for _, p := range h.imports {
			f.use(p)
		}
		b.WriteString(h.text)
	}
	add(true, testHelperCall)
	add(path, testHelperPath)
	add(header, testHelperHeader)
	add(query, testHelperQuery)
	add(body, testHelperBody)
	add(headerObj, testHelperHeaderObj)
	add(queryObj, testHelperQueryObj)
	add(bodyObj, testHelperBodyObj)
	add(true, testHelperSend)
	add(path || header || query, testHelperText)
	add(headerObj || queryObj, testHelperFields)
	add(true, testHelperWantResult)
	add(badRequest, testHelperWantBadRequest)
	add(thrown, testHelperWantThrown)
	add(internal, testHelperWantInternal)
	add(badRequest || thrown || internal, testHelperWantFailure)
	add(true, testHelperWantJSON)
	return strings.TrimSuffix(b.String(), "\n")
}
