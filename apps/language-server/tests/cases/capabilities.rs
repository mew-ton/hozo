use super::*;

#[test]
fn capabilities() {
    let mut t = Suite::new();
    t.case("選んだ数え方と、文書の同期の形", || {
            let got = server::capabilities(&PositionEncoding::Utf8);
            let json = serde_json::to_string(&got).unwrap();
            assert_eq!(
                json,
                r#"{"capabilities":{"positionEncoding":"utf-8","textDocumentSync":{"openClose":true,"change":1,"save":{"includeText":false}},"documentSymbolProvider":true,"definitionProvider":true,"hoverProvider":true}}"#
            );
            let got = server::capabilities(&PositionEncoding::Utf16);
            assert_eq!(got.capabilities.position_encoding, PositionEncoding::Utf16);
        });
    t.finish();
}

#[test]
fn documents() {
    let mut t = Suite::new();
    drives::opened(&mut t);
    let root = "/w".to_string();
    let before = || vec![document("a.hozo", "1"), document("b.hozo", "2")];
    t.case(
        "opened: なければ、後ろに足す。パスは、ルートからの相対",
        || {
            let got = server::opened(&before(), &root, &open("file:///w/sub/c%20d.hozo", "3"));
            let mut want = before();
            want.push(document("sub/c d.hozo", "3"));
            assert_eq!(got, want);
        },
    );
    t.case(
        "opened: 同じ path の文書は、中身を替える。並びは、変えない",
        || {
            let got = server::opened(&before(), &root, &open("file:///w/a.hozo", "9"));
            assert_eq!(got, vec![document("a.hozo", "9"), document("b.hozo", "2")]);
        },
    );
    t.case(
        "ルートの外のファイルは、絶対パス。hozo: の URI は、そのまま",
        || {
            let got = server::opened(&[], &root, &open("file:///work/a.hozo", "1"));
            assert_eq!(got, vec![document("/work/a.hozo", "1")]);
            let got = server::opened(&[], &root, &open("hozo:plugin/http/spec/http.hozo", "1"));
            assert_eq!(got, vec![document("hozo:plugin/http/spec/http.hozo", "1")]);
        },
    );
    t.case(
        "パスにならない URI の通知は、並びを変えない",
        || {
            let got = server::opened(&before(), &root, &open("untitled:Untitled-1", "x"));
            assert_eq!(got, before());
            let got = server::changed(&before(), &root, &change("git:/w/a.hozo", &["x"]));
            assert_eq!(got, before());
            let got = server::closed(&before(), &root, &close("untitled:a.hozo"));
            assert_eq!(got, before());
        },
    );
    t.case(
        "changed: 最後の要素の text。開いていなければ、足す",
        || {
            let got = server::changed(&before(), &root, &change("file:///w/b.hozo", &["x", "y"]));
            assert_eq!(got, vec![document("a.hozo", "1"), document("b.hozo", "y")]);
            let got = server::changed(&[], &root, &change("file:///w/b.hozo", &["y"]));
            assert_eq!(got, vec![document("b.hozo", "y")]);
        },
    );
    t.case(
        "changed: contentChanges が空なら、変えない",
        || {
            let got = server::changed(&before(), &root, &change("file:///w/b.hozo", &[]));
            assert_eq!(got, before());
        },
    );
    t.case(
        "closed: 同じ path の文書を除く。なければ、変えない",
        || {
            let got = server::closed(&before(), &root, &close("file:///w/a.hozo"));
            assert_eq!(got, vec![document("b.hozo", "2")]);
            let got = server::closed(&before(), &root, &close("file:///w/c.hozo"));
            assert_eq!(got, before());
        },
    );
    t.finish();
}

