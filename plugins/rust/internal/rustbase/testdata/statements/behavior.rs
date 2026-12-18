//! 入力 statements の出力を動かすテスト（plugins/rust/internal/rustbase の runFixtures が、生成したコードのクレートの tests/ に置く）。人が書く。
//! 走らせるのは、出力の Impl を、メモリの上の状態の単位と、別の名前空間 dep の op（このファイルの Memory）で組み立てたもの。
//! load は、呼ばれるたびに、count の違う行を返す: どの呼び出しの結果が、どこに渡ったかを、値で見分ける。

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use hozo_runtime::Error;
use rusttest_crate::app::{
    CurrentState, DepOps, Gone, Id, Impl, Ops, Row, RowsState, TitleState, TypeState, V0State,
};

#[derive(Default)]
struct Memory {
    rows: RefCell<Vec<Row>>,
    current: RefCell<Option<Row>>,
    title: RefCell<String>,
    kind: RefCell<String>,
    v0: RefCell<Option<Id>>,
    loads: Cell<i64>,
    // load が、この回（0 から）で、例外 Gone を返す
    fail_load_at: Cell<Option<i64>>,
    reads: Cell<i64>,
    log: RefCell<Vec<String>>,
}

impl Memory {
    fn note(&self, line: String) {
        self.log.borrow_mut().push(line);
    }
}

impl RowsState for Memory {
    fn is_empty(&self) -> Result<bool, Error> {
        Ok(self.rows.borrow().is_empty())
    }

    fn get(&self) -> Result<Vec<Row>, Error> {
        self.reads.set(self.reads.get() + 1);
        Ok(self.rows.borrow().clone())
    }

    fn post(&self, value: &Row) -> Result<(), Error> {
        self.note("rows.post".into());
        self.rows.borrow_mut().push(value.clone());
        Ok(())
    }

    fn load(&self, id: &Id) -> Result<Row, Error> {
        let count = self.loads.get();
        self.loads.set(count + 1);
        if self.fail_load_at.get() == Some(count) {
            return Err(Gone {}.into());
        }
        Ok(Row { id: id.clone(), count })
    }

    fn page(&self, id: &Id, limit: &Option<i64>) -> Result<Option<Row>, Error> {
        self.note(format!("page {:?}", limit));
        Ok(limit.map(|count| Row { id: id.clone(), count }))
    }

    fn save(&self, row: &Row) -> Result<(), Error> {
        self.rows.borrow_mut().push(row.clone());
        Ok(())
    }

    fn keep(&self, found: &Vec<Option<Row>>, ids: &Vec<Id>) -> Result<(), Error> {
        self.note(format!("keep {:?} {:?}", found, ids));
        Ok(())
    }

    fn merge(&self, a: &Vec<Row>, b: &Vec<Row>) -> Result<(), Error> {
        self.note(format!("merge {} {}", a.len(), b.len()));
        Ok(())
    }
}

impl CurrentState for Memory {
    fn is_empty(&self) -> Result<bool, Error> {
        Ok(self.current.borrow().is_none())
    }

    fn get(&self) -> Result<Option<Row>, Error> {
        self.reads.set(self.reads.get() + 1);
        Ok(self.current.borrow().clone())
    }

    fn post(&self, value: &Row) -> Result<(), Error> {
        self.note("current.post".into());
        *self.current.borrow_mut() = Some(value.clone());
        Ok(())
    }

    fn put(&self, value: &Row) -> Result<(), Error> {
        self.note("current.put".into());
        *self.current.borrow_mut() = Some(value.clone());
        Ok(())
    }

    fn delete(&self) -> Result<(), Error> {
        self.note("current.delete".into());
        *self.current.borrow_mut() = None;
        Ok(())
    }

    fn remember(&self, row: &Option<Row>) -> Result<(), Error> {
        self.note(format!("remember {:?}", row));
        Ok(())
    }
}

impl TitleState for Memory {
    fn get(&self) -> Result<String, Error> {
        Ok(self.title.borrow().clone())
    }

