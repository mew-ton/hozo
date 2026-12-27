//! 入力 matches の出力を動かすテスト（plugins/rust/internal/rustbase の runFixtures が、生成したコードのクレートの tests/ に置く）。人が書く。
//! 走らせるのは、出力の Impl を、メモリの上の状態の単位と、葉（このファイルの Memory）で組み立てたもの。
//! 効果は、呼ばれたことを lines に残し、状態を読んだ回数を、状態ごとに数える: どのアームが走り、どこで状態を読んだかを、値で見分ける。

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use hozo_runtime::Error;
use rusttest_crate::app::{
    Bad, Chain, Email, Full, Impl, Item, Leaves, Link, LogState, Missing, Page, Pair, Problem, StageState, Title,
    TokenState,
};

struct Memory {
    lines: RefCell<Vec<String>>,
    stage: RefCell<Page>,
    token: RefCell<Option<Email>>,
    log_reads: Cell<i64>,
    stage_reads: Cell<i64>,
    token_reads: Cell<i64>,
}

impl LogState for Memory {
    fn is_empty(&self) -> Result<bool, Error> {
        Ok(self.lines.borrow().is_empty())
    }

    fn get(&self) -> Result<Vec<String>, Error> {
        self.log_reads.set(self.log_reads.get() + 1);
        Ok(self.lines.borrow().clone())
    }

    fn say(&self, text: &String) -> Result<(), Error> {
        self.lines.borrow_mut().push(text.clone());
        Ok(())
    }

    fn say_maybe(&self, text: &Option<String>) -> Result<(), Error> {
        self.lines.borrow_mut().push(format!("maybe {:?}", text));
        Ok(())
    }

    fn say_all(&self, texts: &Vec<String>) -> Result<(), Error> {
        self.lines.borrow_mut().push(format!("all {:?}", texts));
        Ok(())
    }
}

