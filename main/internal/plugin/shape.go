package plugin

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"strconv"

	protocol "github.com/mew-ton/hozo/plugins/language/go/plugin"
)

// checkShape は終了コード 0 のプラグイン応答 JSON が resp に対応する必須キーと型を持つか検証する（未知キーは無視）。
func checkShape(data []byte, resp any) error {
	switch resp.(type) {
	case *protocol.EmitResponse:
		return emitShape(data)
	case *protocol.CoverageResponse:
		return coverageShape(data)
	case *protocol.ReadResponse:
		return readShape(data)
	}
	return nil
}

func readShape(data []byte) error {
	top, err := shapeObject(data, "")
	if err != nil {
		return err
	}
	if err := eachElement(top, "errors", true, func(el map[string]json.RawMessage, where string) error {
		return firstErr(requireString(el, "code", where), optionalString(el, "at", where), requireString(el, "message", where))
	}); err != nil {
		return err
	}
	return eachElement(top, "warnings", true, func(el map[string]json.RawMessage, where string) error {
		return firstErr(optionalString(el, "code", where), optionalString(el, "at", where), requireString(el, "message", where))
	})
}

func coverageShape(data []byte) error {
	top, err := shapeObject(data, "")
	if err != nil {
		return err
	}
	raw, ok := present(top, "recognized")
	if !ok {
		return errors.New("recognized がない")
	}
	var recognized bool
	if json.Unmarshal(raw, &recognized) != nil {
		return errors.New("recognized が真偽値でない")
	}
	return eachElement(top, "files", true, func(el map[string]json.RawMessage, where string) error {
		if err := requireString(el, "path", where); err != nil {
			return err
		}
		raw, ok := present(el, "lines")
		if !ok {
			return fmt.Errorf("%s に lines がない（空でも [] で出す）", where)
		}
		var ranges []json.RawMessage
		if json.Unmarshal(raw, &ranges) != nil {
			return fmt.Errorf("%s の lines が配列でない", where)
		}
		for i, r := range ranges {
			if !isLineRange(r) {
				return fmt.Errorf("%s の lines[%d] が、1 以上の整数の start と end（始まり ≦ 終わり）を持つオブジェクトでない", where, i)
			}
		}
		return nil
	})
}

func isLineRange(raw json.RawMessage) bool {
	var obj map[string]json.RawMessage
	if isNull(raw) || json.Unmarshal(raw, &obj) != nil {
		return false
	}
	start, err1 := strconv.ParseInt(string(bytes.TrimSpace(obj["start"])), 10, 32)
	end, err2 := strconv.ParseInt(string(bytes.TrimSpace(obj["end"])), 10, 32)
	return err1 == nil && err2 == nil && start >= 1 && start <= end
}

func emitShape(data []byte) error {
	top, err := shapeObject(data, "")
	if err != nil {
		return err
	}
	return eachElement(top, "outputs", true, func(output map[string]json.RawMessage, where string) error {
		return eachElementAt(output, "results", where+".results", true, resultShape)
	})
}

func resultShape(top map[string]json.RawMessage, at string) error {
	in := func(key string) string { return at + "." + key }
	if err := eachElementAt(top, "files", in("files"), true, func(el map[string]json.RawMessage, where string) error {
		return firstErr(requireString(el, "path", where), requireString(el, "content", where))
	}); err != nil {
		return err
	}
	if err := eachElementAt(top, "warnings", in("warnings"), true, func(el map[string]json.RawMessage, where string) error {
		return firstErr(optionalString(el, "code", where), optionalString(el, "at", where), requireString(el, "message", where))
	}); err != nil {
		return err
	}
	return eachElementAt(top, "errors", in("errors"), false, func(el map[string]json.RawMessage, where string) error {
		return firstErr(requireString(el, "code", where), optionalString(el, "at", where), requireString(el, "message", where))
	})
}

func shapeObject(raw []byte, where string) (map[string]json.RawMessage, error) {
	var obj map[string]json.RawMessage
	if isNull(raw) || json.Unmarshal(raw, &obj) != nil {
		if where == "" {
			return nil, errors.New("応答がオブジェクトでない")
		}
		return nil, fmt.Errorf("%s がオブジェクトでない", where)
	}
	return obj, nil
}

func present(obj map[string]json.RawMessage, key string) (json.RawMessage, bool) {
	raw, ok := obj[key]
	if !ok || isNull(raw) {
		return nil, false
	}
	return raw, true
}

func isNull(raw []byte) bool { return bytes.Equal(bytes.TrimSpace(raw), []byte("null")) }

func eachElement(obj map[string]json.RawMessage, key string, required bool, check func(el map[string]json.RawMessage, where string) error) error {
	return eachElementAt(obj, key, key, required, check)
}

func eachElementAt(obj map[string]json.RawMessage, key, where string, required bool, check func(el map[string]json.RawMessage, where string) error) error {
	raw, ok := present(obj, key)
	if !ok {
		if required {
			return fmt.Errorf("%s がない（空でも [] で出す）", where)
		}
		return nil
	}
	var items []json.RawMessage
	if err := json.Unmarshal(raw, &items); err != nil {
		return fmt.Errorf("%s が配列でない", where)
	}
	for i, item := range items {
		elWhere := fmt.Sprintf("%s[%d]", where, i)
		el, err := shapeObject(item, elWhere)
		if err != nil {
			return err
		}
		if err := check(el, elWhere); err != nil {
			return err
		}
	}
	return nil
}

func requireString(el map[string]json.RawMessage, key, where string) error {
	raw, ok := present(el, key)
	if !ok {
		return fmt.Errorf("%s に %s がない", where, key)
	}
	var s string
	if json.Unmarshal(raw, &s) != nil {
		return fmt.Errorf("%s の %s が文字列でない", where, key)
	}
	return nil
}

func optionalString(el map[string]json.RawMessage, key, where string) error {
	if _, ok := present(el, key); !ok {
		return nil
	}
	return requireString(el, key, where)
}

func firstErr(errs ...error) error {
	for _, err := range errs {
		if err != nil {
			return err
		}
	}
	return nil
}
