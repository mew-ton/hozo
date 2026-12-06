//! 入力 states の出力を動かすテスト（plugins/rust/internal/rustbase の runFixtures が、生成したコードのクレートの tests/ に置く）。人が書く。
//! 走らせるのは、出力の Impl を、メモリの上の状態の単位（このファイルの Memory）で組み立てたもの。一つの値が、五つの状態の単位を、
//! すべて実装する。メソッドが一つでも足りなければ、impl がコンパイルできない（incompleteUnitDoesNotCompile が、remove_line を消して確かめる）。

use std::cell::RefCell;
use std::rc::Rc;

use hozo_runtime::{DateTime, Error};
use rustbase_fixture::app::{
    Full, Impl, JournalState, Line, LinesState, Ops, Owner, Settings, SettingsState, Token,
    TokenState, TypeState,
};

#[derive(Default)]
struct Memory {
    token: RefCell<Option<Token>>,
    lines: RefCell<Vec<Line>>,
    title: RefCell<String>,
    owner: RefCell<Option<Owner>>,
    since: RefCell<Vec<(DateTime, Option<i64>)>>,
}

impl TokenState for Memory {
    fn is_empty(&self) -> Result<bool, Error> {
        Ok(self.token.borrow().is_none())
    }

    fn get(&self) -> Result<Option<Token>, Error> {
        Ok(self.token.borrow().clone())
    }

    fn token_copy(&self) -> Result<Option<Token>, Error> {
        Ok(self.token.borrow().clone())
    }

    fn drop_token(&self) -> Result<(), Error> {
        *self.token.borrow_mut() = None;
        Ok(())
    }

    fn keep_token(&self, token: &Token) -> Result<(), Error> {
        *self.token.borrow_mut() = Some(token.clone());
        Ok(())
    }
}

impl LinesState for Memory {
    fn is_empty(&self) -> Result<bool, Error> {
        Ok(self.lines.borrow().is_empty())
    }

    fn get(&self) -> Result<Vec<Line>, Error> {
        Ok(self.lines.borrow().clone())
    }

    fn line_for(&self, item: &String) -> Result<Option<Line>, Error> {
        Ok(self
            .lines
            .borrow()
            .iter()
            .find(|l| l.item == *item)
            .cloned())
    }

    fn count_lines(&self) -> Result<i64, Error> {
        Ok(self.lines.borrow().len() as i64)
    }

    fn lines_since(&self, since: &DateTime, limit: &Option<i64>) -> Result<Vec<Line>, Error> {
        self.since.borrow_mut().push((*since, *limit));
        Ok(self.lines.borrow().clone())
    }

    fn add_line(&self, line: &Line) -> Result<(), Error> {
        if self.lines.borrow().len() >= 3 {
            return Err(Full {}.into());
        }
        self.lines.borrow_mut().push(line.clone());
        Ok(())
    }

    fn remove_line(&self, item: &String) -> Result<(), Error> {
        self.lines.borrow_mut().retain(|l| l.item != *item);
        Ok(())
    }
}

impl SettingsState for Memory {
    fn get(&self) -> Result<Settings, Error> {
        Ok(Settings {
            title: self.title.borrow().clone(),
            owner: self.owner.borrow().clone(),
        })
    }

    fn shop_title(&self) -> Result<String, Error> {
        Ok(self.title.borrow().clone())
    }

    fn rename(&self, title: &String, owner: &Option<Owner>) -> Result<(), Error> {
        *self.title.borrow_mut() = title.clone();
        *self.owner.borrow_mut() = owner.clone();
        Ok(())
    }
}

impl JournalState for Memory {
    fn is_empty(&self) -> Result<bool, Error> {
        Ok(true)
    }

    fn get(&self) -> Result<Vec<String>, Error> {
        Ok(Vec::new())
    }
}

impl TypeState for Memory {
    fn is_empty(&self) -> Result<bool, Error> {
        Ok(true)
    }

    fn get(&self) -> Result<Option<String>, Error> {
        Ok(None)
    }

    fn type_name(&self) -> Result<Option<String>, Error> {
        Ok(None)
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
    );
    (memory, app)
}

fn line(item: &str) -> Line {
    Line {
        item: item.into(),
        count: 1,
    }
}

#[test]
fn a_wiring_returns_what_the_read_returns() {
    let (_, app) = build();
    assert_eq!(app.total().unwrap(), 0);
    app.add(&line("tea")).unwrap();
    assert_eq!(app.find(&"tea".to_string()).unwrap(), Some(line("tea")));
    assert_eq!(app.find(&"milk".to_string()).unwrap(), None);
    assert_eq!(app.total().unwrap(), 1);
}

#[test]
fn a_wiring_stops_at_the_first_failure() {
    let (memory, app) = build();
    app.add_twice(&line("a")).unwrap();
    app.add(&line("b")).unwrap();
    // 三つで、いっぱい: add_twice の一つ目の add が、投げ、二つ目は、呼ばれない
    let err = app.add_twice(&line("c")).unwrap_err();
    assert_eq!(err.fqn(), Some("app.Full"));
    assert!(err.downcast_ref::<Full>().is_some());
    assert_eq!(memory.lines.borrow().len(), 3);
}

#[test]
fn arguments_go_in_the_order_of_the_callee_and_missing_ones_are_none() {
    let (memory, app) = build();
    app.retitle(&Some(Owner { name: "A".into() }), &"店".to_string())
        .unwrap();
    assert_eq!(app.title().unwrap(), "店");
    assert_eq!(*memory.owner.borrow(), Some(Owner { name: "A".into() }));
    // reset は、owner を渡さない（&None）
    memory.token.replace(Some(Token("t".into())));
    app.reset(&"新".to_string()).unwrap();
    assert_eq!(app.title().unwrap(), "新");
    assert_eq!(*memory.owner.borrow(), None);
    assert_eq!(app.http_token(&None).unwrap(), None);
    // recent は、同じ名前空間の op after を、limit なしで呼ぶ
    let at = DateTime::parse("2026-11-20T18:00:00Z").unwrap();
    app.recent(&at).unwrap();
    assert_eq!(*memory.since.borrow(), vec![(at, None)]);
}

#[test]
fn exported_ops_are_callable_through_ops() {
    let (memory, app) = build();
    let ops: &dyn Ops = &app;
    ops.forget(&"why".to_string(), &Token("t".into()), &None)
        .unwrap();
    assert_eq!(*memory.token.borrow(), None);
    ops.add(&line("tea")).unwrap();
    assert_eq!(ops.total().unwrap(), 1);
}
