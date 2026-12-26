//! 入力 try の出力を動かすテスト（plugins/rust/internal/rustbase の runFixtures が、生成したコードのクレートの tests/ に置く）。人が書く。
//! 走らせるのは、出力の Impl を、にせものの葉（このファイルの Fake）で組み立てたもの。葉は、呼ばれたことを、log に、
//! 「<葉> <引数>」で残し、fail に言われた失敗があれば、それを返す。load は「<id>!」、fallback は「<id>?」を返す。
//! 状態 myLog の単位も、同じ Fake: 値は lines。get は「get」、効果は「remember <text>」「stamp <code> <lines を , でつないだもの>」を、log に残す。

use std::cell::RefCell;
use std::rc::Rc;

use hozo_runtime::Error;
use rusttest_crate::app::{
    Broken, Impl, Leaves, Lost, MyLogState, Ops, Refused, Stale, Tag, Tagged,
};

/// 葉に返させる失敗。
#[derive(Clone)]
enum Fail {
    Refused,
    Lost(i64),
    Broken,
    Stale(i64),
    Tagged(&'static str),
    /// 仕様の例外でない失敗（入出力の失敗）
    Io,
    /// 分類の誤り（仕様の例外でない）
    Classification,
    /// ケースの誤り（仕様の例外でない）
    Case,
}

impl Fail {
    fn error(&self) -> Error {
        match self {
            Fail::Refused => Refused {}.into(),
            Fail::Lost(code) => Lost { code: *code }.into(),
            Fail::Broken => Broken {}.into(),
            Fail::Stale(code) => Stale {
                code: *code,
                note: "old".into(),
            }
            .into(),
            Fail::Tagged(name) => Tagged {
                tag: Tag {
                    name: (*name).into(),
                },
            }
            .into(),
            Fail::Io => Error::other(std::io::Error::new(std::io::ErrorKind::BrokenPipe, "pipe")),
            Fail::Classification => hozo_runtime::ClassificationError {
                classify: "app.Kind",
                hits: Vec::new(),
            }
            .into(),
            Fail::Case => hozo_runtime::CaseError {
                effect: "app.keep",
                param: "row",
                classify: "app.Kind",
                want: &["Held"],
                got: "Pending",
            }
            .into(),
        }
    }
}

#[derive(Default)]
struct Fake {
    log: RefCell<Vec<String>>,
    /// 「<葉> <引数>」の呼び出しが返す失敗
    fail: RefCell<Vec<(String, Fail)>>,
    /// 状態 myLog の値
    lines: RefCell<Vec<String>>,
}

impl Fake {
    fn called(&self, leaf: &str, arg: &dyn std::fmt::Display) -> Result<(), Error> {
        let line = format!("{leaf} {arg}");
        self.log.borrow_mut().push(line.clone());
        match self.fail.borrow().iter().find(|(at, _)| *at == line) {
            Some((_, fail)) => Err(fail.error()),
            None => Ok(()),
        }
    }
}

impl Leaves for Fake {
    fn send(&self, text: &String) -> Result<(), Error> {
        self.called("send", text)
    }

    fn soft(&self, text: &String) -> Result<(), Error> {
        self.called("soft", text)
    }

    fn check(&self, text: &String) -> Result<(), Error> {
        self.called("check", text)
    }

    fn load(&self, id: &String) -> Result<String, Error> {
        self.called("load", id)?;
        Ok(format!("{id}!"))
    }

    fn fallback(&self, id: &String) -> Result<String, Error> {
        self.called("fallback", id)?;
        Ok(format!("{id}?"))
    }

    fn all(&self, ids: &Vec<String>) -> Result<Vec<String>, Error> {
        Ok(ids.clone())
    }

    fn note(&self, text: &String) -> Result<(), Error> {
        self.called("note", text)
    }

    fn count(&self, code: &i64) -> Result<(), Error> {
        self.called("count", code)
    }
}

impl MyLogState for Fake {
    fn is_empty(&self) -> Result<bool, Error> {
        Ok(self.lines.borrow().is_empty())
    }

    fn get(&self) -> Result<Vec<String>, Error> {
        self.log.borrow_mut().push("get".to_string());
        Ok(self.lines.borrow().clone())
    }

    fn remember(&self, text: &String) -> Result<(), Error> {
        self.called("remember", text)
    }

