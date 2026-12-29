//! `Requirement.ANALYZER_REQ78` のケース。

use super::*;

pub(super) fn analyzer_req78(t: &mut Suite) {
    t.case(
            "ambient の型を書けない位置は TYPE_REQ24（位置は、型の式の最初の字句）: model のフィールド、`override`、インデックスの値、その場で書いた model のフィールド、state、union のアーム、例外の引数、型の式一つの classify の対象。`?`、`[]`、`list`、`on` の中も。op の引数と戻り値、ambient の値、デコレータの引数、op を対象にした classify、代わりを含む型、同じ名前の、前の宣言が `ambient` の scalar でない名前は、診断にしない",
            || {
                assert_eq!(marked("namespace a {\n  ambient scalar Tree;\n  ambient scalar Leaf extends Tree;\n  scalar S extends string;\n  model M { id: string; t: Tree; o: Tree?; l: list<Tree?>; s: S; n: Nope; }\n  model I { [k: string]: Leaf; }\n  model D extends M { override t: Leaf; }\n  model C { c: Tree on KT.A; }\n  classify KT of Tree { A; B; }\n  classify KL of Tree[] { A; B; }\n  fn g(): Tree;\n  classify KG of g { A; B; }\n  state s1: list<Tree>;\n  state s2: Tree?;\n  state s3: list<M>;\n  union U { A: Tree; B: { t: Tree[]; }; C: M; }\n  exception E(t: Tree, m: M);\n  fn h(t: Tree, ts: Tree[]): Tree?;\n  ambient root: Tree;\n  decorator fn d(t: Tree);\n  scalar Dup extends string;\n  ambient scalar Dup;\n  model X { d: Dup; }\n  model Dup2 { id: string; }\n  ambient scalar Dup2;\n  model Y { d: Dup2; }\n}\n"), marks(&[("RES_REQ6", "Dup"), ("RES_REQ6", "Dup2"), ("RES_REQ1", "Nope"), ("TYPE_REQ24", "Tree"), ("TYPE_REQ24", "Tree"), ("TYPE_REQ24", "list"), ("TYPE_REQ24", "Leaf"), ("TYPE_REQ24", "Leaf"), ("TYPE_REQ24", "Tree"), ("TYPE_REQ24", "Tree"), ("TYPE_REQ24", "Tree"), ("TYPE_REQ24", "list"), ("TYPE_REQ24", "Tree"), ("TYPE_REQ24", "Tree"), ("TYPE_REQ24", "Tree"), ("TYPE_REQ24", "Tree")]));
            },
        );
}
