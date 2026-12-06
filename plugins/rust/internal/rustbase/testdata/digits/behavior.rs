//! 入力 digits の出力を動かすテスト（plugins/rust/internal/rustbase の runFixtures が、生成したコードのクレートの tests/ に置く）。人が書く。
//! 数字で始まる語になる名前（_1、_2、…）の宣言を、人のコードから、生成した名前（頭に _ を一つ）で使えること。

use std::cell::RefCell;
use std::rc::Rc;

use hozo_runtime::Error;
use rustbase_fixture::app::{Impl, Leaves, Ops, _1, _14, _3State, _6, _6Cases, classify_6, EFFECT_4, EFFECT_40};

struct Memory {
    lines: RefCell<Vec<String>>,
}

impl _3State for Memory {
    fn is_empty(&self) -> Result<bool, Error> {
        Ok(self.lines.borrow().is_empty())
    }

    fn get(&self) -> Result<Vec<String>, Error> {
        Ok(self.lines.borrow().clone())
    }

    fn _4(&self, _5: &String) -> Result<(), Error> {
        self.lines.borrow_mut().push(_5.clone());
        Ok(())
    }

    fn _40(&self, _41: &_1) -> Result<(), Error> {
        self.lines.borrow_mut().push(format!("kept {}", _41._1st_place));
        Ok(())
    }
}

// app._6: _2 が正なら _7、ほかは Rest
impl _6Cases for Memory {
    fn _7(&self, v: &_1) -> Result<bool, Error> {
        Ok(v._2 > 0)
    }

    fn rest(&self, v: &_1) -> Result<bool, Error> {
        Ok(v._2 <= 0)
    }
}

impl Leaves for Memory {
    fn _12(&self, _13: &String) -> Result<String, Error> {
        Ok(format!("leaf {}", _13))
    }
}

fn build() -> (Rc<Memory>, Impl) {
    let memory = Rc::new(Memory { lines: RefCell::new(Vec::new()) });
    let app = Impl::new(memory.clone(), memory.clone(), memory.clone());
    (memory, app)
}

#[test]
fn names_that_start_with_a_digit_keep_one_leading_underscore() {
    let (memory, app) = build();
    let ids = vec!["a".to_string(), "b".to_string()];
    let first = _1 { _2: 1, _1st_place: "gold".to_string() };
    assert_eq!(Ops::_8(&app, &first, &ids).unwrap(), "leaf gold");
    // 絞り込んだ引数を持つ効果 _40 は、包む型 Checked3State の入口の確かめを通って、単位に届く
    assert_eq!(*memory.lines.borrow(), vec!["a".to_string(), "b".to_string(), "leaf gold".to_string(), "kept gold".to_string()]);
    let rest = _1 { _2: 0, _1st_place: "none".to_string() };
    assert_eq!(app._8(&rest, &Vec::new()).unwrap(), "leaf none");
    assert_eq!(memory.lines.borrow().len(), 4);
    assert_eq!(classify_6(&*memory, &first).unwrap(), _6::_7);
    assert_eq!(classify_6(&*memory, &rest).unwrap().name(), "Rest");
    assert_eq!(EFFECT_4.0, "app._4");
    assert_eq!(EFFECT_40.0, "app._40");
}

#[test]
fn union_arms_that_start_with_a_digit_are_variants_with_one_leading_underscore() {
    let value = _14::_15(_1 { _2: 7, _1st_place: "x".to_string() });
    assert_eq!(hozo_runtime::json::to_string(&value).unwrap(), r#"{"_2":7,"_1st_place":"x"}"#);
    assert_eq!(hozo_runtime::json::to_string(&_14::Rest("r".to_string())).unwrap(), r#""r""#);
}

#[test]
fn json_keys_are_the_names_in_the_spec() {
    let value = _1 { _2: 7, _1st_place: "x".to_string() };
    let text = hozo_runtime::json::to_string(&value).unwrap();
    assert_eq!(text, r#"{"_2":7,"_1st_place":"x"}"#);
    assert_eq!(hozo_runtime::json::from_str::<_1>(&text).unwrap(), value);
}
