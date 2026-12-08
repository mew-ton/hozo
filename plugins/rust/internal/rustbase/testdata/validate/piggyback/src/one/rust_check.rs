//! 確かめる口を埋める相乗り rust-check のモジュール（人が書く）。札と、書き置きの title が空なら、違反 check。

impl super::Code {
    pub(super) fn rust_check_validate(&self) -> Result<(), hozo_runtime::ValidationError> {
        let mut violations = Vec::new();
        if self.0.is_empty() {
            hozo_runtime::valid::push(&mut violations, "", "check");
        }
        hozo_runtime::valid::finish(violations)
    }
}

impl super::Note {
    pub(super) fn rust_check_validate(&self) -> Result<(), hozo_runtime::ValidationError> {
        let mut violations = Vec::new();
        if self.title.is_empty() {
            hozo_runtime::valid::push(&mut violations, "title", "check");
        }
        hozo_runtime::valid::finish(violations)
    }
}

impl super::Mark {
    pub(super) fn rust_check_validate(&self) -> Result<(), hozo_runtime::ValidationError> {
        Ok(())
    }
}
