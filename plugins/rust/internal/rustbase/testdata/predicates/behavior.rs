//! 入力 predicates の出力を動かすテスト（plugins/rust/internal/rustbase の runFixtures が、生成したコードのクレートの tests/ に置く）。人が書く。
//! 走らせるのは、出力の Impl を、メモリの上の状態の単位、葉、分類の述語（このファイルの Memory）で組み立てたもの。
//! 効果は、呼ばれたことを lines に残し、状態（token、backup、memo）を読んだ回数と、述語を呼んだ回数を数える: どのアームが走り、どこで状態を読んだかを、
//! 値で見分ける。liar を立てると、述語が、値が当たらないケースを真にする: アームの頭の let … else が、分類の誤りを返すことを見る。

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use hozo_runtime::Error;
use rustbase_fixture::app::{
    AddressCases, BackupState, Bad, Chain, ContactCases, CoverCases, DeepCases, DeskCases, DraftKindState, DraftState, Email,
    Gone, HotCases, Impl,
    Item, KindCases, Leaves, Link, LinkKindCases, LogState, ManyCases, MaybeManyCases, MemoKindState, MemoState, Only,
    OptsCases, Page, PairState, ReplyCases, SessionState, SoleCases, StaffCases, StockCases, TailCases, Title,
    TokenState, Twin, TwinsCases, Work, Wrap,
};
use rustbase_fixture::kinds::{Parcel, SizeCases};

struct Memory {
    lines: RefCell<Vec<String>>,
    token: RefCell<Option<Email>>,
    backup: RefCell<Option<Email>>,
    memo: RefCell<String>,
    draft: RefCell<Option<String>>,
    draft_reads: Cell<i64>,
    draft_clears: Cell<i64>,
    token_reads: Cell<i64>,
    backup_reads: Cell<i64>,
    memo_reads: Cell<i64>,
    predicate_calls: Cell<i64>,
    liar: Cell<bool>,
}

impl Memory {
    fn called(&self) {
        self.predicate_calls.set(self.predicate_calls.get() + 1);
    }
}

impl LogState for Memory {
    fn is_empty(&self) -> Result<bool, Error> {
        Ok(self.lines.borrow().is_empty())
    }

    fn get(&self) -> Result<Vec<String>, Error> {
        Ok(self.lines.borrow().clone())
    }

    fn say(&self, text: &String) -> Result<(), Error> {
        self.lines.borrow_mut().push(text.clone());
        Ok(())
    }

    fn mark(&self, flag: &bool) -> Result<(), Error> {
        self.lines.borrow_mut().push(format!("mark {}", flag));
        Ok(())
    }

    fn note(&self, text: &String, email: &Option<Email>) -> Result<(), Error> {
        self.lines.borrow_mut().push(format!("note {} {:?}", text, email.as_ref().map(|e| e.0.clone())));
        Ok(())
    }
}

impl TokenState for Memory {
    fn is_empty(&self) -> Result<bool, Error> {
        Ok(self.token.borrow().is_none())
    }

    fn get(&self) -> Result<Option<Email>, Error> {
        self.token_reads.set(self.token_reads.get() + 1);
        Ok(self.token.borrow().clone())
    }

    fn keep(&self, email: &Email) -> Result<(), Error> {
        self.lines.borrow_mut().push(format!("keep {}", email.0));
        Ok(())
    }

    fn keep_both(&self, a: &Email, b: &Email) -> Result<(), Error> {
        self.lines.borrow_mut().push(format!("keep_both {} {}", a.0, b.0));
        Ok(())
    }
}

impl BackupState for Memory {
    fn is_empty(&self) -> Result<bool, Error> {
        Ok(self.backup.borrow().is_none())
    }

    fn get(&self) -> Result<Option<Email>, Error> {
        self.backup_reads.set(self.backup_reads.get() + 1);
        Ok(self.backup.borrow().clone())
    }
}

impl MemoState for Memory {
    fn get(&self) -> Result<String, Error> {
        self.memo_reads.set(self.memo_reads.get() + 1);
        Ok(self.memo.borrow().clone())
    }
}

// 状態の分類 app.Pair の述語: token と backup が、どちらもあれば Both、backup だけなら Spare、backup がなければ Neither。
// liar なら、いつも Both
impl PairState for Memory {
    fn both(&self) -> Result<bool, Error> {
        self.called();
        Ok(self.liar.get() || (self.token.borrow().is_some() && self.backup.borrow().is_some()))
    }

    fn spare(&self) -> Result<bool, Error> {
        self.called();
        Ok(!self.liar.get() && self.token.borrow().is_none() && self.backup.borrow().is_some())
    }

    fn neither(&self) -> Result<bool, Error> {
        self.called();
        Ok(!self.liar.get() && self.backup.borrow().is_none())
    }
}

// 状態の分類 app.MemoKind の述語: memo が "@" を含めば Mailable、ほかは Plain
// app.draft: 読んだ回数を数える。clear_draft は、値を消し、呼ばれた回数を数える
impl DraftState for Memory {
    fn is_empty(&self) -> Result<bool, Error> {
        Ok(self.draft.borrow().is_none())
    }

    fn get(&self) -> Result<Option<String>, Error> {
        self.draft_reads.set(self.draft_reads.get() + 1);
        Ok(self.draft.borrow().clone())
    }

    fn clear_draft(&self) -> Result<(), Error> {
        self.draft_clears.set(self.draft_clears.get() + 1);
        *self.draft.borrow_mut() = None;
        Ok(())
    }
}

