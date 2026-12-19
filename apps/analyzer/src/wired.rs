//! 段 3（`wired`）: op・例外・`decorator fn` の配線本体を読み、構文木に組み込む。

use std::rc::Rc;

use hozo_common::generated::Position;
use hozo_runtime::Error;

use crate::ambient::hozo::analyzer::{DecoratorDecl, Tree};
use crate::generated::{ParseError, WiredCalls};
use crate::headed::{Headed, HeadedFile};
use crate::valid::{Calling, Code};
use crate::wiring::wiring_body;

/// 段 3 の結果（`Wired`）。
#[derive(Debug, Clone)]
pub struct Wired {
    pub(crate) headed: Headed,
    pub(crate) files: Rc<[WiredFile]>,
}

#[derive(Debug)]
pub(crate) struct WiredFile {
    pub(crate) path: String,
    pub(crate) trees: Vec<Placed>,
    pub(crate) mistakes: Vec<ParseError>,
}

#[derive(Debug)]
pub(crate) struct Placed {
    pub(crate) namespace: String,
    /// 説明のコメントを除く、最初の字句の始まり。
    pub(crate) start: Position,
    pub(crate) tree: Tree,
}

fn wired_file(calls: &dyn WiredCalls, file: &HeadedFile) -> Result<WiredFile, Error> {
    let ask = |code: &Code| calls.valid_body(code);
    let mut judge = Calling::new(&file.path, &ask);
    let mut trees = Vec::new();
    for pending in &file.declarations {
        let mut tree = pending.tree.clone();
        if let Some(chunk) = &pending.body {
            let block = wiring_body(chunk, &mut judge);
            match &mut tree {
                Tree::Op(op) => op.body = block,
                Tree::Exception(exception) => exception.body = block,
                Tree::Decorator(DecoratorDecl::Fn(decorator)) => decorator.body = block,
                _ => {}
            }
        }
        trees.push(Placed {
            namespace: pending.namespace.clone(),
            start: pending.start.clone(),
            tree,
        });
    }
    if let Some(error) = judge.error {
        return Err(error);
    }
    Ok(WiredFile {
        path: file.path.clone(),
        trees,
        mistakes: judge.mistakes,
    })
}

pub(crate) fn wired(calls: &dyn WiredCalls, headed: &Headed) -> Result<Wired, Error> {
    Ok(Wired {
        headed: headed.clone(),
        files: headed
            .files
            .iter()
            .map(|file| wired_file(calls, file))
            .collect::<Result<_, _>>()?,
    })
}
