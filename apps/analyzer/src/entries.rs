//! 出力の、入口の op ごとの、求めるケース（ANALYZER_REQ107）。

mod unit;
mod walker;
mod walker_2;
mod walker_3;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use hozo_ir::generated::{
    ArmBody, Atom, Call, Callee, Classify, DecidedBy, Decl, Decorator, EffectRef, Entry,
    EntrySource, EntrySourceKind, EntryStep, EntryStepVerb, EntryTargetKind, Expr, Match, MatchArm,
    MatchSubject, NamespaceConfig, NamespaceConfigs, Op, Program, Statement, ThrowBody, Type,
};

use crate::bodies::{name_of, standard_cases};
use crate::generated::Output;

use unit::*;
use walker_3::*;

pub(crate) fn entries(
    program: &Program,
    namespaces: &NamespaceConfigs,
    output: &Output,
) -> Vec<Entry> {
    let mut decls: HashMap<&str, (&str, &Decl)> = HashMap::new();
    for namespace in &program.namespaces {
        for decl in &namespace.decls {
            let name = name_of(decl);
            decls
                .entry(name.as_str())
                .or_insert((&namespace.name, decl));
        }
    }
    let mut entries = Vec::new();
    let viewed = program
        .namespaces
        .iter()
        .filter(|namespace| namespace.name == output.viewer);
    for decl in viewed.flat_map(|namespace| &namespace.decls) {
        let Decl::Op(op) = decl else { continue };
        let walker = Walker {
            decls: &decls,
            namespaces,
            output,
            frames: Vec::new(),
            found: Vec::new(),
            index: HashMap::new(),
            caught: Vec::new(),
            walking: HashSet::new(),
            blocked: String::new(),
            capture: None,
            catches: Vec::new(),
        };
        if output.files.contains(&op.span.file) && walker.is_entry(op) {
            entries.push(entry(walker, op));
        }
    }
    entries
}