// app.DraftKind: 値が "@" を含めば Sendable。liar なら、値がなくても Sendable
impl DraftKindState for Memory {
    fn sendable(&self) -> Result<bool, Error> {
        Ok(self.liar.get() || self.draft.borrow().as_ref().is_some_and(|d| d.contains('@')))
    }

    fn blank(&self) -> Result<bool, Error> {
        Ok(!self.liar.get() && !self.draft.borrow().as_ref().is_some_and(|d| d.contains('@')))
    }
}

impl MemoKindState for Memory {
    fn mailable(&self) -> Result<bool, Error> {
        self.called();
        Ok(self.memo.borrow().contains('@'))
    }

    fn plain(&self) -> Result<bool, Error> {
        self.called();
        Ok(!self.memo.borrow().contains('@'))
    }
}

// 状態の分類 app.Session の述語: トークンが "a" で始まれば Active、ほかのトークンは Idle、なければ Out。
// liar なら、トークンがなくても Active
impl SessionState for Memory {
    fn active(&self) -> Result<bool, Error> {
        self.called();
        Ok(self.liar.get() || self.token.borrow().as_ref().is_some_and(|e| e.0.starts_with('a')))
    }

    fn idle(&self) -> Result<bool, Error> {
        self.called();
        Ok(self.token.borrow().as_ref().is_some_and(|e| !e.0.starts_with('a')))
    }

    fn out(&self) -> Result<bool, Error> {
        self.called();
        Ok(!self.liar.get() && self.token.borrow().is_none())
    }
}

impl Leaves for Memory {
    // 名前が "nobody" なら、いない。ほかは、名前の頭に "found " を付けた Item
    fn find_item(&self, name: &String) -> Result<Option<Item>, Error> {
        if name == "nobody" {
            return Ok(None);
        }
        Ok(Some(item(&format!("found {}", name))))
    }

    // 値があれば "seat <値>"、なければ "no seat"
    fn send(&self, addr: &Email) -> Result<String, Error> {
        Ok(format!("sent {}", addr.0))
    }

    fn seat(&self, work: &Option<Work>) -> Result<String, Error> {
        Ok(match work {
            Some(w) => format!("seat {}", w.0 .0),
            None => "no seat".to_string(),
        })
    }
}

// kinds.Size: price が 100 以上なら Big、10 以上 100 未満と 999 なら Small、0 以上 10 未満なら Tiny。
// 999 は Big と Small の両方、負の数は、どれでもない
impl SizeCases for Memory {
    fn big(&self, v: &Parcel) -> Result<bool, Error> {
        self.called();
        Ok(v.price >= 100)
    }

    fn small(&self, v: &Parcel) -> Result<bool, Error> {
        self.called();
        Ok((10..100).contains(&v.price) || v.price == 999)
    }

    fn tiny(&self, v: &Parcel) -> Result<bool, Error> {
        self.called();
        Ok((0..10).contains(&v.price))
    }
}

// app.Address: "@" を含めば Valid。"boom" なら、述語が失敗する
impl AddressCases for Memory {
    fn valid(&self, v: &String) -> Result<bool, Error> {
        self.called();
        if v == "boom" {
            return Err(Error::other(std::fmt::Error));
        }
        Ok(v.contains('@'))
    }

    fn invalid(&self, v: &String) -> Result<bool, Error> {
        self.called();
        Ok(!v.contains('@'))
    }
}

// app.Desk: "@work" で終われば Staff、ほかは Guest
impl DeskCases for Memory {
    fn staff(&self, v: &String) -> Result<bool, Error> {
        self.called();
        Ok(v.ends_with("@work"))
    }

    fn guest(&self, v: &String) -> Result<bool, Error> {
        self.called();
        Ok(!v.ends_with("@work"))
    }
}

// app.Reply: ない値と、"@" を含む文字列は Known、ほかは Odd
impl ReplyCases for Memory {
    fn known(&self, v: &Option<String>) -> Result<bool, Error> {
        self.called();
        Ok(v.as_ref().is_none_or(|s| s.contains('@')))
    }

    fn odd(&self, v: &Option<String>) -> Result<bool, Error> {
        self.called();
        Ok(v.as_ref().is_some_and(|s| !s.contains('@')))
    }
}

fn all_mail(v: &[String]) -> bool {
    v.iter().all(|s| s.contains('@'))
}

// app.Many: どの要素も "@" を含めば AllMail
impl ManyCases for Memory {
    fn all_mail(&self, v: &Vec<String>) -> Result<bool, Error> {
        Ok(all_mail(v))
    }

    fn mixed(&self, v: &Vec<String>) -> Result<bool, Error> {
        Ok(!all_mail(v))
    }
}

// app.MaybeMany: ないか、要素が一つで "@" を含めば Mails、ほかの、どの要素も "@" を含む並びは Listed
impl MaybeManyCases for Memory {
    fn mails(&self, v: &Option<Vec<String>>) -> Result<bool, Error> {
        Ok(v.as_ref().is_none_or(|v| v.len() == 1 && all_mail(v)))
    }

    fn listed(&self, v: &Option<Vec<String>>) -> Result<bool, Error> {
        Ok(v.as_ref().is_some_and(|v| v.len() != 1 && all_mail(v)))
    }

    fn nope(&self, v: &Option<Vec<String>>) -> Result<bool, Error> {
        Ok(v.as_ref().is_some_and(|v| !all_mail(v)))
    }
}