    fn put(&self, value: &String) -> Result<(), Error> {
        self.note("title.put".into());
        *self.title.borrow_mut() = value.clone();
        Ok(())
    }

    fn touch(&self) -> Result<(), Error> {
        self.note("touch".into());
        Ok(())
    }
}

impl TypeState for Memory {
    fn get(&self) -> Result<String, Error> {
        Ok(self.kind.borrow().clone())
    }
}

impl V0State for Memory {
    fn is_empty(&self) -> Result<bool, Error> {
        Ok(self.v0.borrow().is_none())
    }

    fn get(&self) -> Result<Option<Id>, Error> {
        Ok(self.v0.borrow().clone())
    }
}

impl DepOps for Memory {
    fn fetch(&self, id: &Id) -> Result<Row, Error> {
        Ok(Row { id: id.clone(), count: 99 })
    }

    fn ping(&self) -> Result<(), Error> {
        self.note("ping".into());
        Ok(())
    }
}

fn build() -> (Rc<Memory>, Impl) {
    let memory = Rc::new(Memory::default());
    let app = Impl::new(
        memory.clone(),
        memory.clone(),
        memory.clone(),
        memory.clone(),
        memory.clone(),
        memory.clone(),
    );
    (memory, app)
}

fn id(s: &str) -> Id {
    Id(s.to_string())
}

fn row(s: &str, count: i64) -> Row {
    Row { id: id(s), count }
}

fn log(memory: &Memory) -> Vec<String> {
    memory.log.borrow().clone()
}

#[test]
fn a_val_holds_the_result_of_its_call() {
    let (memory, app) = build();
    assert_eq!(app.consts(&id("a")).unwrap(), row("a", 0));
    // 読まれていない val の呼び出しも、走る
    assert_eq!(memory.loads.get(), 2);
    assert_eq!(*memory.rows.borrow(), vec![row("a", 0)]);
}

#[test]
fn a_returned_call_is_wrapped_to_the_return_type() {
    let (_, app) = build();
    assert_eq!(app.widen(&id("a")).unwrap(), Some(row("a", 0)));
}

#[test]
fn a_call_that_never_returns_ends_the_wiring_with_its_exception() {
    let (memory, app) = build();
    let err = app.stop(&id("a")).unwrap_err();
    assert_eq!(err.fqn(), Some("app.Gone"));
    assert!(err.downcast_ref::<Gone>().is_some());
    // 「返らない」呼び出しより前の効果は、起きている
    assert_eq!(*memory.rows.borrow(), vec![row("a", 0)]);

    let err = app.stop_statement().unwrap_err();
    assert_eq!(err.fqn(), Some("app.Gone"));
    assert_eq!(log(&memory), vec!["touch"]);
}

#[test]
fn an_empty_val_is_filled_by_an_assignment() {
    let (memory, app) = build();
    assert_eq!(app.fill(&id("a")).unwrap(), Some(row("a", 1)));
    assert_eq!(memory.loads.get(), 2);
}

#[test]
fn a_typed_val_holds_the_value_aligned_to_its_type() {
    let (memory, app) = build();
    assert_eq!(app.typed(&id("a")).unwrap(), Some(row("a", 0)));
    assert_eq!(*memory.rows.borrow(), vec![row("a", 0)]);
    assert_eq!(log(&memory), vec![format!("remember {:?}", Some(row("a", 1)))]);
}

#[test]
fn a_for_runs_its_block_per_item_and_collects() {
    let (memory, app) = build();
    let ids = vec![id("a"), id("b")];
    assert_eq!(app.each(&ids).unwrap(), vec![row("a", 0), row("b", 2)]);
    assert_eq!(
        log(&memory),
        vec![
            "touch".to_string(),
            "touch".to_string(),
            format!("keep {:?} {:?}", vec![Some(row("a", 1)), Some(row("b", 3))], ids),
        ]
    );
    // 空の並びなら、ブロックは、走らない
    let (memory, app) = build();
    assert_eq!(app.each(&Vec::new()).unwrap(), Vec::<Row>::new());
    assert_eq!(log(&memory), vec!["keep [] []"]);
}

