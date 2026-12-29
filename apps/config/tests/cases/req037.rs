//! `Requirement.CONFIG_REQ37` のケース。

use super::*;

pub(super) fn config_req37(t: &mut Suite) {
    t.case(
        "error の CFG_REQ3 一つ。ファイルは、呼ぶ側が探したパスで、位置は、ない",
        || {
            let got = hozo_config::ops().absent(&"hozo.toml".to_string());
            let got = got.unwrap_or_else(|err| panic!("want no error, got {err}"));
            assert_eq!(got.severity, Severity::Error);
            assert_eq!(got.code, "CFG_REQ3");
            assert_eq!(got.file.as_deref(), Some("hozo.toml"));
            assert_eq!(got.range, None);
            assert!(got.message.contains("hozo.toml"), "{}", got.message);
        },
    );
}
