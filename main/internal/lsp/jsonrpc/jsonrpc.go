// Package jsonrpc は Content-Length ヘッダ付きの JSON-RPC 2.0 の読み書き。
package jsonrpc

import (
	"bufio"
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"strconv"
	"strings"
	"sync"
)

// JSON-RPC 2.0 と LSP 3.17 のエラーコード。
const (
	CodeParseError           = -32700
	CodeInvalidRequest       = -32600
	CodeMethodNotFound       = -32601
	CodeInvalidParams        = -32602
	CodeInternalError        = -32603
	CodeServerNotInitialized = -32002
	CodeRequestCancelled     = -32800
	CodeContentModified      = -32801
)

type Error struct {
	Code    int             `json:"code"`
	Message string          `json:"message"`
	Data    json.RawMessage `json:"data,omitempty"`
}

func (e *Error) Error() string { return fmt.Sprintf("jsonrpc: %d %s", e.Code, e.Message) }

func NewError(code int, format string, args ...any) *Error {
	return &Error{Code: code, Message: fmt.Sprintf(format, args...)}
}

// ID は要求の id。数値・文字列の両方を区別して保持するため生 JSON のまま持つ。
type ID struct {
	raw json.RawMessage
}

func NumberID(n int64) ID { return ID{raw: json.RawMessage(strconv.FormatInt(n, 10))} }

func StringID(s string) ID {
	b, _ := json.Marshal(s)
	return ID{raw: b}
}

func (id ID) IsZero() bool { return len(id.raw) == 0 }

func (id ID) String() string { return string(id.raw) }

func (id ID) Equal(o ID) bool { return bytes.Equal(id.raw, o.raw) }

func (id ID) MarshalJSON() ([]byte, error) {
	if id.IsZero() {
		return []byte("null"), nil
	}
	return id.raw, nil
}

func (id *ID) UnmarshalJSON(data []byte) error {
	data = bytes.TrimSpace(data)
	if bytes.Equal(data, []byte("null")) {
		id.raw = nil
		return nil
	}
	if len(data) == 0 || !(data[0] == '"' || data[0] == '-' || (data[0] >= '0' && data[0] <= '9')) {
		return fmt.Errorf("jsonrpc: id must be a number or a string: %s", data)
	}
	id.raw = append(json.RawMessage(nil), data...)
	return nil
}

// Message は要求・通知・応答のいずれかを表す。
type Message struct {
	JSONRPC string          `json:"jsonrpc"`
	ID      ID              `json:"id,omitempty"`
	Method  string          `json:"method,omitempty"`
	Params  json.RawMessage `json:"params,omitempty"`
	Result  json.RawMessage `json:"result,omitempty"`
	Error   *Error          `json:"error,omitempty"`

	// hasID は id キーの存在記録（応答の `"result": null` と区別するため）。
	hasID bool
}

func (m *Message) IsRequest() bool { return m.Method != "" && !m.ID.IsZero() }

func (m *Message) IsNotification() bool { return m.Method != "" && m.ID.IsZero() }

func (m *Message) IsResponse() bool { return m.Method == "" }

func (m *Message) UnmarshalParams(v any) error {
	if len(m.Params) == 0 || bytes.Equal(bytes.TrimSpace(m.Params), []byte("null")) {
		return nil
	}
	return json.Unmarshal(m.Params, v)
}

func NewRequest(id ID, method string, params any) (*Message, error) {
	raw, err := marshalParams(params)
	if err != nil {
		return nil, err
	}
	return &Message{JSONRPC: "2.0", ID: id, Method: method, Params: raw}, nil
}

func NewNotification(method string, params any) (*Message, error) {
	raw, err := marshalParams(params)
	if err != nil {
		return nil, err
	}
	return &Message{JSONRPC: "2.0", Method: method, Params: raw}, nil
}

func NewResponse(id ID, result any) (*Message, error) {
	raw, err := json.Marshal(result)
	if err != nil {
		return nil, err
	}
	return &Message{JSONRPC: "2.0", ID: id, Result: raw}, nil
}

func NewErrorResponse(id ID, e *Error) *Message {
	return &Message{JSONRPC: "2.0", ID: id, Error: e}
}

func marshalParams(params any) (json.RawMessage, error) {
	if params == nil {
		return nil, nil
	}
	return json.Marshal(params)
}