// app.Deep: どの並びの、どの要素も "@" を含めば AllDeep
impl DeepCases for Memory {
    fn all_deep(&self, v: &Vec<Vec<String>>) -> Result<bool, Error> {
        Ok(v.iter().all(|row| all_mail(row)))
    }

    fn shallow(&self, v: &Vec<Vec<String>>) -> Result<bool, Error> {
        Ok(!v.iter().all(|row| all_mail(row)))
    }
}

// app.Opts: 値のある要素が、どれも "@" を含めば AllOpt
impl OptsCases for Memory {
    fn all_opt(&self, v: &Vec<Option<String>>) -> Result<bool, Error> {
        Ok(v.iter().flatten().all(|s| s.contains('@')))
    }

    fn rest(&self, v: &Vec<Option<String>>) -> Result<bool, Error> {
        Ok(!v.iter().flatten().all(|s| s.contains('@')))
    }
}

// app.Staff: ない値と、"@work" で終わる文字列は Member、ほかは Outsider
impl StaffCases for Memory {
    fn member(&self, v: &Option<String>) -> Result<bool, Error> {
        self.called();
        Ok(v.as_ref().is_none_or(|s| s.ends_with("@work")))
    }

    fn outsider(&self, v: &Option<String>) -> Result<bool, Error> {
        self.called();
        Ok(v.as_ref().is_some_and(|s| !s.ends_with("@work")))
    }
}

// app.Contact: "@" を含めば Mail、含まない文字列は Text、なければ Silent。liar なら、ない値も Mail
impl ContactCases for Memory {
    fn mail(&self, v: &Option<String>) -> Result<bool, Error> {
        self.called();
        Ok(match v {
            Some(s) => s.contains('@'),
            None => self.liar.get(),
        })
    }

    fn text(&self, v: &Option<String>) -> Result<bool, Error> {
        self.called();
        Ok(v.as_ref().is_some_and(|s| !s.contains('@')))
    }

    fn silent(&self, v: &Option<String>) -> Result<bool, Error> {
        self.called();
        Ok(v.is_none() && !self.liar.get())
    }
}

// app.Stock: 名前が "found sold" なら SoldOut、ほかの Item は InStock、なければ Unknown
impl StockCases for Memory {
    fn in_stock(&self, v: &Option<Item>) -> Result<bool, Error> {
        self.called();
        Ok(v.as_ref().is_some_and(|i| i.name != "found sold" && i.name != "sold"))
    }

    fn sold_out(&self, v: &Option<Item>) -> Result<bool, Error> {
        self.called();
        Ok(v.as_ref().is_some_and(|i| i.name == "found sold" || i.name == "sold"))
    }

    fn unknown(&self, v: &Option<Item>) -> Result<bool, Error> {
        self.called();
        Ok(v.is_none())
    }
}

fn title_of(v: &Page) -> Option<&Title> {
    match v {
        Page::Ready(t) | Page::Draft(t) => Some(t),
        Page::Code(_) => None,
    }
}

// app.Kind: 題が 5 文字未満なら Short、5 文字以上なら Long、題を持たなければ Other
impl KindCases for Memory {
    fn short(&self, v: &Page) -> Result<bool, Error> {
        self.called();
        Ok(title_of(v).is_some_and(|t| t.title.len() < 5))
    }

    fn long(&self, v: &Page) -> Result<bool, Error> {
        self.called();
        Ok(title_of(v).is_some_and(|t| t.title.len() >= 5))
    }

    fn other(&self, v: &Page) -> Result<bool, Error> {
        self.called();
        Ok(title_of(v).is_none())
    }
}

// app.Sole: 題が "poor" なら Poor、ほかは Good
impl SoleCases for Memory {
    fn good(&self, v: &Only) -> Result<bool, Error> {
        self.called();
        let Only::One(t) = v;
        Ok(t.title != "poor")
    }

    fn poor(&self, v: &Only) -> Result<bool, Error> {
        self.called();
        let Only::One(t) = v;
        Ok(t.title == "poor")
    }
}

// app.Twins: 題が "second" なら Second、ほかは First
impl TwinsCases for Memory {
    fn first(&self, v: &Twin) -> Result<bool, Error> {
        self.called();
        let (Twin::Left(t) | Twin::Right(t)) = v;
        Ok(t.title != "second")
    }

    fn second(&self, v: &Twin) -> Result<bool, Error> {
        self.called();
        let (Twin::Left(t) | Twin::Right(t)) = v;
        Ok(t.title == "second")
    }
}

// app.Cover: 題を持つページなら Titled、ほかは Bare。liar なら、題を持たない値も Titled
impl CoverCases for Memory {
    fn titled(&self, v: &Option<Page>) -> Result<bool, Error> {
        self.called();
        Ok(self.liar.get() || v.as_ref().and_then(title_of).is_some())
    }

    fn bare(&self, v: &Option<Page>) -> Result<bool, Error> {
        self.called();
        Ok(!self.liar.get() && v.as_ref().and_then(title_of).is_none())
    }
}

// app.Tail: End のヴァリアントなら Ending、ほかは Open。liar なら、どの値も Ending
impl TailCases for Memory {
    fn ending(&self, v: &Option<Chain>) -> Result<bool, Error> {
        self.called();
        Ok(self.liar.get() || matches!(v, Some(Chain::End(_))))
    }

