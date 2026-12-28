//! プラグインのテストの入力を作る: 作業ディレクトリのプロジェクトを検査し、プラグインを起動せずに、
//! プラグインへ渡す IR（`spec`）と出力ごとの View（`views`）を JSON で標準出力に書く。

use std::cell::RefCell;
use std::rc::Rc;

use hozo_analyzer::generated::{Analysis, Output, ProjectFiles, Reference, Symbol};
use hozo_common::generated::SourceFile;
use hozo_ir::generated::{NamespaceConfigs, OutputView, Program, Spec};
use hozo_plugin_host::generated::{Covered, Order, Outcome, Plugin, Query};
use hozo_runtime::Error;
use hozoc::generated::{HozoAnalyzerOps, HozoPluginHostOps};

#[derive(Default)]
struct Seen {
    spec: RefCell<Option<Spec>>,
    views: RefCell<Vec<OutputView>>,
}

struct Analyzer(hozo_analyzer::generated::Impl, Rc<Seen>);

impl HozoAnalyzerOps for Analyzer {
    fn analyze(
        &self,
        files: &Vec<SourceFile>,
        vocabulary: &Vec<SourceFile>,
        projects: &Vec<ProjectFiles>,
    ) -> Result<Analysis, Error> {
        self.0.analyze(files, vocabulary, projects)
    }

    fn references(
        &self,
        files: &Vec<SourceFile>,
        vocabulary: &Vec<SourceFile>,
    ) -> Result<Vec<Reference>, Error> {
        self.0.references(files, vocabulary)
    }

    fn outline(&self, file: &SourceFile) -> Result<Vec<Symbol>, Error> {
        self.0.outline(file)
    }

    fn view(
        &self,
        program: &Program,
        namespaces: &NamespaceConfigs,
        output: &Output,
    ) -> Result<OutputView, Error> {
        let view = self.0.view(program, namespaces, output)?;
        self.1.views.borrow_mut().push(view.clone());
        Ok(view)
    }
}

struct Host(Rc<Seen>);

impl HozoPluginHostOps for Host {
    fn covered(&self, _: &Vec<Query>) -> Result<Covered, Error> {
        Ok(Covered {
            answers: Vec::new(),
            diagnostics: Vec::new(),
        })
    }

    fn ask(
        &self,
        _: &Vec<Plugin>,
        spec: &Spec,
        _: &Vec<Order>,
        _: &Vec<String>,
    ) -> Result<Outcome, Error> {
        *self.0.spec.borrow_mut() = Some(spec.clone());
        Ok(Outcome {
            answers: Vec::new(),
            diagnostics: Vec::new(),
        })
    }
}

fn main() {
    let seen = Rc::new(Seen::default());
    let cwd = std::env::current_dir().expect("作業ディレクトリ");
    let env = |name: &str| std::env::var(name).ok();
    let args = ["build".to_string(), "--no-emit".to_string()];
    let code = hozoc::run(
        &cwd,
        hozoc::Tools {
            analyzer: Rc::new(Analyzer(hozo_analyzer::ops(), seen.clone())),
            linter: Rc::new(hozo_lint::ops()),
            host: Rc::new(Host(seen.clone())),
            channel: hozoc::Channel {
                input: Box::new(std::io::empty()),
                output: Box::new(std::io::sink()),
            },
        },
        &args,
        &env,
        &mut std::io::stderr(),
        &mut std::io::stderr(),
    );
    let Some(spec) = seen.spec.borrow_mut().take() else {
        std::process::exit(if code == 0 { 70 } else { code });
    };
    let spec = hozo_runtime::json::to_string(&spec).expect("spec の JSON");
    let views = hozo_runtime::json::to_string(&*seen.views.borrow()).expect("views の JSON");
    println!("{{\"spec\":{spec},\"views\":{views}}}");
    std::process::exit(code);
}