#[test]
fn published_current() {
    let mut t = Suite::new();
    drives::uris(&mut t);
    use PositionEncoding::{Utf16, Utf8};
    t.case(
        "ファイルごとに一つ。並びは、最初に現れた順で、中は、診断の順",
        || {
            let all = [
                found("A", Some("b.hozo"), None),
                found("B", Some("a.hozo"), None),
                found("C", Some("b.hozo"), None),
            ];
            let got = published(Utf8, &all, &[], &[]).current;
            assert_eq!(
                uris(&got),
                vec![("file:///w/b.hozo", 2), ("file:///w/a.hozo", 1)]
            );
            let codes: Vec<&str> = got[0].diagnostics.iter().map(|d| d.code.as_str()).collect();
            assert_eq!(codes, vec!["A", "C"]);
        },
    );
    t.case(
        "診断の項目の写し。range がなければ、0 行 0 文字",
        || {
            let mut warning = found("DOC_REQ1", Some("a.hozo"), None);
            warning.severity = Severity::Warning;
            let all = [found("RES_REQ1", Some("a.hozo"), None), warning];
            let got = published(Utf8, &all, &[], &[]).current;
            assert_eq!(
                got[0].diagnostics[0],
                Diagnostic {
                    range: span((0, 0), (0, 0)),
                    severity: 1,
                    code: "RES_REQ1".to_string(),
                    source: "hozoc".to_string(),
                    message: "RES_REQ1 のメッセージ".to_string(),
                }
            );
            assert_eq!(got[0].diagnostics[1].severity, 2);
        },
    );
    t.case(
        "file がなければ、hozo.toml。URI のパスは、パーセントの符号にする",
        || {
            let all = [
                found("IO_REQ1", None, None),
                found("A", Some("sub/c d.hozo"), None),
                found("B", Some("仕様.hozo"), None),
                found("C", Some("/out/x.hozo"), None),
                found("D", Some("hozo:plugin/http/spec/http.hozo"), None),
            ];
            let got = published(Utf8, &all, &[], &[]).current;
            let want = vec![
                ("file:///w/hozo.toml", 1),
                ("file:///w/sub/c%20d.hozo", 1),
                ("file:///w/%E4%BB%95%E6%A7%98.hozo", 1),
                ("file:///out/x.hozo", 1),
                ("hozo:plugin/http/spec/http.hozo", 1),
            ];
            assert_eq!(uris(&got), want);
        },
    );
    t.case(
        "位置: 行と列から 1 を引く。列より前を、数え方で数える",
        || {
            // 2 行目は、「あ」（UTF-8 で 3 バイト、UTF-16 で 1）、「😀」（4 バイト、2）、「x」
            let files = [source("a.hozo", "ab\r\nあ😀x\n")];
            let all = [found("A", Some("a.hozo"), Some(((1, 2), (2, 4))))];
            let got = published(Utf8, &all, &files, &[]).current;
            assert_eq!(got[0].diagnostics[0].range, span((0, 1), (1, 8)));
            let got = published(Utf16, &all, &files, &[]).current;
            assert_eq!(got[0].diagnostics[0].range, span((0, 1), (1, 4)));
        },
    );
    t.case(
        "行の終わりの \\r は、行に入れない。列が、行より後ろなら、行の長さまで",
        || {
            let files = [source("a.hozo", "ab\r\nc")];
            let all = [found("A", Some("a.hozo"), Some(((1, 3), (1, 9))))];
            let got = published(Utf8, &all, &files, &[]).current;
            assert_eq!(got[0].diagnostics[0].range, span((0, 2), (0, 2)));
        },
    );
    t.case(
        "ファイルか、行がなければ、列から 1 を引く",
        || {
            let files = [source("a.hozo", "あ")];
            let all = [
                found("A", Some("b.hozo"), Some(((1, 2), (1, 3)))),
                found("B", Some("a.hozo"), Some(((5, 2), (5, 3)))),
            ];
            let got = published(Utf8, &all, &files, &[]).current;
            assert_eq!(got[0].diagnostics[0].range, span((0, 1), (0, 2)));
            assert_eq!(got[1].diagnostics[0].range, span((4, 1), (4, 2)));
        },
    );
    t.finish();
}

#[test]
fn published_send() {
    let mut t = Suite::new();
    use PositionEncoding::Utf8;
    let a = || found("A", Some("a.hozo"), None);
    let b = || found("B", Some("b.hozo"), None);
    t.case(
        "前に送っていなければ、current を、すべて送る",
        || {
            let got = published(Utf8, &[a(), b()], &[], &[]);
            assert_eq!(got.send, got.current);
            assert_eq!(got.send.len(), 2);
        },
    );
    t.case(
        "診断がなく、前にも送っていなければ、何も送らない",
        || {
            let got = published(Utf8, &[], &[], &[]);
            assert_eq!((got.send.len(), got.current.len()), (0, 0));
        },
    );
    t.case(
        "同じ内容は、送らない。変わったものは、送る",
        || {
            let before = published(Utf8, &[a(), b()], &[], &[]).current;
            let changed = found("C", Some("b.hozo"), None);
            let got = published(Utf8, &[a(), changed], &[], &before);
            assert_eq!(uris(&got.send), vec![("file:///w/b.hozo", 1)]);
            assert_eq!(got.send[0].diagnostics[0].code, "C");
            assert_eq!(got.current.len(), 2);
        },
    );
    t.case(
        "診断がなくなったファイルには、空を送る。current の後ろに、previous の順",
        || {
            let before = published(Utf8, &[a(), b()], &[], &[]).current;
            let c = found("C", Some("c.hozo"), None);
            let got = published(Utf8, &[c], &[], &before);
            let want = vec![
                ("file:///w/c.hozo", 1),
                ("file:///w/a.hozo", 0),
                ("file:///w/b.hozo", 0),
            ];
            assert_eq!(uris(&got.send), want);
            assert_eq!(uris(&got.current), vec![("file:///w/c.hozo", 1)]);
        },
    );
    t.case("空を送った後は、もう送らない", || {
        let before = published(Utf8, &[a()], &[], &[]).current;
        let cleared = published(Utf8, &[], &[], &before);
        assert_eq!(uris(&cleared.send), vec![("file:///w/a.hozo", 0)]);
        let got = published(Utf8, &[], &[], &cleared.current);
        assert_eq!(got.send.len(), 0);
    });
    t.finish();
}