/// 約束 language.contracts.Base.Order: 同じ val に集める文が二つでも、集めた並びは、回の順で、一つの回の中では、文の順。
#[test]
fn two_collects_into_one_val_keep_the_order_of_rounds_and_statements() {
    let (memory, app) = build();
    let got = app.twice(&vec![id("a"), id("b")]).unwrap();
    assert_eq!(got, vec![row("a", 0), row("a", 1), row("b", 2), row("b", 3)]);
    assert_eq!(log(&memory), Vec::<String>::new());
}

#[test]
fn disjoint_arms_run_in_the_written_order() {
    let (memory, app) = build();
    let got = app.apart(&id("a"), &id("b"), &vec![id("c"), id("d")]).unwrap();
    assert_eq!(got, vec![row("c", 2), row("d", 3)]);
    assert_eq!(*memory.rows.borrow(), vec![row("a", 0), row("b", 1)]);
    assert_eq!(log(&memory), vec!["touch"]);
}

#[test]
fn an_op_of_another_namespace_is_called_through_its_trait() {
    let (memory, app) = build();
    // 渡されていない省略可能な引数 limit は None
    assert_eq!(app.invoke(&id("x")).unwrap(), None);
    assert_eq!(*memory.rows.borrow(), vec![row("x", 99)]);
    assert_eq!(log(&memory), vec!["ping", "page None"]);
}

#[test]
fn a_builtin_effect_calls_the_method_of_the_state_unit() {
    let (memory, app) = build();
    app.direct(&row("a", 1), &"new".to_string()).unwrap();
    assert_eq!(
        log(&memory),
        vec!["rows.post", "current.post", "current.put", "current.delete", "title.put"]
    );
    assert_eq!(*memory.rows.borrow(), vec![row("a", 1)]);
    assert_eq!(*memory.current.borrow(), None);
    assert_eq!(*memory.title.borrow(), "new");
}

#[test]
fn a_state_is_read_before_the_statement_that_uses_it() {
    let (memory, app) = build();
    memory.rows.borrow_mut().push(row("a", 1));
    memory.rows.borrow_mut().push(row("b", 2));
    assert_eq!(app.all().unwrap(), vec![row("a", 1), row("b", 2)]);
    assert_eq!(memory.reads.get(), 1);

    // for の並びの状態は、for の前に、一度だけ読む（ブロックが、状態に足しても、回るのは、読んだときの要素）
    app.resave().unwrap();
    assert_eq!(memory.reads.get(), 2);
    assert_eq!(
        *memory.rows.borrow(),
        vec![row("a", 1), row("b", 2), row("a", 1), row("b", 2)]
    );

    // 一つの文の中の同じ状態は、一度だけ読む
    app.double().unwrap();
    assert_eq!(memory.reads.get(), 3);
    assert_eq!(log(&memory), vec!["merge 4 4"]);
}

#[test]
fn a_state_is_read_again_in_another_statement() {
    let (memory, app) = build();
    *memory.current.borrow_mut() = Some(row("old", 0));
    assert_eq!(app.swap(&row("new", 1)).unwrap(), Some(row("old", 0)));
    assert_eq!(memory.reads.get(), 2);
    assert_eq!(
        log(&memory),
        vec!["current.put".to_string(), format!("remember {:?}", Some(row("new", 1)))]
    );
}

#[test]
fn a_state_value_does_not_shadow_a_parameter() {
    let (memory, app) = build();
    *memory.title.borrow_mut() = "old".to_string();
    // 返るのは、読んだ値。状態に入るのは、引数: 読んだ値が、引数を隠していれば、状態に "old" が入る
    assert_eq!(app.retitle(&"new".to_string()).unwrap(), "old");
    assert_eq!(*memory.title.borrow(), "new");
}

