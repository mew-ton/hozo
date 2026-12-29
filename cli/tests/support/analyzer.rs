use super::*;

/// プラグインの実行（`hozo.plugin_host.ask`）に渡ったもの。
pub(crate) type Sent = (Vec<Plugin>, Spec, Vec<Order>, Vec<String>);

/// プラグインの実行（`hozo.plugin_host.ask`）が返すもの。
pub(crate) type Asked = hozo_plugin_host::generated::Outcome;

/// 解析のにせもの: `analyze` は、言われたものを返し、`view` は、ほんもの。
pub(crate) struct Analyzer {
    pub(crate) fake: HozoAnalyzerOpsFake,
}

impl HozoAnalyzerOps for Analyzer {
    fn analyze(
        &self,
        files: &Vec<SourceFile>,
        vocabulary: &Vec<SourceFile>,
        projects: &Vec<ProjectFiles>,
    ) -> Result<Analysis, hozo_runtime::Error> {
        self.fake.analyze(files, vocabulary, projects)
    }

    fn view(
        &self,
        program: &Program,
        namespaces: &NamespaceConfigs,
        output: &hozo_analyzer::generated::Output,
    ) -> Result<OutputView, hozo_runtime::Error> {
        hozo_analyzer::ops().view(program, namespaces, output)
    }

    fn outline(
        &self,
        file: &SourceFile,
    ) -> Result<Vec<hozo_analyzer::generated::Symbol>, hozo_runtime::Error> {
        hozo_analyzer::ops().outline(file)
    }

    fn references(
        &self,
        files: &Vec<SourceFile>,
        vocabulary: &Vec<SourceFile>,
    ) -> Result<Vec<hozo_analyzer::generated::Reference>, hozo_runtime::Error> {
        hozo_analyzer::ops().references(files, vocabulary)
    }
}

/// 一時のプロジェクト: 作業ディレクトリ `root` と、その親 `top`（作業ディレクトリの外に、ファイルを置くため）。捨てるときに、消す。
pub(crate) struct Project {
    pub(crate) top: PathBuf,
    pub(crate) root: PathBuf,
    /// 環境変数 `HOZO_PLUGIN_PATH` の値。
    pub(crate) plugin_path: RefCell<Option<String>>,
    /// 解析のにせものが返す IR の版。なければ、`ir_version()`。
    pub(crate) version: RefCell<Option<String>>,
    /// プラグインの実行のにせものが返すもの。
    pub(crate) asked: RefCell<Asked>,
    /// プラグインの実行のにせものが投げる例外。あれば、`asked` は、返さない。
    pub(crate) crashed: RefCell<Option<Crashed>>,
    /// プラグインの実行のにせものが投げる、応答の形の例外。
    pub(crate) malformed: RefCell<Option<MalformedOutput>>,
    /// プラグインの実行のにせもの（`hozo.plugin_host.covered`）が返すもの。
    pub(crate) covered: RefCell<Covered>,
    /// `hozo.plugin_host.covered` が投げる例外。あれば、`covered` は、返さない。
    pub(crate) uncovered: RefCell<Option<Crashed>>,
}
