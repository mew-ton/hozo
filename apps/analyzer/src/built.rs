//! IR の組み立て（ANALYZER_REQ27・ANALYZER_REQ28・ANALYZER_REQ40・ANALYZER_REQ52）と、scalar の元の判定（ANALYZER_REQ29）。model は [`crate::models`]。

mod state;
mod valid_never_ops;
mod valid_scalar_bases;
mod version;

use std::collections::{HashMap, HashSet};

use hozo_common::generated::{Position, Range};
use hozo_ir::generated::{
    Ambient, ArrayType, BooleanLiteral, CaseType, CoreName, CoreType, Decl, DecoratorTarget,
    FloatLiteral, IntLiteral, Literal, LiteralType, Namespace, NamespaceConfigs, OpParam,
    OptionalType, Pos, Program, Project, RefType, Scalar, Span, State, StateShape, StringLiteral,
    Type,
};
use hozo_runtime::Error;

use crate::ambient::hozo::analyzer::{
    AmbientDecl, Clause, OpDecl, Param, ScalarDecl, StateDecl, Tree, TypeExpr, TypePrefix,
};
use crate::applied::{self, applied, Site};
use crate::arguments;
use crate::binds::Binding;
use crate::bodies;
use crate::carried;
use crate::classifies;
use crate::comments;
use crate::decorators;
use crate::docs::{described, doc_of};
use crate::effects::{self, MISSING_CLASSIFY};
use crate::exceptions;
use crate::generated::{
    BuiltCalls, ParseError, Reference, ResolvedCalls, Rule, Token, ValidAppliedNamesCalls,
    ValidAppliedValuesCalls, ValidCommentTagsCalls, ValidPlacedValuesCalls, ValidRelationsCalls,
};
use crate::headed::{Entry, Sort};
use crate::lexeme::elements;
use crate::literal::unquoted;
use crate::message::error;
use crate::models;
use crate::names::Names;
use crate::ops;
use crate::reads;
use crate::resolve::{bare, Lookup, Place};
use crate::signed;
use crate::unions;

pub(crate) use state::*;
pub(crate) use valid_never_ops::*;
pub(crate) use valid_scalar_bases::*;
pub(crate) use version::*;