#[test]
fn a_state_named_like_a_keyword_or_a_temporary_is_read() {
    let (memory, app) = build();
    *memory.kind.borrow_mut() = "k".to_string();
    assert_eq!(app.kind().unwrap(), "k");
    assert_eq!(app.skip().unwrap(), None);
    *memory.v0.borrow_mut() = Some(id("a"));
    assert_eq!(app.skip().unwrap(), Some("a".to_string()));
}

#[test]
fn a_state_value_does_not_shadow_a_val_or_a_for_variable() {
    let (memory, app) = build();
    memory.rows.borrow_mut().push(row("a", 1));
    *memory.current.borrow_mut() = Some(row("c", 9));
    let all = vec![row("a", 1), row("x", 0), row("a", 1), row("x", 0)];
    // val Rows（読んだ行）が save に、for の変数 Current（並びの要素）が save に、状態 current の値が remember に渡る
    assert_eq!(app.clash(&id("x")).unwrap(), all);
    assert_eq!(*memory.rows.borrow(), all);
    let remembered = format!("remember {:?}", Some(row("c", 9)));
    assert_eq!(log(&memory), vec![remembered.clone(), remembered]);
    assert_eq!(memory.reads.get(), 4);
}

#[test]
fn the_exported_ops_are_reachable_through_the_trait() {
    let (_, app) = build();
    let ops: &dyn Ops = &app;
    assert_eq!(ops.widen(&id("a")).unwrap(), Some(row("a", 0)));
}

/// 約束 language.contracts.Base.Failure: for の回が失敗したら、配線は、そこで止まる。残りの回も、後ろの文も、動かず、
/// 失敗は、包まれずに、そのまま返る。
#[test]
fn a_failure_in_a_for_stops_the_wiring_and_is_returned_as_is() {
    let (memory, app) = build();
    // each は、回ごとに load を二度呼ぶ: 二つ目の回の、一つ目の load（2 番）が、失敗する
    memory.fail_load_at.set(Some(2));
    let err = app.each(&vec![id("a"), id("b"), id("c")]).unwrap_err();
    assert_eq!(err.fqn(), Some("app.Gone"));
    assert!(err.downcast_ref::<Gone>().is_some());
    // 三つ目の回の load も、後ろの for の touch も、keep も、呼ばれない
    assert_eq!(memory.loads.get(), 3);
    assert_eq!(log(&memory), Vec::<String>::new());
}

/// 約束 language.contracts.Base.Failure: 失敗の前に起きた効果を、取り消さない。
#[test]
fn effects_before_a_failure_are_not_taken_back() {
    let (memory, app) = build();
    // apart の、disjoint の二つのアームの load（0 番、1 番）と、save(a)、save(b) の後の、disjoint for の load（2 番）が、失敗する
    memory.fail_load_at.set(Some(2));
    let err = app.apart(&id("a"), &id("b"), &vec![id("c")]).unwrap_err();
    assert_eq!(err.fqn(), Some("app.Gone"));
    // save が足した行も、touch が書いた題も、そのまま
    assert_eq!(*memory.rows.borrow(), vec![row("a", 0), row("b", 1)]);
    assert_eq!(log(&memory), vec!["touch"]);
}

/// 約束 language.contracts.Base.Disjoint: disjoint のアームが失敗したら、disjoint の文は、その失敗で失敗する（失敗は、包まれずに、
/// そのまま返る）。直列に動かす基底（rust）では、失敗したアームより後ろのアームは、動かない。
#[test]
fn a_failure_in_a_disjoint_arm_fails_the_disjoint() {
    let (memory, app) = build();
    // apart の、一つ目のアームの load（0 番）が、失敗する
    memory.fail_load_at.set(Some(0));
    let err = app.apart(&id("a"), &id("b"), &vec![id("c")]).unwrap_err();
    assert_eq!(err.fqn(), Some("app.Gone"));
    assert!(err.downcast_ref::<Gone>().is_some());
    // 二つ目のアームの load も、touch も、呼ばれない
    assert_eq!(memory.loads.get(), 1);
    assert_eq!(log(&memory), Vec::<String>::new());
}