    fn open(&self, v: &Option<Chain>) -> Result<bool, Error> {
        self.called();
        Ok(!self.liar.get() && !matches!(v, Some(Chain::End(_))))
    }
}

// app.Hot: Yes は、いつも真（真でない値では、判定の関数が、述語を呼ばない）。真でなければ Unsure
impl HotCases for Memory {
    fn yes(&self, _v: &Option<bool>) -> Result<bool, Error> {
        self.called();
        Ok(true)
    }

    fn unsure(&self, v: &Option<bool>) -> Result<bool, Error> {
        self.called();
        Ok(*v != Some(true))
    }
}

// app.LinkKind: あれば Named、なければ Blank
impl LinkKindCases for Memory {
    fn named(&self, _v: &Option<Link>) -> Result<bool, Error> {
        self.called();
        Ok(true)
    }

    fn blank(&self, v: &Option<Link>) -> Result<bool, Error> {
        self.called();
        Ok(v.is_none())
    }
}

fn build() -> (Rc<Memory>, Impl) {
    let memory = Rc::new(Memory {
        lines: RefCell::new(Vec::new()),
        token: RefCell::new(None),
        backup: RefCell::new(None),
        memo: RefCell::new("plain".to_string()),
        draft: RefCell::new(None),
        draft_reads: Cell::new(0),
        draft_clears: Cell::new(0),
        token_reads: Cell::new(0),
        backup_reads: Cell::new(0),
        memo_reads: Cell::new(0),
        predicate_calls: Cell::new(0),
        liar: Cell::new(false),
    });
    // 引数の並び: leaves、状態の単位（宣言順: log、token、backup、memo、Session、Pair、MemoKind）、分類の述語（FQN の辞書順:
    // app.Address、app.Contact、app.Cover、app.Desk、app.Hot、app.Kind、app.LinkKind、app.Reply、app.Sole、app.Staff、app.Stock、
    // app.Tail、app.Twins、
    // kinds.Size）
    let app = Impl::new(
        memory.clone(),
        memory.clone(),
        memory.clone(),
        memory.clone(),
        memory.clone(),
        memory.clone(),
        memory.clone(),
        memory.clone(),
        memory.clone(),
        memory.clone(),
        memory.clone(),
        memory.clone(),
        memory.clone(),
        memory.clone(),
        memory.clone(),
        memory.clone(),
        memory.clone(),
        memory.clone(),
        memory.clone(),
        memory.clone(),
        memory.clone(),
        memory.clone(),
        memory.clone(),
        memory.clone(),
        memory.clone(),
        memory.clone(),
        memory.clone(),
        memory.clone(),
    );
    (memory, app)
}

fn item(name: &str) -> Item {
    Item { name: name.to_string(), next: None }
}

fn title(s: &str) -> Title {
    Title { title: s.to_string() }
}

fn parcel(name: &str, price: i64) -> Parcel {
    Parcel { name: name.to_string(), price }
}

fn lines(memory: &Memory) -> Vec<String> {
    memory.lines.borrow().clone()
}

fn strings(xs: &[&str]) -> Vec<String> {
    xs.iter().map(|s| s.to_string()).collect()
}

// e が、分類 classify の誤りで、当たったケースが hits であること
fn assert_classification(e: &Error, classify: &str, hits: &[&str]) {
    let c = e.classification().expect("ClassificationError のはず");
    assert_eq!(c.classify, classify);
    assert_eq!(c.hits, hits);
    assert_eq!(e.fqn(), None);
}

#[test]
fn value_classify_of_another_namespace_picks_the_arm_of_the_case() {
    let (memory, app) = build();
    assert_eq!(app.size_label(&parcel("crate", 100)).unwrap(), "crate");
    assert_eq!(app.size_label(&parcel("crate", 10)).unwrap(), "small");
    assert_eq!(app.size_label(&parcel("crate", 9)).unwrap(), "tiny");
    // 判定の関数は、一度の match で、すべての述語を、一度ずつ呼ぶ
    assert_eq!(memory.predicate_calls.get(), 9);
}

#[test]
fn no_predicate_true_is_a_classification_error_with_no_hits() {
    let (_, app) = build();
    assert_classification(&app.size_label(&parcel("crate", -1)).unwrap_err(), "kinds.Size", &[]);
}

#[test]
fn two_predicates_true_is_a_classification_error_naming_both() {
    let (_, app) = build();
    assert_classification(&app.size_label(&parcel("crate", 999)).unwrap_err(), "kinds.Size", &["Big", "Small"]);
}

#[test]
fn a_failing_predicate_fails_the_wiring_with_that_failure() {
    let (memory, app) = build();
    let e = app.mail(&"boom".to_string(), &None).unwrap_err();
    assert!(e.classification().is_none());
    assert_eq!(e.fqn(), None);
    assert!(lines(&memory).is_empty());
}

#[test]
fn else_arm_takes_the_remaining_cases() {
    let (memory, app) = build();
    // Big: 文の match の呼び出しのアーム。二つ目の match は else（Big、Small）
    assert_eq!(app.size_note(&parcel("crate", 100)).unwrap(), "normal");
    assert_eq!(lines(&memory), strings(&["crate"]));
    // Small: 文の match の else のアーム（none）。二つ目の match も else
    assert_eq!(app.size_note(&parcel("bag", 10)).unwrap(), "normal");
    assert_eq!(lines(&memory), strings(&["crate"]));
    // Tiny: 文の match の else のアーム。二つ目の match は、名前で書いたアーム
    assert_eq!(app.size_note(&parcel("pin", 1)).unwrap(), "tiny");
    assert_eq!(lines(&memory), strings(&["crate"]));
}

