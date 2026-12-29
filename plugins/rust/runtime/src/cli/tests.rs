use super::*;

#[derive(Debug, Clone, PartialEq)]
struct Count(i64);

impl Json for Count {
    fn write<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.0.write(s)
    }

    fn read<'de, D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        i64::read(d).map(Count)
    }
}

#[test]
fn probes_read_shapes() {
    assert_eq!(probe::<String>(), (Kind::Text, false));
    assert_eq!(probe::<i64>(), (Kind::Int, false));
    assert_eq!(probe::<f64>(), (Kind::Float, false));
    assert_eq!(probe::<bool>(), (Kind::Bool, false));
    assert_eq!(probe::<Option<bool>>(), (Kind::Bool, false));
    assert_eq!(probe::<Option<Count>>(), (Kind::Int, false));
    assert_eq!(probe::<Vec<String>>(), (Kind::Text, true));
    assert_eq!(probe::<Vec<i64>>(), (Kind::Int, true));
    assert_eq!(probe::<crate::Date>(), (Kind::Text, false));
}

// フラグの型の名前は、行に渡した宣言の型の名前（Rust の型の名前から求めない。RUSTCLI_REQ3）
#[test]
fn flags_show_the_declared_type_name() {
    let mut line = Line::new("run", "");
    let n = line.field::<Option<Count>>("n", "回数", "Steps");
    line.flag(n, "n");
    let ids = line.field::<Vec<String>>("ids", "番号", "Name");
    line.flag(ids, "id");
    let usage = line.usage("app");
    assert!(usage.contains("--n <Steps>"), "{usage}");
    assert!(usage.contains("--id <Name>"), "{usage}");
}

// 仕上げた値は、そのまま返す。違反は、標準エラーに一行と、終了コード 64（RUSTCLI_REQ6）
#[test]
fn validate_passes_the_built_value_or_ends_with_64() {
    let args: Vec<String> = Vec::new();
    let env = |_: &str| None;
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    let mut io = Io::new(&args, &env, &mut stdout, &mut stderr);
    assert_eq!(io.validate(Ok(Count(3))), Ok(Count(3)));
    let invalid = crate::ValidationError {
        violations: vec![crate::valid::Violation {
            path: "a".to_string(),
            constraint: "positive".to_string(),
        }],
    };
    assert_eq!(io.validate::<Count>(Err(invalid)), Err(64));
    let message = String::from_utf8(stderr).unwrap();
    assert!(message.ends_with(": invalid input: a: positive\n"), "{message}");
}

#[test]
fn decodes_values_and_zero_values() {
    let one = |s: &str| vec![s.to_string()];
    let got = |b: Result<Box<dyn Any>, String>| b.unwrap();
    assert_eq!(*got(decode::<i64>(Some(&one("-3")), "N", false)).downcast::<i64>().unwrap(), -3);
    assert_eq!(
        *got(decode::<Option<Count>>(Some(&one("7")), "N", false))
            .downcast::<Option<Count>>()
            .unwrap(),
        Some(Count(7))
    );
    assert_eq!(
        *got(decode::<Option<Count>>(None, "N", false)).downcast::<Option<Count>>().unwrap(),
        None
    );
    assert_eq!(*got(decode::<String>(None, "N", false)).downcast::<String>().unwrap(), "");
    assert!(!*got(decode::<bool>(None, "N", false)).downcast::<bool>().unwrap());
    let items = vec!["1".to_string(), "2".to_string()];
    assert_eq!(
        *got(decode::<Vec<i64>>(Some(&items), "N", true)).downcast::<Vec<i64>>().unwrap(),
        vec![1, 2]
    );
    assert!(got(decode::<Vec<i64>>(None, "N", true)).downcast::<Vec<i64>>().unwrap().is_empty());
    assert_eq!(
        decode::<i64>(Some(&one("1.5")), "--n", false).err().unwrap(),
        "invalid value \"1.5\" for --n: want int"
    );
    assert_eq!(
        decode::<bool>(Some(&one("yes")), "B", false).err().unwrap(),
        "invalid value \"yes\" for B: want boolean"
    );
    assert_eq!(
        decode::<Vec<f64>>(Some(&one("x")), "R", true).err().unwrap(),
        "invalid value \"x\" for R: want float"
    );
}

#[test]
fn fields_write_an_object_without_nulls() {
    let mut f = Fields::default();
    assert_eq!(f.object(), None);
    f.field("a", &vec![1_i64]);
    f.field("b", &None::<String>);
    f.field("c", &"x".to_string());
    assert_eq!(f.object().unwrap(), "{\n  \"a\": [\n    1\n  ],\n  \"c\": \"x\"\n}");
}

#[test]
fn fields_of_an_exception_with_arguments_but_no_values_are_an_empty_object() {
    let mut f = Fields::default();
    f.field("hint", &None::<String>);
    assert_eq!(f.object().as_deref(), Some("{}"));
}