// marshal は応答の `"result": null` が omitempty で落ちないよう手で JSON を組み立てる。
func (m *Message) marshal() ([]byte, error) {
	var buf bytes.Buffer
	buf.WriteString(`{"jsonrpc":"2.0"`)
	if !m.ID.IsZero() {
		buf.WriteString(`,"id":`)
		buf.Write(m.ID.raw)
	}
	if m.Method != "" {
		buf.WriteString(`,"method":`)
		b, _ := json.Marshal(m.Method)
		buf.Write(b)
		if len(m.Params) > 0 {
			buf.WriteString(`,"params":`)
			buf.Write(m.Params)
		}
	} else if m.Error != nil {
		buf.WriteString(`,"error":`)
		b, err := json.Marshal(m.Error)
		if err != nil {
			return nil, err
		}
		buf.Write(b)
	} else {
		buf.WriteString(`,"result":`)
		if len(m.Result) == 0 {
			buf.WriteString("null")
		} else {
			buf.Write(m.Result)
		}
	}
	buf.WriteByte('}')
	return buf.Bytes(), nil
}

type Reader struct {
	r *bufio.Reader
}

func NewReader(r io.Reader) *Reader {
	return &Reader{r: bufio.NewReaderSize(r, 64*1024)}
}

var ErrInvalidHeader = errors.New("jsonrpc: invalid header")

// ReadMessage は次のメッセージを読む。
// EOF なら io.EOF、ヘッダ破損なら回復不能な ErrInvalidHeader、本体 JSON 不正なら *Error（CodeParseError）を返す。
func (rd *Reader) ReadMessage() (*Message, error) {
	length := -1
	for {
		line, err := rd.r.ReadString('\n')
		if err != nil {
			if err == io.EOF && line == "" && length < 0 {
				return nil, io.EOF
			}
			return nil, fmt.Errorf("%w: %v", ErrInvalidHeader, err)
		}
		line = strings.TrimRight(line, "\r\n")
		if line == "" {
			if length < 0 {
				return nil, fmt.Errorf("%w: missing Content-Length", ErrInvalidHeader)
			}
			break
		}
		name, value, ok := strings.Cut(line, ":")
		if !ok {
			return nil, fmt.Errorf("%w: %q", ErrInvalidHeader, line)
		}
		if strings.EqualFold(strings.TrimSpace(name), "Content-Length") {
			n, err := strconv.Atoi(strings.TrimSpace(value))
			if err != nil || n < 0 {
				return nil, fmt.Errorf("%w: Content-Length %q", ErrInvalidHeader, value)
			}
			length = n
		}
	}
	body := make([]byte, length)
	if _, err := io.ReadFull(rd.r, body); err != nil {
		return nil, fmt.Errorf("%w: body: %v", ErrInvalidHeader, err)
	}
	return Decode(body)
}

func Decode(body []byte) (*Message, error) {
	var probe struct {
		JSONRPC string          `json:"jsonrpc"`
		ID      json.RawMessage `json:"id"`
		Method  string          `json:"method"`
		Params  json.RawMessage `json:"params"`
		Result  json.RawMessage `json:"result"`
		Error   *Error          `json:"error"`
	}
	if err := json.Unmarshal(body, &probe); err != nil {
		return nil, NewError(CodeParseError, "invalid JSON: %v", err)
	}
	m := &Message{JSONRPC: probe.JSONRPC, Method: probe.Method, Params: probe.Params, Result: probe.Result, Error: probe.Error}
	if len(probe.ID) > 0 {
		m.hasID = true
		if err := m.ID.UnmarshalJSON(probe.ID); err != nil {
			return nil, NewError(CodeInvalidRequest, "%v", err)
		}
	}
	if m.Method == "" && !m.hasID {
		return nil, NewError(CodeInvalidRequest, "message has neither method nor id")
	}
	return m, nil
}

// Writer は Content-Length 付きでメッセージを書き出す（複数 goroutine から安全）。
type Writer struct {
	mu sync.Mutex
	w  io.Writer
}

func NewWriter(w io.Writer) *Writer { return &Writer{w: w} }

func (wr *Writer) WriteMessage(m *Message) error {
	body, err := m.marshal()
	if err != nil {
		return err
	}
	wr.mu.Lock()
	defer wr.mu.Unlock()
	if _, err := fmt.Fprintf(wr.w, "Content-Length: %d\r\n\r\n", len(body)); err != nil {
		return err
	}
	_, err = wr.w.Write(body)
	return err
}

func Encode(m *Message) ([]byte, error) {
	var buf bytes.Buffer
	if err := NewWriter(&buf).WriteMessage(m); err != nil {
		return nil, err
	}
	return buf.Bytes(), nil
}