#[test]
fn narrowing_to_a_scalar_wraps_the_value() {
    let (memory, app) = build();
    app.mail(&"a@example.com".to_string(), &None).unwrap();
    assert_eq!(lines(&memory), strings(&["keep a@example.com"]));
    app.mail(&"nowhere".to_string(), &None).unwrap();
    assert_eq!(lines(&memory), strings(&["keep a@example.com", "invalid"]));
}

#[test]
fn narrowing_to_an_optional_scalar_keeps_the_absent_value() {
    let (memory, app) = build();
    // 値のある対象: Email? と Work? の値になる
    assert_eq!(app.answer(&Some("a@work".to_string())).unwrap(), "seat a@work");
    assert_eq!(lines(&memory), strings(&["note known Some(\"a@work\")"]));
    // 値のない対象: ないまま
    assert_eq!(app.answer(&None).unwrap(), "no seat");
    assert_eq!(lines(&memory), strings(&["note known Some(\"a@work\")", "note known None"]));
    // ほかのケース
    assert_eq!(app.answer(&Some("plain".to_string())).unwrap(), "outside");
    assert_eq!(lines(&memory), strings(&["note known Some(\"a@work\")", "note known None", "odd"]));
}

#[test]
fn narrowing_to_a_scalar_of_a_scalar_wraps_from_the_inside() {
    let (_, app) = build();
    assert_eq!(app.desk(&"a@work".to_string()).unwrap(), Some(Work(Email("a@work".to_string()))));
    assert_eq!(app.desk(&"a@home".to_string()).unwrap(), None);
}

#[test]
fn narrowing_an_optional_takes_the_value_out() {
    let (memory, app) = build();
    // Mail: 取り出した値を、scalar で包む
    app.mail(&"x".to_string(), &Some("b@example.com".to_string())).unwrap();
    assert_eq!(lines(&memory), strings(&["invalid", "keep b@example.com"]));
    // Text: 取り出すだけ
    app.mail(&"x".to_string(), &Some("hello".to_string())).unwrap();
    assert_eq!(lines(&memory), strings(&["invalid", "keep b@example.com", "invalid", "hello"]));
    // Silent: 何もしない
    app.mail(&"x".to_string(), &None).unwrap();
    assert_eq!(lines(&memory).len(), 5);
}

#[test]
fn let_else_returns_a_classification_error_when_the_value_does_not_fit_the_case() {
    let (memory, app) = build();
    // 述語が、ない値を Mail と言う: 判定の関数は Mail を返し、アームの頭の let … else が、分類の誤りを返す
    memory.liar.set(true);
    let e = app.mail(&"x".to_string(), &None).unwrap_err();
    assert_classification(&e, "app.Contact", &[]);
    // 一つ目の match（Address）は、走り終えている
    assert_eq!(lines(&memory), strings(&["invalid"]));
}

#[test]
fn op_classify_binds_only_in_the_arm_that_uses_the_subject() {
    let (_, app) = build();
    // InStock: let … else で取り出した Item のフィールド
    assert_eq!(app.price(&"pen".to_string()).unwrap(), "found pen");
    // SoldOut: throw
    let e = app.price(&"sold".to_string()).unwrap_err();
    assert_eq!(e.downcast_ref::<Bad>(), Some(&Bad {}));
    // Unknown: 「返らない」呼び出し
    let e = app.price(&"nobody".to_string()).unwrap_err();
    assert_eq!(e.downcast_ref::<Gone>(), Some(&Gone {}));
}

#[test]
fn boxed_optional_field_is_copied_for_the_predicates_and_bound_in_place() {
    let (_, app) = build();
    let mut first = item("first");
    assert_eq!(app.next_stock(&first).unwrap(), "none");
    first.next = Some(Box::new(item("second")));
    assert_eq!(app.next_stock(&first).unwrap(), "second");
    first.next = Some(Box::new(item("sold")));
    assert_eq!(app.next_stock(&first).unwrap(), "none");
}

#[test]
fn literal_and_record_subjects_are_classified() {
    let (memory, app) = build();
    // "x@example.com" は Valid。{ name: "box", price: 3 } は Tiny で、throw
    let e = app.literal_subjects().unwrap_err();
    assert_eq!(e.downcast_ref::<Bad>(), Some(&Bad {}));
    assert_eq!(lines(&memory), strings(&["ok"]));
}

#[test]
fn union_narrowed_to_a_type_two_variants_share() {
    let (_, app) = build();
    assert_eq!(app.kind(&Page::Ready(title("abc"))).unwrap(), "abc");
    assert_eq!(app.kind(&Page::Draft(title("xyz"))).unwrap(), "xyz");
    assert_eq!(app.kind(&Page::Draft(title("a long title"))).unwrap(), "long");
    assert_eq!(app.kind(&Page::Code(3)).unwrap(), "other");
}

#[test]
fn union_with_one_variant_is_bound_without_else() {
    let (_, app) = build();
    assert_eq!(app.sole(&Only::One(title("fine"))).unwrap(), "fine");
    assert_eq!(app.sole(&Only::One(title("poor"))).unwrap(), "poor");
}

