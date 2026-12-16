//! 段 3（葉 `wired`）: 段 2 が木にした宣言の、配線の本体（op、例外、`decorator fn` の本体）を読み（[`wiring_body`]）、木に入れる。

use std::rc::Rc;

use crate::ambient::hozo::analyzer::{DecoratorDecl, Tree};
use crate::generated::Mistake;
use crate::headed::{Headed, HeadedFile};
use crate::message::mistake;
use crate::wiring::wiring_body;

/// 段 3 の結果（`spec/analyzer.hozo` の `ambient` の型 `Wired`）: 段 2 の結果と、ファイルごとの、配線の本体まで読んだ宣言の木と、
/// 配線の本体の中の誤り。
#[derive(Debug, Clone)]
pub struct Wired {
    pub(crate) headed: Headed,
    pub(crate) files: Rc<[WiredFile]>,
}

/// ファイル一つを、段 3 で読んだもの。
#[derive(Debug)]
pub(crate) struct WiredFile {
    pub(crate) path: String,
    /// 宣言の木。並びは、段 2 の `HeadedFile.declarations` と同じ
    pub(crate) trees: Vec<Placed>,
    /// 配線の本体の中の、単位ごとの誤り。書いた順
    pub(crate) mistakes: Vec<Mistake>,
}

/// 宣言の木一つと、その宣言のある名前空間。
#[derive(Debug)]
pub(crate) struct Placed {
    /// 名前空間の名前（`Scope.name`）
    pub(crate) namespace: String,
    pub(crate) tree: Tree,
}

/// ファイル一つを、段 3 で読む。
fn wired_file(file: &HeadedFile) -> WiredFile {
    let mut mistakes = Vec::new();
    let mut trees = Vec::new();
    for pending in &file.declarations {
        let mut tree = pending.tree.clone();
        if let Some(chunk) = &pending.body {
            let (block, failures) = wiring_body(chunk);
            mistakes.extend(
                failures
                    .into_iter()
                    .map(|failure| mistake(&file.path, failure)),
            );
            match &mut tree {
                Tree::Op(op) => op.body = block,
                Tree::Exception(exception) => exception.body = block,
                Tree::Decorator(DecoratorDecl::Fn(decorator)) => decorator.body = block,
                _ => {}
            }
        }
        trees.push(Placed {
            namespace: pending.namespace.clone(),
            tree,
        });
    }
    WiredFile {
        path: file.path.clone(),
        trees,
        mistakes,
    }
}

/// 葉 `wired`。
pub(crate) fn wired(headed: &Headed) -> Wired {
    Wired {
        headed: headed.clone(),
        files: headed.files.iter().map(wired_file).collect(),
    }
}
