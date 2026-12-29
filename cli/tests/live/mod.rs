//! 走っている `hozoc lsp` と、やり取りする: メッセージを一つずつ送り、書かれたものを一つずつ読む。プラグインの実行は、門
//! （[`Gate`]）で、止められる。

use std::io::{Read, Write};
use std::sync::{mpsc, Arc, Condvar, Mutex};
use std::thread;
use std::time::Duration;

/// プラグインの実行の入口の門: 入った回数を数え、閉じていれば、通すまで、待たせる。
pub struct Gate {
    /// 入った回数と、通してよい回数。
    passed: Mutex<(usize, usize)>,
    moved: Condvar,
}

impl Gate {
    /// いつも通す門。
    pub fn open() -> Arc<Gate> {
        Arc::new(Gate {
            passed: Mutex::new((0, usize::MAX)),
            moved: Condvar::new(),
        })
    }

    /// `pass` を呼んだ回数だけ、通す門。
    pub fn shut() -> Arc<Gate> {
        Arc::new(Gate {
            passed: Mutex::new((0, 0)),
            moved: Condvar::new(),
        })
    }

    pub fn enter(&self) {
        let mut passed = self.passed.lock().unwrap();
        passed.0 += 1;
        self.moved.notify_all();
        let mine = passed.0;
        let _unused = self.moved.wait_while(passed, |passed| mine > passed.1);
    }

    /// 入った回数。
    pub fn entered(&self) -> usize {
        self.passed.lock().unwrap().0
    }

    /// 入った回数が `count` になるまで、待つ。
    pub fn wait(&self, count: usize) {
        let passed = self.passed.lock().unwrap();
        let (passed, late) = self
            .moved
            .wait_timeout_while(passed, PATIENCE, |passed| passed.0 < count)
            .unwrap();
        assert!(!late.timed_out(), "入った回数が {} のまま", passed.0);
    }

    /// 待っているものを、一つ通す。
    pub fn pass(&self) {
        self.passed.lock().unwrap().1 += 1;
        self.moved.notify_all();
    }
}

/// 待つ長さの上限。超えたら、テストは、落ちる。
const PATIENCE: Duration = Duration::from_secs(120);

/// 送られたバイト列を、順に読む入力。送る側がなくなれば、終わり。
struct Piped(mpsc::Receiver<Vec<u8>>, Vec<u8>);

impl Read for Piped {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        while self.1.is_empty() {
            match self.0.recv() {
                Ok(bytes) => self.1 = bytes,
                Err(_) => return Ok(0),
            }
        }
        let count = buffer.len().min(self.1.len());
        buffer[..count].copy_from_slice(&self.1[..count]);
        self.1.drain(..count);
        Ok(count)
    }
}

/// 書かれたバイト列を、送る出力。
struct Sending(mpsc::Sender<Vec<u8>>);

impl Write for Sending {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let _ = self.0.send(bytes.to_vec());
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// 走っている `hozoc lsp`。
pub struct Live {
    input: Option<mpsc::Sender<Vec<u8>>>,
    output: mpsc::Receiver<Vec<u8>>,
    /// 書かれたバイト列のうち、まだ `next` が返していないもの。
    pub written: Vec<u8>,
    ended: Option<thread::JoinHandle<i32>>,
    pub gate: Arc<Gate>,
}

/// `run`（標準入力と、標準出力を受け取って、`hozoc lsp` を走らせ、終了コードを返す）を、別のスレッドで走らせる。
pub fn start(
    gate: Arc<Gate>,
    run: impl FnOnce(Box<dyn Read + Send>, Box<dyn Write>) -> i32 + Send + 'static,
) -> Live {
    let (input, piped) = mpsc::channel::<Vec<u8>>();
    let (wrote, output) = mpsc::channel::<Vec<u8>>();
    let ended =
        thread::spawn(move || run(Box::new(Piped(piped, Vec::new())), Box::new(Sending(wrote))));
    Live {
        input: Some(input),
        output,
        written: Vec::new(),
        ended: Some(ended),
        gate,
    }
}

impl Live {
    /// バイト列を送る。
    pub fn write(&self, bytes: Vec<u8>) {
        self.input.as_ref().unwrap().send(bytes).unwrap();
    }

    /// 本文 `body` を送る。
    pub fn send(&self, body: &str) {
        self.write(format!("Content-Length: {}\r\n\r\n{body}", body.len()).into_bytes());
    }

    /// 書かれた、次の本文。書かれるまで、待つ。
    pub fn next(&mut self) -> String {
        loop {
            if let Some((body, rest)) = unframed(&self.written) {
                self.written = rest;
                return body;
            }
            let more = self.output.recv_timeout(PATIENCE).expect("書かれない");
            self.written.extend(more);
        }
    }

    /// 要求 `shutdown`（`id` は `id`）を送って、その答えまでに書かれた、ほかの本文を返す: 先に送ったメッセージを、読み終えて
    /// いる。
    pub fn settled(&mut self, id: usize) -> Vec<String> {
        self.send(&format!(
            r#"{{"jsonrpc":"2.0","id":{id},"method":"shutdown"}}"#
        ));
        let answer = format!(r#"{{"jsonrpc":"2.0","id":{id},"result":null}}"#);
        let mut got = Vec::new();
        loop {
            let body = self.next();
            if body == answer {
                return got;
            }
            got.push(body);
        }
    }

    /// 標準入力を閉じて、終わるのを待つ。返すのは、終了コード。書かれた残りは、`written` に足す。
    pub fn end(&mut self) -> i32 {
        self.input = None;
        let code = self.ended();
        self.written.extend(self.output.try_iter().flatten());
        code
    }

    /// 終わるのを待つ。返すのは、終了コード。終わらなければ、門を開けてから、落ちる。
    pub fn ended(&mut self) -> i32 {
        let ended = self.ended.take().unwrap();
        let waited = std::time::Instant::now();
        while !ended.is_finished() && waited.elapsed() < Duration::from_secs(20) {
            thread::sleep(Duration::from_millis(5));
        }
        let finished = ended.is_finished();
        self.gate.passed.lock().unwrap().1 = usize::MAX;
        self.gate.moved.notify_all();
        assert!(finished, "終わらない");
        ended.join().unwrap()
    }
}

/// `bytes` の先頭の、メッセージ一つの本文と、残り。そろっていなければ、ない。
pub fn unframed(bytes: &[u8]) -> Option<(String, Vec<u8>)> {
    let end = bytes.windows(4).position(|w| w == b"\r\n\r\n")?;
    let header = std::str::from_utf8(&bytes[..end]).unwrap();
    let length: usize = header
        .strip_prefix("Content-Length: ")
        .unwrap()
        .parse()
        .unwrap();
    let body = bytes.get(end + 4..end + 4 + length)?;
    let rest = bytes[end + 4 + length..].to_vec();
    Some((String::from_utf8(body.to_vec()).unwrap(), rest))
}