#[test]
fn union_whose_variants_all_have_the_narrowed_type_is_bound_without_else() {
    let (_, app) = build();
    assert_eq!(app.twin(&Twin::Left(title("l"))).unwrap(), "l");
    assert_eq!(app.twin(&Twin::Right(title("r"))).unwrap(), "r");
    assert_eq!(app.twin(&Twin::Right(title("second"))).unwrap(), "second");
}

#[test]
fn state_classify_reads_the_state_only_in_the_arm_that_uses_it() {
    let (memory, app) = build();
    // Out: 状態を読まない
    assert_eq!(app.session().unwrap(), "out");
    assert_eq!(memory.token_reads.get(), 0);
    // Idle: 絞り込んだ状態を使わないアームは、読まない
    *memory.token.borrow_mut() = Some(Email("b@example.com".to_string()));
    assert_eq!(app.session().unwrap(), "idle");
    assert_eq!(memory.token_reads.get(), 0);
    // Active: アームの頭で、一度だけ読み、その値を、効果に渡す
    *memory.token.borrow_mut() = Some(Email("a@example.com".to_string()));
    assert_eq!(app.session().unwrap(), "active");
    assert_eq!(memory.token_reads.get(), 1);
    assert_eq!(lines(&memory), strings(&["keep a@example.com"]));
    // 一度の match で、単位の述語を、一度ずつ呼ぶ
    assert_eq!(memory.predicate_calls.get(), 9);
}

#[test]
fn state_classify_let_else_returns_a_classification_error() {
    let (memory, app) = build();
    // トークンがないのに、述語が Active と言う
    memory.liar.set(true);
    assert_classification(&app.session().unwrap_err(), "app.Session", &[]);
    assert_eq!(memory.token_reads.get(), 1);
    assert!(lines(&memory).is_empty());
}

#[test]
fn optional_union_is_bound_through_some_and_the_variant() {
    let (memory, app) = build();
    assert_eq!(app.cover(&Some(Page::Ready(title("r")))).unwrap(), "r");
    assert_eq!(app.cover(&Some(Page::Draft(title("d")))).unwrap(), "d");
    assert_eq!(app.cover(&Some(Page::Code(1))).unwrap(), "bare");
    assert_eq!(app.cover(&None).unwrap(), "bare");
    // 述語が、題を持たない値を Titled と言う: let … else が、分類の誤りを返す（ない値と、別のヴァリアント）
    memory.liar.set(true);
    assert_classification(&app.cover(&None).unwrap_err(), "app.Cover", &[]);
    assert_classification(&app.cover(&Some(Page::Code(1))).unwrap_err(), "app.Cover", &[]);
}

#[test]
fn subject_narrowed_to_a_literal_type_is_that_literal() {
    let (memory, app) = build();
    app.hot(&Some(true)).unwrap();
    assert_eq!(lines(&memory), strings(&["mark true"]));
    app.hot(&Some(false)).unwrap();
    app.hot(&None).unwrap();
    assert_eq!(lines(&memory), strings(&["mark true"]));
}

#[test]
fn arm_binds_the_subject_then_reads_its_own_state() {
    let (memory, app) = build();
    *memory.token.borrow_mut() = Some(Email("t@example.com".to_string()));
    // Text: 取り出した値と、アームの中で読んだ状態を、効果に渡す
    app.pick(&Some("hello".to_string())).unwrap();
    assert_eq!(lines(&memory), strings(&["note hello Some(\"t@example.com\")"]));
    assert_eq!(memory.token_reads.get(), 1);
    // else（Mail、Silent）: 状態を読まない
    app.pick(&Some("m@example.com".to_string())).unwrap();
    app.pick(&None).unwrap();
    assert_eq!(memory.token_reads.get(), 1);
    assert_eq!(lines(&memory).len(), 1);
}

#[test]
fn subject_already_narrowed_by_the_outer_arm_is_not_bound_again() {
    let (_, app) = build();
    assert_eq!(app.known(&"pen".to_string()).unwrap(), "found pen");
    assert_eq!(app.known(&"sold".to_string()).unwrap(), "sold");
    assert_eq!(app.known(&"nobody".to_string()).unwrap(), "none");
}

#[test]
fn subject_bound_to_a_box_is_classified_and_bound_through_the_box() {
    let (_, app) = build();
    assert_eq!(app.link(&Chain::End(title("t"))).unwrap(), "end");
    let named = Link { label: "l".to_string(), rest: None };
    assert_eq!(app.link(&Chain::More(Box::new(Some(named)))).unwrap(), "l");
    assert_eq!(app.link(&Chain::More(Box::new(None))).unwrap(), "blank");
}

fn email(s: &str) -> Option<Email> {
    Some(Email(s.to_string()))
}

fn link(label: &str, rest: Option<Chain>) -> Link {
    Link { label: label.to_string(), rest: rest.map(Box::new) }
}

#[test]
fn boxed_optional_union_is_bound_through_as_deref() {
    let (memory, app) = build();
    assert_eq!(app.tail(&link("l", None)).unwrap(), "open");
    assert_eq!(app.tail(&link("l", Some(Chain::End(title("t"))))).unwrap(), "t");
    assert_eq!(app.tail(&link("l", Some(Chain::More(Box::new(None))))).unwrap(), "open");
    // 述語が、End でない値を Ending と言う: let … else が、分類の誤りを返す（ない値と、別のヴァリアント）
    memory.liar.set(true);
    assert_classification(&app.tail(&link("l", None)).unwrap_err(), "app.Tail", &[]);
    assert_classification(&app.tail(&link("l", Some(Chain::More(Box::new(None))))).unwrap_err(), "app.Tail", &[]);
}