impl StageState for Memory {
    fn get(&self) -> Result<Page, Error> {
        self.stage_reads.set(self.stage_reads.get() + 1);
        Ok(self.stage.borrow().clone())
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
}

impl Leaves for Memory {
    // 名前が "nobody" なら、いない。ほかは、名前の頭に "found " を付けた Item
    fn find_item(&self, name: &String) -> Result<Option<Item>, Error> {
        if name == "nobody" {
            return Ok(None);
        }
        Ok(Some(item(&format!("found {}", name))))
    }
}

fn build() -> (Rc<Memory>, Impl) {
    let memory = Rc::new(Memory {
        lines: RefCell::new(Vec::new()),
        stage: RefCell::new(Page::Off),
        token: RefCell::new(None),
        log_reads: Cell::new(0),
        stage_reads: Cell::new(0),
        token_reads: Cell::new(0),
    });
    let app = Impl::new(memory.clone(), memory.clone(), memory.clone(), memory.clone());
    (memory, app)
}

fn item(name: &str) -> Item {
    Item { name: name.to_string(), hot: false, flag: None, next: None }
}

fn title(s: &str) -> Title {
    Title { title: s.to_string() }
}

fn lines(memory: &Memory) -> Vec<String> {
    memory.lines.borrow().clone()
}

fn strings(xs: &[&str]) -> Vec<String> {
    xs.iter().map(|s| s.to_string()).collect()
}

/// 分類の誤りで、分類が classify、当たったケースが、ないこと。
fn assert_classification(e: &Error, classify: &str) {
    let c = e.classification().expect("ClassificationError のはず");
    assert_eq!(c.classify, classify);
    assert!(c.hits.is_empty());
    assert_eq!(e.fqn(), None);
}

#[test]
fn nullable_some_arm_reads_the_bound_value_and_none_arm_throws() {
    let (_, app) = build();
    assert_eq!(app.name_of(&Some(item("a"))).unwrap(), Some("a".to_string()));
    let e = app.name_of(&None).unwrap_err();
    assert!(e.downcast_ref::<Missing>().is_some());
    assert_eq!(e.fqn(), Some("app.Missing"));
}

#[test]
fn nullable_on_a_boxed_optional_field() {
    let (_, app) = build();
    let mut a = item("a");
    assert_eq!(app.has_next(&a).unwrap(), None);
    a.next = Some(Box::new(item("b")));
    assert_eq!(app.has_next(&a).unwrap(), Some("next".to_string()));
}

#[test]
fn nested_nullable_reads_each_level_from_its_own_binding() {
    let (_, app) = build();
    let mut a = item("a");
    assert_eq!(app.next_name(&a).unwrap(), "a");
    let mut b = item("b");
    a.next = Some(Box::new(b.clone()));
    assert_eq!(app.next_name(&a).unwrap(), "b");
    b.next = Some(Box::new(item("c")));
    a.next = Some(Box::new(b));
    assert_eq!(app.next_name(&a).unwrap(), "c");
}

#[test]
fn list_statement_match_runs_the_arm_of_the_case() {
    let (memory, app) = build();
    app.count(&Vec::new()).unwrap();
    assert_eq!(lines(&memory), strings(&["any"]));
    memory.lines.borrow_mut().clear();
    app.count(&strings(&["x"])).unwrap();
    assert_eq!(lines(&memory), strings(&["some", "any"]));
}

#[test]
fn variant_arms_receive_each_variant() {
    let (_, app) = build();
    assert_eq!(app.describe(&Page::Ready(title("t"))).unwrap(), "t");
    assert_eq!(app.describe(&Page::Failed(Problem { reason: "r".to_string() })).unwrap(), "r");
    assert_eq!(app.describe(&Page::Code(4)).unwrap(), "code");
    assert_eq!(app.describe(&Page::Note(None)).unwrap(), "other");
    assert_eq!(app.describe(&Page::Off).unwrap(), "other");
}

#[test]
fn variant_else_arm_receives_every_other_case() {
    let (_, app) = build();
    assert_eq!(app.describe_else(&Page::Ready(title("t"))).unwrap(), "t");
    assert_eq!(app.describe_else(&Page::Failed(Problem { reason: "r".to_string() })).unwrap(), "other");
    assert_eq!(app.describe_else(&Page::Code(4)).unwrap(), "other");
    assert_eq!(app.describe_else(&Page::Note(Some("n".to_string()))).unwrap(), "other");
    assert_eq!(app.describe_else(&Page::Off).unwrap(), "other");
}

#[test]
fn variant_literal_arm_is_the_literal_and_uncovered_variants_are_classification_errors() {
    let (_, app) = build();
    assert_eq!(app.shown(&Page::Ready(title("t"))).unwrap(), "t");
    assert_eq!(app.shown(&Page::Off).unwrap(), "off");
    assert_classification(&app.shown(&Page::Failed(Problem { reason: "r".to_string() })).unwrap_err(), "app.Shown");
    assert_classification(&app.shown(&Page::Code(1)).unwrap_err(), "app.Shown");
    assert_classification(&app.shown(&Page::Note(None)).unwrap_err(), "app.Shown");
}

#[test]
fn variant_case_receives_both_arms_of_the_same_type() {
    let (_, app) = build();
    assert_eq!(app.side(&Pair::Left(title("l"))).unwrap(), Some("l".to_string()));
    assert_eq!(app.side(&Pair::Right(title("r"))).unwrap(), Some("r".to_string()));
    assert_eq!(app.side(&Pair::Num(1)).unwrap(), None);
}

#[test]
fn variant_else_case_with_one_remaining_arm_binds_its_value() {
    let (_, app) = build();
    assert_eq!(app.number(&Pair::Num(5)).unwrap(), Some(5));
    assert_eq!(app.number(&Pair::Left(title("l"))).unwrap(), None);
    assert_eq!(app.number(&Pair::Right(title("r"))).unwrap(), None);
}

#[test]
fn boxed_variant_binding_is_copied_passed_and_matched() {
    let (memory, app) = build();
    assert_eq!(app.chain(&Chain::End(title("t"))).unwrap(), Some("t".to_string()));
    assert_eq!(lines(&memory), Vec::<String>::new());
    let link = Link { label: "l".to_string(), rest: None };
    assert_eq!(app.chain(&Chain::More(Box::new(Some(link)))).unwrap(), Some("l".to_string()));
    assert_eq!(lines(&memory), strings(&["maybe Some(\"l\")"]));
    memory.lines.borrow_mut().clear();
    assert_eq!(app.chain(&Chain::More(Box::new(None))).unwrap(), None);
    assert_eq!(lines(&memory), strings(&["maybe None"]));
}

#[test]
fn boxed_optional_field_binding_is_matched_by_variant() {
    let (_, app) = build();
    let mut link = Link { label: "l".to_string(), rest: None };
    assert_eq!(app.rest(&link).unwrap(), None);
    link.rest = Some(Box::new(Chain::End(title("t"))));
    assert_eq!(app.rest(&link).unwrap(), Some("t".to_string()));
    link.rest = Some(Box::new(Chain::More(Box::new(None))));
    assert_eq!(app.rest(&link).unwrap(), None);
}

#[test]
fn presence_absent_case_receives_none() {
    let (_, app) = build();
    assert_eq!(app.present(&Some(item("a"))).unwrap(), "a");
    assert_eq!(app.present(&None).unwrap(), "none");
}

#[test]
fn presence_else_case_of_an_op_classification_receives_none() {
    let (_, app) = build();
    assert_eq!(app.found(&"x".to_string()).unwrap(), "found x");
    let e = app.found(&"nobody".to_string()).unwrap_err();
    assert_eq!(e.fqn(), Some("app.Missing"));
}

#[test]
fn presence_without_an_absent_case_is_a_classification_error_on_none() {
    let (_, app) = build();
    assert_eq!(app.sure(&Some(item("a"))).unwrap(), "a");
    assert_classification(&app.sure(&None).unwrap_err(), "app.MustHave");
}

#[test]
fn subject_of_another_rust_type_and_literal_subject_are_matched() {
    let (memory, app) = build();
    let mut a = item("a");
    assert_eq!(app.wrapped(&a).unwrap(), "on");
    assert_eq!(lines(&memory), strings(&["a", "last"]));
    memory.lines.borrow_mut().clear();
    a.next = Some(Box::new(item("b")));
    assert_eq!(app.wrapped(&a).unwrap(), "on");
    assert_eq!(lines(&memory), strings(&["a", "b"]));
}

#[test]
fn boolean_and_optional_boolean_literal_cases() {
    let (memory, app) = build();
    let mut a = item("a");
    assert_eq!(app.flags(&a).unwrap(), "unset");
    a.hot = true;
    a.flag = Some(false);
    assert_eq!(app.flags(&a).unwrap(), "unset");
    a.flag = Some(true);
    assert_eq!(app.flags(&a).unwrap(), "set");
    assert_eq!(lines(&memory), strings(&["cold", "hot", "hot"]));
}

#[test]
fn boolean_value_without_a_case_is_a_classification_error() {
    let (memory, app) = build();
    let mut a = item("a");
    assert_classification(&app.must(&a).unwrap_err(), "app.Must");
    app.must_not(&a).unwrap();
    assert_eq!(lines(&memory), strings(&["never"]));
    memory.lines.borrow_mut().clear();
    a.hot = true;
    app.must(&a).unwrap();
    assert_classification(&app.must_not(&a).unwrap_err(), "app.MustNot");
    assert_eq!(lines(&memory), strings(&["must"]));
}

#[test]
fn state_classification_by_variant_reads_the_state_once() {
    let (memory, app) = build();
    assert_eq!(app.stage_text().unwrap(), "hidden");
    *memory.stage.borrow_mut() = Page::Ready(title("t"));
    assert_eq!(app.stage_text().unwrap(), "t");
    *memory.stage.borrow_mut() = Page::Failed(Problem { reason: "r".to_string() });
    assert_eq!(app.stage_text().unwrap(), "r");
    *memory.stage.borrow_mut() = Page::Code(2);
    assert_eq!(app.stage_text().unwrap(), "hidden");
    assert_eq!(memory.stage_reads.get(), 4);
}

#[test]
fn state_classification_by_presence_passes_the_narrowed_state() {
    let (memory, app) = build();
    app.signed_in().unwrap();
    assert_eq!(lines(&memory), strings(&["anonymous"]));
    memory.lines.borrow_mut().clear();
    *memory.token.borrow_mut() = Some(Email("a@example.com".to_string()));
    app.signed_in().unwrap();
    assert_eq!(lines(&memory), strings(&["keep a@example.com"]));
    assert_eq!(memory.token_reads.get(), 2);
}

#[test]
fn state_subject_is_read_once_and_a_state_of_one_arm_only_in_that_arm() {
    let (memory, app) = build();
    *memory.token.borrow_mut() = Some(Email("a@example.com".to_string()));
    assert_eq!(app.token_or_stage().unwrap(), "token");
    assert_eq!(lines(&memory), strings(&["keep a@example.com"]));
    assert_eq!((memory.token_reads.get(), memory.stage_reads.get()), (1, 0));
    *memory.token.borrow_mut() = None;
    assert_eq!(app.token_or_stage().unwrap(), "none");
    *memory.stage.borrow_mut() = Page::Ready(title("t"));
    assert_eq!(app.token_or_stage().unwrap(), "t");
    assert_eq!((memory.token_reads.get(), memory.stage_reads.get()), (3, 2));
}

#[test]
fn state_used_by_one_arm_body_is_read_inside_that_arm() {
    let (memory, app) = build();
    memory.lines.borrow_mut().push("x".to_string());
    // None: 文の match は、状態を読まない。val の match の None のアームが、一度読んで、throw の引数にする
    let e = app.arm_states(&None).unwrap_err();
    assert_eq!(e.downcast_ref::<Full>(), Some(&Full { lines: strings(&["x"]) }));
    assert_eq!(memory.log_reads.get(), 1);
    // Some: 二つの match の Some のアームが、一度ずつ読む。二度目は、say_all が足した行を含む
    assert_eq!(app.arm_states(&Some(item("a"))).unwrap(), strings(&["x", "all [\"x\"]"]));
    assert_eq!(memory.log_reads.get(), 3);
}

#[test]
fn match_as_val_assign_collect_and_statement() {
    let (memory, app) = build();
    // item があり、葉が見つける: 集めるのは、names の名前
    let all = app.uses(&Some(item("a")), &strings(&["x", "y"])).unwrap();
    assert_eq!(all, vec![Some("x".to_string()), Some("y".to_string())]);
    assert_eq!(lines(&memory), strings(&["maybe Some(\"found a\")"]));
    // 葉が見つけない: 集めるのは first。文の match の None のアームが、引数を一つ渡さない throw
    let e = app.uses(&Some(item("nobody")), &strings(&["x"])).unwrap_err();
    assert_eq!(e.downcast_ref::<Bad>(), Some(&Bad { reason: "no second".to_string(), code: None }));
    // item がない: 値を入れる文の match の None のアームが、「返らない」呼び出し
    assert_eq!(app.uses(&None, &strings(&["x"])).unwrap_err().fqn(), Some("app.Missing"));
    // names が空: val の match の Empty のアームが、引数を二つ渡す throw
    let e = app.uses(&Some(item("a")), &Vec::new()).unwrap_err();
    assert_eq!(e.downcast_ref::<Bad>(), Some(&Bad { reason: "no names".to_string(), code: Some(7) }));
}

#[test]
fn match_whose_arms_all_never_return() {
    let (_, app) = build();
    let e = app.never(&Some(item("a"))).unwrap_err();
    assert_eq!(e.downcast_ref::<Bad>(), Some(&Bad { reason: "a".to_string(), code: None }));
    assert_eq!(app.never(&None).unwrap_err().fqn(), Some("app.Missing"));
}

#[test]
fn arm_values_are_wrapped_in_the_union_arm() {
    let (_, app) = build();
    assert_eq!(app.page(&Some(item("a"))).unwrap(), Page::Ready(title("a")));
    assert_eq!(app.page(&None).unwrap(), Page::Code(3));
    assert_eq!(
        app.spare(&Some(item("a")), &None).unwrap(),
        Some(Page::Ready(title("a")))
    );
    assert_eq!(
        app.spare(&None, &Some(Page::Code(4))).unwrap(),
        Some(Page::Code(4))
    );
    assert_eq!(app.spare(&None, &None).unwrap(), None);
}

#[test]
fn block_arms_run_their_statements_and_give_their_value() {
    let (memory, app) = build();
    let mut a = item("a");
    assert_eq!(app.blocks(&Some(a.clone()), &strings(&["x", "y"])).unwrap(), "a");
    assert_eq!(lines(&memory), strings(&["a", "x", "y", "again"]));
    memory.lines.borrow_mut().clear();
    a.flag = Some(true);
    assert_eq!(app.blocks(&Some(a), &Vec::new()).unwrap(), "set");
    assert_eq!(lines(&memory), strings(&["a", "a", "again"]));
    memory.lines.borrow_mut().clear();
    let e = app.blocks(&None, &strings(&["x"])).unwrap_err();
    assert_eq!(e.fqn(), Some("app.Missing"));
    assert_eq!(lines(&memory), strings(&["missing"]));
}

#[test]
fn block_arm_whose_value_is_a_never_call_runs_its_statements_then_fails() {
    let (memory, app) = build();
    let set = Item { flag: Some(true), ..item("other") };
    assert_eq!(app.returns_never(&Some(item("a")), &item("other")).unwrap(), "a");
    assert!(lines(&memory).is_empty());
    // val の match のブロック: 文（say）の後で、fail の例外
    let e = app.returns_never(&None, &item("other")).unwrap_err();
    assert_eq!(e.fqn(), Some("app.Missing"));
    assert_eq!(lines(&memory), strings(&["lost"]));
    // return match のブロック: 文のないブロックの、fail の例外
    let e = app.returns_never(&Some(item("a")), &set).unwrap_err();
    assert!(e.downcast_ref::<Missing>().is_some());
    assert_eq!(lines(&memory), strings(&["lost"]));
}

#[test]
fn block_arm_whose_value_is_a_never_match_fails_with_the_inner_arm() {
    let (memory, app) = build();
    let hot = Item { hot: true, flag: Some(true), ..item("other") };
    let cold = Item { flag: Some(true), ..item("other") };
    assert_eq!(app.returns_never_match(&Some(item("a")), &item("other")).unwrap(), "a");
    // val の match のブロック: 内側の match の、On のアームの throw
    let e = app.returns_never_match(&None, &item("other")).unwrap_err();
    assert_eq!(e.downcast_ref::<Bad>().unwrap().reason, "none");
    assert_eq!(lines(&memory), strings(&["lost"]));
    // return match のブロック: 内側の match の、On のアームの throw と、Off のアームの fail
    let e = app.returns_never_match(&Some(item("a")), &hot).unwrap_err();
    assert_eq!(e.downcast_ref::<Bad>().unwrap().reason, "a");
    let e = app.returns_never_match(&Some(item("a")), &cold).unwrap_err();
    assert_eq!(e.fqn(), Some("app.Missing"));
    assert_eq!(lines(&memory), strings(&["lost", "set", "set"]));
}

/// 「返らない」match を値に持つブロックの、内側のアームがブロックの op（deepVal、deepAssign、deepCollect）を、run で呼ぶ:
/// 内側のブロックの文を行い、その「返らない」式で終わる。
fn assert_deep_never(run: impl Fn(&Impl, &Option<Item>, &Item) -> Result<String, Error>) {
    let (memory, app) = build();
    assert_eq!(run(&app, &Some(item("a")), &item("other")).unwrap(), "a");
    assert!(lines(&memory).is_empty());
    // Set: 文（say）の後の return fail();
    let e = run(&app, &None, &Item { flag: Some(true), ..item("other") }).unwrap_err();
    assert_eq!(e.fqn(), Some("app.Missing"));
    assert_eq!(lines(&memory), strings(&["set"]));
    // Unset: 文の後の、さらに内側の match の、On のアームの throw と、Off のアームの fail
    let e = run(&app, &None, &Item { hot: true, ..item("other") }).unwrap_err();
    assert_eq!(e.downcast_ref::<Bad>().unwrap().reason, "hot");
    let e = run(&app, &None, &item("other")).unwrap_err();
    assert_eq!(e.fqn(), Some("app.Missing"));
    assert_eq!(lines(&memory), strings(&["set", "unset", "unset"]));
}

#[test]
fn never_match_with_block_arms_as_val_assign_and_collect() {
    assert_deep_never(|app, item, other| app.deep_val(item, other));
    assert_deep_never(|app, item, other| app.deep_assign(item, other));
    assert_deep_never(|app, item, other| {
        let names = strings(&["n"]);
        let got = app.deep_collect(item, other, &names)?;
        // Some のアームは、並びの名前を集める。値は、ほかの二つと比べられるように、item の名前に替える
        assert_eq!(got, names);
        Ok(item.as_ref().unwrap().name.clone())
    });
}

#[test]
fn subjects_that_are_not_names_are_received_first() {
    let (memory, app) = build();
    // ["a"] は HasItems、none は Lacks。a ?? b は、どちらかがあれば Some
    assert_eq!(app.subjects(&None, &Some("b".to_string())).unwrap(), "some");
    assert_eq!(lines(&memory), strings(&["some", "lacks"]));
    assert_eq!(app.subjects(&None, &None).unwrap(), "none");
}

#[test]
fn optional_boolean_outside_every_case_is_a_classification_error() {
    let (memory, app) = build();
    let mut a = item("a");
    // OnlySet: ない値と、偽は、分類の誤り
    assert_classification(&app.answers(&a).unwrap_err(), "app.OnlySet");
    a.flag = Some(false);
    assert_classification(&app.answers(&a).unwrap_err(), "app.OnlySet");
    assert!(lines(&memory).is_empty());
    a.flag = Some(true);
    assert_eq!(app.answers(&a).unwrap(), "yea");
    assert_eq!(lines(&memory), strings(&["set"]));
}

#[test]
fn variants_outside_every_case_including_a_literal_one_are_a_classification_error() {
    let (_, app) = build();
    assert_eq!(app.only_title(&Page::Ready(title("t"))).unwrap(), "t");
    assert_classification(&app.only_title(&Page::Off).unwrap_err(), "app.OnlyTitle");
    assert_classification(&app.only_title(&Page::Code(1)).unwrap_err(), "app.OnlyTitle");
    assert_classification(&app.only_title(&Page::Note(None)).unwrap_err(), "app.OnlyTitle");
}

#[test]
fn path_through_an_optional_is_classified_and_bound_from_one_value() {
    let (_, app) = build();
    let mut a = item("a");
    assert_eq!(app.through(&a).unwrap(), "none");
    a.next = Some(Box::new(item("b")));
    assert_eq!(app.through(&a).unwrap(), "b");
}

#[test]
fn val_in_an_arm_does_not_hide_the_state_read_before_the_match() {
    let (memory, app) = build();
    // Empty: 読んだ値（空）を返す
    assert_eq!(app.shadow().unwrap(), Vec::<String>::new());
    // HasItems: say_all には、読んだ状態の値が渡り、アームの val の値（"shadow"）は、返す値にだけ出る
    memory.lines.borrow_mut().push("x".to_string());
    assert_eq!(app.shadow().unwrap(), strings(&["shadow"]));
    assert_eq!(lines(&memory), strings(&["x", "all [\"x\"]"]));
    assert_eq!(memory.log_reads.get(), 2);
}
