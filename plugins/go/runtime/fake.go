package runtime

// Fake は値を返すメソッド 1 つ分のテスト用フェイク（GO_REQ13）。零値のまま使用可（非スレッドセーフ）。
type Fake[A, R any] struct {
	// Calls は呼び出された引数の履歴（呼び出し順）。
	Calls []A

	set   bool
	value R
	err   error
	at    map[int]fakeResult[R] // 何回目の呼び出しか（1 から）→ その回だけの結果
}

type fakeResult[R any] struct {
	value R
	err   error
}

// Returns は以降の呼び出しで v を返すよう設定する。
func (f *Fake[A, R]) Returns(v R) { f.set, f.value, f.err = true, v, nil }

// Throws は以降の呼び出しで err を返すよう設定する。
func (f *Fake[A, R]) Throws(err error) {
	var zero R
	f.set, f.value, f.err = true, zero, err
}

// ReturnsAt は n 回目（1 始まり）の呼び出しだけ v を返すよう設定する。
func (f *Fake[A, R]) ReturnsAt(n int, v R) { f.setAt(n, fakeResult[R]{value: v}) }

// ThrowsAt は n 回目（1 始まり）の呼び出しだけ err を返すよう設定する。
func (f *Fake[A, R]) ThrowsAt(n int, err error) { f.setAt(n, fakeResult[R]{err: err}) }

func (f *Fake[A, R]) setAt(n int, r fakeResult[R]) {
	if f.at == nil {
		f.at = map[int]fakeResult[R]{}
	}
	f.at[n] = r
}

// Call は引数を記録し、ReturnsAt/ThrowsAt → Returns/Throws → impl → 零値 の優先順で結果を返す。
func (f *Fake[A, R]) Call(args A, impl func() (R, error)) (R, error) {
	f.Calls = append(f.Calls, args)
	if r, ok := f.at[len(f.Calls)]; ok {
		return r.value, r.err
	}
	if f.set || impl == nil {
		return f.value, f.err
	}
	return impl()
}

// FakeVoid は値を返さないメソッド 1 つ分のテスト用フェイク（GO_REQ13）。零値のまま使用可（非スレッドセーフ）。
type FakeVoid[A any] struct {
	// Calls は呼び出された引数の履歴（呼び出し順）。
	Calls []A

	set bool
	err error
	at  map[int]error // 何回目の呼び出しか（1 から）→ その回だけの結果（nil は、正常に終わる）
}

// Returns は以降の呼び出しを正常終了にする。
func (f *FakeVoid[A]) Returns() { f.set, f.err = true, nil }

// Throws は以降の呼び出しで err を返すよう設定する。
func (f *FakeVoid[A]) Throws(err error) { f.set, f.err = true, err }

// ReturnsAt は n 回目（1 始まり）の呼び出しだけ正常終了にする。
func (f *FakeVoid[A]) ReturnsAt(n int) { f.setAt(n, nil) }

// ThrowsAt は n 回目（1 始まり）の呼び出しだけ err を返すよう設定する。
func (f *FakeVoid[A]) ThrowsAt(n int, err error) { f.setAt(n, err) }

func (f *FakeVoid[A]) setAt(n int, err error) {
	if f.at == nil {
		f.at = map[int]error{}
	}
	f.at[n] = err
}

// Call は引数を記録し、ReturnsAt/ThrowsAt → Returns/Throws → impl → nil の優先順で結果を返す。
func (f *FakeVoid[A]) Call(args A, impl func() error) error {
	f.Calls = append(f.Calls, args)
	if err, ok := f.at[len(f.Calls)]; ok {
		return err
	}
	if f.set || impl == nil {
		return f.err
	}
	return impl()
}
