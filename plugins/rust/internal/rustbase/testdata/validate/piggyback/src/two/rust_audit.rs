//! 確かめる口を埋める相乗り rust-audit のモジュール（人が書く）。書き置きの code が空なら、違反 audit。

impl super::Code {
    pub(super) fn rust_audit_validate(&self) -> Result<(), hozo_runtime::ValidationError> {
        Ok(())
    }
}

impl super::Note {
    pub(super) fn rust_audit_validate(&self) -> Result<(), hozo_runtime::ValidationError> {
        let mut violations = Vec::new();
        if self.code.0.is_empty() {
            hozo_runtime::valid::push(&mut violations, "code", "audit");
        }
        hozo_runtime::valid::finish(violations)
    }
}

impl super::Mark {
    pub(super) fn rust_audit_validate(&self) -> Result<(), hozo_runtime::ValidationError> {
        Ok(())
    }
}