#[test]
fn boxed_optional_union_behind_an_optional_path_is_bound_from_the_received_value() {
    let (memory, app) = build();
    assert_eq!(app.deep_tail(&Wrap { link: None }).unwrap(), "open");
    assert_eq!(app.deep_tail(&Wrap { link: Some(link("l", None)) }).unwrap(), "open");
    assert_eq!(app.deep_tail(&Wrap { link: Some(link("l", Some(Chain::End(title("t"))))) }).unwrap(), "t");
    memory.liar.set(true);
    assert_classification(&app.deep_tail(&Wrap { link: None }).unwrap_err(), "app.Tail", &[]);
}

#[test]
fn path_through_an_optional_is_classified_and_bound_from_one_value() {
    let (memory, app) = build();
    app.label(&Wrap { link: None }).unwrap();
    assert!(lines(&memory).is_empty());
    app.label(&Wrap { link: Some(link("hello", None)) }).unwrap();
    assert_eq!(lines(&memory), strings(&["hello"]));
    app.label(&Wrap { link: Some(link("m@example.com", None)) }).unwrap();
    assert_eq!(lines(&memory), strings(&["hello", "keep m@example.com"]));
    // 一度の match で、判定は、一度: 述語は、三度の match で、八度（ない値では、Text の述語を、呼ばない）
    assert_eq!(memory.predicate_calls.get(), 8);
    memory.liar.set(true);
    assert_classification(&app.label(&Wrap { link: None }).unwrap_err(), "app.Contact", &[]);
}

#[test]
fn state_classify_of_two_states_reads_each_state_the_arm_uses() {
    let (memory, app) = build();
    // Neither: どの状態も、読まない
    assert_eq!(app.pair().unwrap(), "neither");
    assert_eq!((memory.token_reads.get(), memory.backup_reads.get()), (0, 0));
    // Spare: backup だけを読む
    *memory.backup.borrow_mut() = email("b@example.com");
    assert_eq!(app.pair().unwrap(), "spare");
    assert_eq!((memory.token_reads.get(), memory.backup_reads.get()), (0, 1));
    assert_eq!(lines(&memory), strings(&["keep b@example.com"]));
    // Both: 二つとも読み、効果には、引数の順（backup、token）で渡す
    *memory.token.borrow_mut() = email("t@example.com");
    assert_eq!(app.pair().unwrap(), "both");
    assert_eq!((memory.token_reads.get(), memory.backup_reads.get()), (1, 2));
    assert_eq!(lines(&memory), strings(&["keep b@example.com", "keep_both b@example.com t@example.com"]));
}

#[test]
fn state_classify_of_two_states_checks_the_first_state_before_reading_the_second() {
    let (memory, app) = build();
    memory.liar.set(true);
    // token がない: 一つ目の let … else が、分類の誤りを返し、backup は、読まない
    assert_classification(&app.pair().unwrap_err(), "app.Pair", &[]);
    assert_eq!((memory.token_reads.get(), memory.backup_reads.get()), (1, 0));
    // token だけがある: 二つ目の let … else が、分類の誤りを返す
    *memory.token.borrow_mut() = email("t@example.com");
    assert_classification(&app.pair().unwrap_err(), "app.Pair", &[]);
    assert_eq!((memory.token_reads.get(), memory.backup_reads.get()), (2, 1));
    assert!(lines(&memory).is_empty());
}

#[test]
fn val_in_an_arm_does_not_hide_the_state_the_arm_read() {
    let (memory, app) = build();
    assert_eq!(app.memo_kind().unwrap(), "plain");
    assert_eq!(memory.memo_reads.get(), 0);
    // Mailable: 効果には、読んだ状態の値が渡り、アームの val の値（"shadow"）は、返す値にだけ出る
    *memory.memo.borrow_mut() = "m@example.com".to_string();
    assert_eq!(app.memo_kind().unwrap(), "shadow");
    assert_eq!(lines(&memory), strings(&["keep m@example.com"]));
    assert_eq!(memory.memo_reads.get(), 1);
}

#[test]
fn narrowed_arms_and_literal_arms_share_the_type_without_the_narrowing() {
    let (memory, app) = build();
    let plain = Some("plain".to_string());
    let mail = Some("a@example.com".to_string());
    // return の形: Text は、絞り込んだ値。ほかは、リテラル
    assert_eq!(app.text_of(&plain).unwrap(), "plain");
    assert_eq!(app.text_of(&mail).unwrap(), "mail");
    assert_eq!(app.text_of(&None).unwrap(), "silent");
    // val に受ける形（else のアームが、リテラル）
    assert_eq!(lines(&memory), strings(&["plain", "other", "other"]));
    // none のアームつき: 値は Some(…)、none は None
    assert_eq!(app.text_or_none(&plain).unwrap(), Some("plain".to_string()));
    assert_eq!(app.text_or_none(&mail).unwrap(), Some("mail".to_string()));
    assert_eq!(app.text_or_none(&None).unwrap(), None);
    assert_eq!(app.held_text(&plain).unwrap(), Some("plain".to_string()));
    assert_eq!(app.held_text(&mail).unwrap(), Some("mail".to_string()));
    assert_eq!(app.held_text(&None).unwrap(), None);
}