    fn stamp(&self, code: &i64, lines: &Vec<String>) -> Result<(), Error> {
        self.called("stamp", &format!("{code} {}", lines.join(",")))
    }
}

/// build は、fails（「<葉> <引数>」と、その呼び出しが返す失敗）を言われた、にせものの葉の上に、Impl を組み立てる。
fn build(fails: &[(&str, Fail)]) -> (Rc<Fake>, Impl) {
    let fake = Rc::new(Fake::default());
    for (at, fail) in fails {
        fake.fail
            .borrow_mut()
            .push(((*at).to_string(), fail.clone()));
    }
    let app = Impl::new(fake.clone(), fake.clone());
    (fake, app)
}

/// build_with は、build と同じ。状態 myLog の値は、lines。
fn build_with(lines: &[&str], fails: &[(&str, Fail)]) -> (Rc<Fake>, Impl) {
    let (fake, app) = build(fails);
    *fake.lines.borrow_mut() = lines.iter().map(|line| s(line)).collect();
    (fake, app)
}

fn s(text: &str) -> String {
    text.to_string()
}

fn log(fake: &Fake) -> Vec<String> {
    fake.log.borrow().clone()
}

/// 仕様の例外でない失敗（Fail::Io）が、そのまま返ったこと。
fn is_io(err: &Error) -> bool {
    err.fqn().is_none() && err.source_other().is_some() && err.to_string() == "pipe"
}

// ---- 約束 language.contracts.Base.Failure の、try … catch の箇条

#[test]
fn a_try_without_a_failure_skips_the_catch_block() {
    let (fake, app) = build(&[]);
    app.relay(&s("a")).unwrap();
    assert_eq!(log(&fake), ["send a"]);
    let (fake, app) = build(&[]);
    let ops: &dyn Ops = &app;
    ops.quiet(&s("a")).unwrap();
    assert_eq!(log(&fake), ["send a"]);
}

#[test]
fn a_spec_exception_in_the_try_block_runs_the_catch_block_and_the_wiring_goes_on() {
    // 空の catch: 受けて、何もしない
    for fail in [Fail::Refused, Fail::Lost(3), Fail::Broken] {
        let (fake, app) = build(&[("send a", fail)]);
        app.quiet(&s("a")).unwrap();
        assert_eq!(log(&fake), ["send a"]);
    }
    // catch のブロックが、最後まで動けば、try の文の次の文へ進む
    let (fake, app) = build(&[("load a", Fail::Refused)]);
    assert_eq!(app.either(&s("a")).unwrap(), "a?");
    assert_eq!(log(&fake), ["load a", "fallback a"]);
}

#[test]
fn the_try_block_stops_at_the_failure() {
    // load が失敗したら、try のブロックの、後ろの note は、動かない
    let (fake, app) = build(&[("load a", Fail::Refused)]);
    app.inside(&s("a")).unwrap();
    assert_eq!(log(&fake), ["load a", "note a"]);
    let (fake, app) = build(&[]);
    app.inside(&s("a")).unwrap();
    assert_eq!(log(&fake), ["load a", "note a!"]);
}

#[test]
fn throw_e_returns_the_caught_exception_as_is() {
    let (fake, app) = build(&[("send a", Fail::Lost(3))]);
    let err = app.relay(&s("a")).unwrap_err();
    assert_eq!(err.downcast_ref::<Lost>(), Some(&Lost { code: 3 }));
    assert_eq!(log(&fake), ["send a", "note failed"]);
}

#[test]
fn a_failure_that_is_not_a_spec_exception_does_not_go_through_the_catch() {
    // catch (e): catch のブロックの note は、動かない
    let (fake, app) = build(&[("send a", Fail::Io)]);
    assert!(is_io(&app.relay(&s("a")).unwrap_err()));
    assert_eq!(log(&fake), ["send a"]);
    // 空の catch も、受けない
    let (_, app) = build(&[("send a", Fail::Io)]);
    assert!(is_io(&app.quiet(&s("a")).unwrap_err()));
    // 別の例外に替える catch も、替えない
    let (_, app) = build(&[("send a", Fail::Io)]);
    assert!(is_io(&app.replace(&s("a")).unwrap_err()));
    // val を入れる catch も、入れない
    let (fake, app) = build(&[("load a", Fail::Io)]);
    assert!(is_io(&app.either(&s("a")).unwrap_err()));
    assert_eq!(log(&fake), ["load a"]);
    // catch (e by 分類) も、残りのケースのアームを、通らない
    let (fake, app) = build(&[("send a", Fail::Io)]);
    assert!(is_io(&app.sorted(&s("a")).unwrap_err()));
    assert_eq!(log(&fake), ["send a"]);
    let (_, app) = build(&[("soft a", Fail::Io)]);
    assert!(is_io(&app.closed(&s("a")).unwrap_err()));
    // 入れ子: 内側も、外側も、受けない
    let (fake, app) = build(&[("load a", Fail::Io)]);
    assert!(is_io(&app.nested(&s("a")).unwrap_err()));
    assert_eq!(log(&fake), ["load a"]);
    // for の中の try: 残りの回も、動かない
    let (fake, app) = build(&[("load a", Fail::Io)]);
    assert!(is_io(&app.gather(&vec![s("a"), s("b")]).unwrap_err()));
    assert_eq!(log(&fake), ["load a"]);
}

// 約束 language.contracts.Base.ClassificationError: 分類の誤りは、仕様の例外ではなく、配線の catch は、受けない
#[test]
fn a_classification_error_does_not_go_through_the_catch() {
    let (fake, app) = build(&[("send a", Fail::Classification)]);
    let err = app.relay(&s("a")).unwrap_err();
    assert_eq!(err.classification().map(|e| e.classify), Some("app.Kind"));
    assert_eq!(log(&fake), ["send a"]);
    let (_, app) = build(&[("send a", Fail::Classification)]);
    assert!(app.quiet(&s("a")).unwrap_err().classification().is_some());
    let (fake, app) = build(&[("send a", Fail::Classification)]);
    assert!(app.sorted(&s("a")).unwrap_err().classification().is_some());
    assert_eq!(log(&fake), ["send a"]);
}

// 約束 language.contracts.Base.EntryCheck: ケースの誤りは、仕様の例外ではなく、配線の catch は、受けない
#[test]
fn a_case_error_does_not_go_through_the_catch() {
    let (fake, app) = build(&[("send a", Fail::Case)]);
    let err = app.relay(&s("a")).unwrap_err();
    assert_eq!(err.case().map(|e| e.got), Some("Pending"));
    assert_eq!(log(&fake), ["send a"]);
    let (_, app) = build(&[("load a", Fail::Case)]);
    assert!(app.either(&s("a")).unwrap_err().case().is_some());
}

#[test]
fn a_failure_in_the_catch_block_is_returned_like_any_other() {
    // catch のブロックの中の呼び出しの失敗（仕様の例外）は、受けた例外の代わりに、そのまま返る
    let (fake, app) = build(&[("send a", Fail::Refused), ("note failed", Fail::Broken)]);
    let err = app.relay(&s("a")).unwrap_err();
    assert_eq!(err.fqn(), Some("app.Broken"));
    assert_eq!(log(&fake), ["send a", "note failed"]);
    // 仕様の例外でない失敗も、同じ
    let (_, app) = build(&[("load a", Fail::Refused), ("fallback a", Fail::Io)]);
    assert!(is_io(&app.either(&s("a")).unwrap_err()));
}

#[test]
fn a_catch_block_can_throw_another_exception() {
    let (_, app) = build(&[("send a", Fail::Refused)]);
    let err = app.replace(&s("a")).unwrap_err();
    assert_eq!(err.downcast_ref::<Lost>(), Some(&Lost { code: 7 }));
    let (_, app) = build(&[]);
    app.replace(&s("a")).unwrap();
}

// ---- 外の val

#[test]
fn a_val_filled_in_the_try_block_or_in_the_catch_block_is_read_after() {
    let (fake, app) = build(&[]);
    assert_eq!(app.either(&s("a")).unwrap(), "a!");
    assert_eq!(log(&fake), ["load a"]);
    let (_, app) = build(&[("load a", Fail::Refused)]);
    assert_eq!(app.either(&s("a")).unwrap(), "a?");
    // 受けた例外の名前が v0 でも、同じ
    let (_, app) = build(&[]);
    assert_eq!(app.skip(&s("a")).unwrap(), "a!");
    let (_, app) = build(&[("load a", Fail::Refused)]);
    assert_eq!(app.skip(&s("a")).unwrap(), "a?");
    // 読まれていない val でも、try と catch は、動く
    let (fake, app) = build(&[("load a", Fail::Refused)]);
    app.unread(&s("a")).unwrap();
    assert_eq!(log(&fake), ["load a", "fallback a"]);
}

#[test]
fn a_val_filled_only_in_the_try_block_is_read_after_when_the_catch_never_returns() {
    let (fake, app) = build(&[]);
    assert_eq!(app.only(&s("a")).unwrap(), "a!");
    assert_eq!(log(&fake), ["load a", "note a!"]);
    let (fake, app) = build(&[("load a", Fail::Refused)]);
    let err = app.only(&s("a")).unwrap_err();
    assert!(err.downcast_ref::<Refused>().is_some());
    assert_eq!(log(&fake), ["load a", "note a"]);
    // try のブロックの、後ろの文の失敗でも、catch が動く
    let (fake, app) = build(&[("note a!", Fail::Refused)]);
    let err = app.only(&s("a")).unwrap_err();
    assert!(err.downcast_ref::<Refused>().is_some());
    assert_eq!(log(&fake), ["load a", "note a!", "note a"]);
}

#[test]
fn two_vals_are_filled_together_by_the_try_block_or_by_the_catch_block() {
    let (_, app) = build(&[]);
    assert_eq!(app.pair(&s("a")).unwrap(), ["a!", "a!!"]);
    // 二つ目の load が失敗したら、どちらの val も、catch のブロックが入れる
    let (fake, app) = build(&[("load a!", Fail::Refused)]);
    assert_eq!(app.pair(&s("a")).unwrap(), ["a?", "a??"]);
    assert_eq!(
        log(&fake),
        ["load a", "load a!", "fallback a", "fallback a?"]
    );
}

#[test]
fn a_val_read_only_in_the_catch_block_is_filled_by_the_try_block_or_by_the_catch_block() {
    // catch のブロックだけが読む val
    let (fake, app) = build(&[]);
    app.mended(&s("a")).unwrap();
    assert_eq!(log(&fake), ["load a"]);
    let (fake, app) = build(&[("load a", Fail::Refused)]);
    app.mended(&s("a")).unwrap();
    assert_eq!(log(&fake), ["load a", "fallback a", "note a?"]);
    // try のブロックの中と、catch のブロックの中だけで読む val
    let (fake, app) = build(&[]);
    app.noted(&s("a")).unwrap();
    assert_eq!(log(&fake), ["load a", "note a!"]);
    let (fake, app) = build(&[("note a!", Fail::Refused)]);
    app.noted(&s("a")).unwrap();
    assert_eq!(log(&fake), ["load a", "note a!", "fallback a", "note a?"]);
}

#[test]
fn a_disjoint_in_the_try_block_fills_the_vals_of_its_arms() {
    let (fake, app) = build(&[]);
    assert_eq!(app.apart(&s("a")).unwrap(), ["a!", "a?"]);
    assert_eq!(log(&fake), ["load a", "fallback a"]);
    // 一つ目のアームが失敗したら、二つ目のアームは、動かず、どちらの val も、catch のブロックが入れる
    let (fake, app) = build(&[("load a", Fail::Refused)]);
    assert_eq!(app.apart(&s("a")).unwrap(), ["a?", "a??"]);
    assert_eq!(log(&fake), ["load a", "fallback a", "fallback a?"]);
}

// ---- 集める文、for、入れ子

#[test]
fn a_for_with_a_try_collects_in_the_try_block_and_in_the_catch_block() {
    let (fake, app) = build(&[("load b", Fail::Refused)]);
    assert_eq!(
        app.gather(&vec![s("a"), s("b"), s("c")]).unwrap(),
        ["a!", "b?", "c!"]
    );
    assert_eq!(log(&fake), ["load a", "load b", "fallback b", "load c"]);
}

#[test]
fn a_for_with_a_try_goes_on_to_the_next_item_after_the_catch_block() {
    let (fake, app) = build(&[("load b", Fail::Refused)]);
    assert_eq!(
        app.each(&vec![s("a"), s("b"), s("c")]).unwrap(),
        ["a!", "c!"]
    );
    assert_eq!(log(&fake), ["load a", "load b", "note b", "load c"]);
    // 分類のケースに当たらない、仕様の例外（葉が、仕様にない例外を返した）は、そのまま返り、残りの回は、動かない
    let (fake, app) = build(&[("load a", Fail::Broken)]);
    let err = app.each(&vec![s("a"), s("b")]).unwrap_err();
    assert_eq!(err.fqn(), Some("app.Broken"));
    assert_eq!(log(&fake), ["load a"]);
    // throw e のアーム
    let (_, app) = build(&[("load a", Fail::Lost(5))]);
    let err = app.each(&vec![s("a"), s("b")]).unwrap_err();
    assert_eq!(err.downcast_ref::<Lost>(), Some(&Lost { code: 5 }));
}

#[test]
fn an_outer_try_catches_what_the_inner_catch_throws_again() {
    let (fake, app) = build(&[]);
    assert_eq!(app.nested(&s("a")).unwrap(), "a!");
    assert_eq!(log(&fake), ["load a"]);
    let (fake, app) = build(&[("load a", Fail::Refused)]);
    assert_eq!(app.nested(&s("a")).unwrap(), "a?");
    assert_eq!(
        log(&fake),
        ["load a", "note inner", "note outer", "fallback a"]
    );
    // 内側の catch のブロックの中の失敗も、外側が受ける
    let (fake, app) = build(&[("load a", Fail::Refused), ("note inner", Fail::Broken)]);
    assert_eq!(app.nested(&s("a")).unwrap(), "a?");
    assert_eq!(
        log(&fake),
        ["load a", "note inner", "note outer", "fallback a"]
    );
}

// ---- 受けた例外の match

#[test]
fn a_caught_match_runs_the_arm_of_the_case_of_the_exception() {
    // 残りのケースを持つ分類: Refused と Lost は Soft、ほかは Hard（throw e）
    for fail in [Fail::Refused, Fail::Lost(1)] {
        let (fake, app) = build(&[("send a", fail)]);
        app.sorted(&s("a")).unwrap();
        assert_eq!(log(&fake), ["send a", "note soft"]);
    }
    let (fake, app) = build(&[("send a", Fail::Broken)]);
    let err = app.sorted(&s("a")).unwrap_err();
    assert!(err.downcast_ref::<Broken>().is_some());
    assert_eq!(log(&fake), ["send a"]);
    // 残りのケースを持たない分類: none のアームと、else のアーム
    let (fake, app) = build(&[("soft a", Fail::Refused)]);
    app.closed(&s("a")).unwrap();
    assert_eq!(log(&fake), ["soft a"]);
    let (fake, app) = build(&[("soft a", Fail::Lost(1))]);
    app.closed(&s("a")).unwrap();
    assert_eq!(log(&fake), ["soft a", "note lost"]);
}

#[test]
fn an_exception_outside_every_case_of_a_closed_classification_is_returned_as_is() {
    // 葉が、仕様にない例外を返した: どのアームも動かず、その例外が、そのまま返る
    let (fake, app) = build(&[("soft a", Fail::Stale(9))]);
    let err = app.closed(&s("a")).unwrap_err();
    assert_eq!(err.downcast_ref::<Stale>().map(|e| e.code), Some(9));
    assert_eq!(log(&fake), ["soft a"]);
    // 値を返す match でも、同じ
    let (fake, app) = build(&[("soft a", Fail::Broken)]);
    let err = app.label(&s("a")).unwrap_err();
    assert_eq!(err.fqn(), Some("app.Broken"));
    assert_eq!(log(&fake), ["soft a"]);
}

#[test]
fn a_caught_match_gives_the_value_of_its_arm() {
    // 値を入れる文
    let (fake, app) = build(&[("send a", Fail::Lost(1))]);
    assert_eq!(app.pick(&s("a")).unwrap(), "a?");
    assert_eq!(log(&fake), ["load a", "send a", "fallback a"]);
    let (_, app) = build(&[("send a", Fail::Broken)]);
    assert_eq!(app.pick(&s("a")).unwrap_err().fqn(), Some("app.Broken"));
    let (_, app) = build(&[]);
    assert_eq!(app.pick(&s("a")).unwrap(), "a!");
    // val
    let (_, app) = build(&[]);
    assert_eq!(app.label(&s("a")).unwrap(), "sent");
    let (fake, app) = build(&[("soft a", Fail::Refused)]);
    assert_eq!(app.label(&s("a")).unwrap(), "refused");
    assert_eq!(log(&fake), ["soft a", "note refused"]);
    let (_, app) = build(&[("soft a", Fail::Lost(1))]);
    assert_eq!(app.label(&s("a")).unwrap(), "lost");
}

#[test]
fn a_caught_match_does_not_depend_on_the_written_order_of_its_arms() {
    // アームは Hard、Lossy、Soft の順に書いてある
    let (fake, app) = build(&[("send a", Fail::Refused)]);
    app.swapped(&s("a")).unwrap();
    assert_eq!(log(&fake), ["send a", "note soft"]);
    let (fake, app) = build(&[("send a", Fail::Lost(1))]);
    app.swapped(&s("a")).unwrap();
    assert_eq!(log(&fake), ["send a", "note lossy"]);
    let (fake, app) = build(&[("send a", Fail::Broken)]);
    let err = app.swapped(&s("a")).unwrap_err();
    assert!(err.downcast_ref::<Broken>().is_some());
    assert_eq!(log(&fake), ["send a"]);
}

#[test]
fn an_arm_of_the_rest_case_and_another_case_takes_every_exception_the_other_arms_do_not() {
    let (fake, app) = build(&[("send a", Fail::Refused)]);
    app.lumped(&s("a")).unwrap();
    assert_eq!(log(&fake), ["send a", "note soft"]);
    for fail in [Fail::Lost(1), Fail::Broken] {
        let (fake, app) = build(&[("send a", fail)]);
        app.lumped(&s("a")).unwrap();
        assert_eq!(log(&fake), ["send a", "note hard"]);
    }
}

#[test]
fn an_arm_of_every_case_takes_every_spec_exception() {
    for fail in [Fail::Refused, Fail::Lost(1), Fail::Broken] {
        let (fake, app) = build(&[("send a", fail)]);
        app.whole(&s("a")).unwrap();
        assert_eq!(log(&fake), ["send a", "note whole"]);
    }
    // 仕様の例外でない失敗は、このアームも、通らない
    let (fake, app) = build(&[("send a", Fail::Io)]);
    assert!(is_io(&app.whole(&s("a")).unwrap_err()));
    assert_eq!(log(&fake), ["send a"]);
    // 値を返す match
    let (_, app) = build(&[]);
    assert_eq!(app.whole_value(&s("a")).unwrap(), "a!");
    let (fake, app) = build(&[("load a", Fail::Refused)]);
    assert_eq!(app.whole_value(&s("a")).unwrap(), "a?");
    assert_eq!(log(&fake), ["load a", "fallback a"]);
}

#[test]
fn a_caught_exception_named_by_a_rust_keyword_is_thrown_again_as_is() {
    let (fake, app) = build(&[("send a", Fail::Lost(3))]);
    let err = app.reserved(&s("a")).unwrap_err();
    assert_eq!(err.downcast_ref::<Lost>(), Some(&Lost { code: 3 }));
    assert_eq!(log(&fake), ["send a", "note failed"]);
}

// ---- 受けた例外の値

#[test]
fn a_caught_value_is_the_argument_of_the_exception() {
    // でありうる例外が一つ
    let (_, app) = build(&[]);
    assert_eq!(app.code(&s("a")).unwrap(), 0);
    let (_, app) = build(&[("soft a", Fail::Refused)]);
    assert_eq!(app.code(&s("a")).unwrap(), 1);
    let (_, app) = build(&[("soft a", Fail::Lost(42))]);
    assert_eq!(app.code(&s("a")).unwrap(), 42);
    // でありうる例外が二つ: どちらの例外の値も、読む
    let (fake, app) = build(&[("check a", Fail::Lost(4))]);
    app.codes(&s("a")).unwrap();
    assert_eq!(log(&fake), ["check a", "count 4"]);
    let (fake, app) = build(&[("check a", Fail::Stale(8))]);
    app.codes(&s("a")).unwrap();
    assert_eq!(log(&fake), ["check a", "count 8"]);
    let (fake, app) = build(&[("check a", Fail::Refused)]);
    assert_eq!(app.codes(&s("a")).unwrap_err().fqn(), Some("app.Refused"));
    assert_eq!(log(&fake), ["check a"]);
}

#[test]
fn a_caught_value_can_be_the_argument_of_another_exception() {
    let (_, app) = build(&[("check a", Fail::Stale(8))]);
    let err = app.recode(&s("a")).unwrap_err();
    assert_eq!(err.downcast_ref::<Lost>(), Some(&Lost { code: 8 }));
    let (_, app) = build(&[("check a", Fail::Refused)]);
    assert!(app
        .recode(&s("a"))
        .unwrap_err()
        .downcast_ref::<Refused>()
        .is_some());
    let (_, app) = build(&[("check a", Fail::Io)]);
    assert!(is_io(&app.recode(&s("a")).unwrap_err()));
}

#[test]
fn a_caught_value_reaches_a_literal_field_and_the_field_after_it() {
    let (fake, app) = build(&[("remember a", Fail::Tagged("n"))]);
    app.kind(&s("a")).unwrap();
    assert_eq!(log(&fake), ["remember a", "note x", "note n"]);
    // 残りのケース（throw e）
    let (fake, app) = build(&[("remember a", Fail::Refused)]);
    let err = app.kind(&s("a")).unwrap_err();
    assert!(err.downcast_ref::<Refused>().is_some());
    assert_eq!(log(&fake), ["remember a"]);
}

// ---- 状態

#[test]
fn a_statement_reads_a_state_and_a_caught_value() {
    let (fake, app) = build_with(&["l1", "l2"], &[("check a", Fail::Stale(8))]);
    app.stamped(&s("a")).unwrap();
    assert_eq!(log(&fake), ["check a", "get", "stamp 8 l1,l2"]);
    // 別のアームは、状態を読まない
    let (fake, app) = build_with(&["l1"], &[("check a", Fail::Refused)]);
    let err = app.stamped(&s("a")).unwrap_err();
    assert!(err.downcast_ref::<Refused>().is_some());
    assert_eq!(log(&fake), ["check a"]);
}

#[test]
fn a_state_is_read_in_the_catch_block_whose_exception_has_its_name() {
    let (fake, app) = build_with(&["l1"], &[("send a", Fail::Refused)]);
    app.renamed(&s("a")).unwrap();
    assert_eq!(log(&fake), ["send a", "get", "stamp 2 l1"]);
    // 失敗がなければ、状態を読まない
    let (fake, app) = build_with(&["l1"], &[]);
    app.renamed(&s("a")).unwrap();
    assert_eq!(log(&fake), ["send a"]);
}

#[test]
fn a_state_read_before_a_match_is_used_in_the_try_block_and_in_the_catch_block_of_an_arm() {
    // 状態は、match の前に、一度だけ読む。try のブロックも、catch のブロック（受けた例外の名前は my_log）も、その値を使う
    let (fake, app) = build_with(&["l1", "l2"], &[("send a", Fail::Refused)]);
    app.shadowed(&s("a")).unwrap();
    assert_eq!(
        log(&fake),
        ["get", "stamp 1 l1,l2", "send a", "note l1", "note l2"]
    );
    let (fake, app) = build_with(&["l1"], &[]);
    app.shadowed(&s("a")).unwrap();
    assert_eq!(log(&fake), ["get", "stamp 1 l1", "send a"]);
    let (fake, app) = build_with(&[], &[]);
    app.shadowed(&s("a")).unwrap();
    assert_eq!(log(&fake), ["get"]);
}

// catch のブロックが動くとき、try のブロックが集めた値と入れた値は、残らない。前の回が集めた値は、残る
#[test]
fn a_catch_block_starts_without_what_the_try_block_collected() {
    let ids = vec![s("a"), s("b"), s("c")];
    let (_, app) = build(&[("load b", Fail::Refused)]);
    assert_eq!(app.restart(&ids).unwrap(), ["a?", "b?", "c?"]);
    let (_, app) = build(&[]);
    assert_eq!(app.restart(&ids).unwrap(), ["a!", "b!", "c!"]);
    let (_, app) = build(&[("note b", Fail::Refused)]);
    assert_eq!(app.per_item(&ids).unwrap(), ["a", "b?", "c"]);
    let (_, app) = build(&[("note inner", Fail::Refused)]);
    assert_eq!(app.switched(&ids).unwrap(), ["a?", "b?", "c?"]);
    let (_, app) = build(&[("note outer", Fail::Refused)]);
    assert_eq!(app.stacked(&ids).unwrap(), ["a!", "b!", "c!"]);
    let (_, app) = build(&[("note inner", Fail::Refused), ("note outer", Fail::Refused)]);
    assert_eq!(app.stacked(&ids).unwrap(), ["a!", "b!", "c!"]);
    let (_, app) = build(&[("note b", Fail::Refused)]);
    assert_eq!(
        app.split(&vec![s("a"), s("b")]).unwrap(),
        [vec!["a!"], vec!["a", "b?"]]
    );
}