#[test]
fn coalesce_reads_the_narrowed_subject() {
    let (memory, app) = build();
    let spare = Email("spare@work".to_string());
    // Known と Member で、値がある: 左の値（Email、Work? に変えた addr）
    assert_eq!(app.or_else(&Some("a@work".to_string()), &spare).unwrap(), "seat a@work");
    assert_eq!(lines(&memory), strings(&["keep a@work"]));
    // 値がない: 右の値（spare と、none）
    assert_eq!(app.or_else(&None, &spare).unwrap(), "no seat");
    assert_eq!(lines(&memory), strings(&["keep a@work", "keep spare@work"]));
    // Odd: 対象は、もとの型のまま
    assert_eq!(app.or_else(&Some("plain".to_string()), &spare).unwrap(), "outside");
    assert_eq!(lines(&memory), strings(&["keep a@work", "keep spare@work", "plain"]));
}

#[test]
fn coalesce_reads_through_the_box_of_a_bound_name() {
    let (_, app) = build();
    let spare = Link { label: "s".to_string(), rest: None };
    assert_eq!(app.link_or(&Chain::End(title("t")), &spare).unwrap(), "end");
    let named = Link { label: "l".to_string(), rest: None };
    assert_eq!(app.link_or(&Chain::More(Box::new(Some(named))), &spare).unwrap(), "l");
    assert_eq!(app.link_or(&Chain::More(Box::new(None)), &spare).unwrap(), "s");
}

fn mail(s: &str) -> Email {
    Email(s.to_string())
}

#[test]
fn narrowing_an_array_to_an_array_of_scalars_wraps_every_element() {
    let (_, app) = build();
    let a = "a@work".to_string();
    let b = "b@work".to_string();
    assert_eq!(app.mails(&vec![a.clone(), b.clone()]).unwrap(), vec![mail("a@work"), mail("b@work")]);
    assert_eq!(app.mails(&Vec::new()).unwrap(), Vec::new());
    assert_eq!(app.mails(&vec!["plain".to_string()]).unwrap_err().downcast_ref::<Bad>(), Some(&Bad {}));
    // 省略可能な並び: 省略可能を外さないケース（Mails）と、外すケース（Listed）
    assert_eq!(app.maybe_mails(&None).unwrap(), None);
    assert_eq!(app.maybe_mails(&Some(vec![a.clone()])).unwrap(), Some(vec![mail("a@work")]));
    assert_eq!(app.maybe_mails(&Some(vec![a.clone(), b.clone()])).unwrap(), Some(vec![mail("a@work"), mail("b@work")]));
    // 入れ子の並び。scalar を元にする scalar は、内から包む
    assert_eq!(
        app.deep(&vec![vec![a.clone()], Vec::new()]).unwrap(),
        vec![vec![Work(mail("a@work"))], Vec::new()]
    );
    // 要素が省略可能な並び: ない要素は、ないまま
    assert_eq!(app.opts(&vec![Some(a.clone()), None]).unwrap(), vec![Some(mail("a@work")), None]);
}

// アームの中の、絞り込んだ状態の値は、アームの頭で一度読んだ値: アームの中の効果が状態を消しても、後ろの文は、読み直さない
// （Go の基底の入力 matchswitch の、同じ仕様の sendDraft と、同じ結果。決定 GO_ADR88）
#[test]
fn a_narrowed_state_is_read_once_at_the_head_of_the_arm() {
    let (memory, app) = build();
    *memory.draft.borrow_mut() = Some("m@example.com".to_string());
    assert_eq!(app.send_draft().unwrap(), "sent m@example.com");
    assert_eq!(memory.draft_reads.get(), 1);
    assert_eq!(*memory.draft.borrow(), None);
    // 絞り込んだ状態を使わないアームは、状態を読まない
    assert_eq!(app.send_draft().unwrap(), "blank");
    assert_eq!(memory.draft_reads.get(), 1);
}

// 述語が、値のない状態を Sendable と言う: アームの頭の let … else が、分類の誤りを返し、絞り込んだ値を使う式の前に書いた
// 効果（clearDraft）は、動かない（約束 language.contracts.Base.PredicateMismatch。Go の基底の入力 matchswitch の、同じ仕様の
// sendDraft と、同じ所で止まる）
#[test]
fn let_else_stops_before_the_effects_of_the_arm() {
    let (memory, app) = build();
    memory.liar.set(true);
    assert_classification(&app.send_draft().unwrap_err(), "app.DraftKind", &[]);
    assert_eq!(memory.draft_reads.get(), 1);
    assert_eq!(memory.draft_clears.get(), 0);
}

// 食い違いが届くケース（Mail）のアームが、ほかの状態（token）も読む: 述語が、ない値を Mail と言うと、アームの頭の let … else が、
// 分類の誤りを返し、token は、読まれない（約束 language.contracts.Base.PredicateMismatch。決定 LANG_ADR156）
#[test]
fn let_else_stops_before_reading_the_other_states_of_the_arm() {
    let (memory, app) = build();
    // 当たる値: 取り出した値と、アームの中で読んだ状態を、効果に渡す
    app.pick_mail(&Some("m@example.com".to_string())).unwrap();
    assert_eq!(lines(&memory), strings(&["note m@example.com None"]));
    assert_eq!(memory.token_reads.get(), 1);
    // 述語が偽る: token を、読まない
    memory.liar.set(true);
    assert_classification(&app.pick_mail(&None).unwrap_err(), "app.Contact", &[]);
    assert_eq!(memory.token_reads.get(), 1);
    assert_eq!(lines(&memory).len(), 1);
}
