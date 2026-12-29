//! 要求ごとのケース（番号の範囲でファイルを分ける）と、その補助。

mod program;
mod req001;
mod req002_004;
mod req005_006;
mod req008;
mod req013;
mod req014_015;
mod req016_018;
mod req019_020;
mod req021_022;
mod req023_026;
mod req027_029;
mod req030_036;
mod req037_042;
mod req043_045;
mod req046_054;
mod req055_058;
mod req059_061;
mod req062_063;
mod req064_065;
mod req066_068;
mod req069_073;
mod req074_085;
mod req086_098;
mod req099_104;
mod req105_111;
mod said;
mod trees;
mod wants;

use crate::common::{no_range, shown, unranged};
use hozo_analyzer::ambient::hozo::analyzer::{ShapedType, TypeExpr, TypePrefix};
use hozo_analyzer::generated::rust_design::{run_requirements, Requirements};
use hozo_analyzer::generated::{
    Analysis, Declared, Output, ProjectFiles, Reference, Symbol, Token, Tree, Viewed,
};
use hozo_common::generated::{Diagnostic, Position, Range, Severity, SourceFile};
use hozo_ir::generated::{
    Ambient, AnyCases, AnyOf, AnyParam, Application, Arg, ArgValue, ArmRef, ArrayType, Bind,
    BindTarget, BooleanLiteral, BuiltinTarget, Callee, Carried, CarriedCall, CarriedCalls,
    CarriedFrom, CaseKind, CaseSet, CaseType, CaseTyping, CatchMode, CatchesClause, Classify,
    ClassifyCase, ClassifySubject, CoreName, CoreType, DecidedBy, Decl, Decorator, DecoratorTarget,
    DirectEffect, DirectRead, Doc, DocParam, DocThrows, Effect, EffectCallee, EffectOn, EffectRef,
    EffectState, EffectTarget, Exception, ExceptionSubject, Field, FloatLiteral, Inferred,
    IntLiteral, ListedCases, Literal, LiteralType, LiteralValue, Model, ModelExtends, ModelIndex,
    NamedEffect, NamedRead, Namespace, NarrowBy, NeverType, Op, OpCallee, OpParam, OpSubject,
    Operation, OptionalType, Param, ParamType, Pos, Program, Read, ReadCallee, ReadRef, RefType,
    Relation, RelationKind, RowTransition, Scalar, Signature, SignatureRelation, Span, State,
    StateShape, StatesSubject, StringLiteral, SuccessEffect, ThrowsClause, TransitionTarget, Type,
    TypeParam, TypeSubject, Union, UnionArm, UnionMember, UnionVariant,
};
use hozo_ir::generated::{
    ArmBody, Atom, Call, CallArg, Entry, EntrySource, EntryStepVerb, Expr, Match, MatchSubject,
    NamespaceConfig, NamespaceConfigs, Seams, Statement, ThrowBody, TranspilerOptions,
};
use hozo_runtime::testing::Suite;

use program::*;
use said::*;
use wants::*;

struct Analyzer;

/// 要求 `$req` のケースを、ファイル `$module` の同じ名前の関数に任せる。
macro_rules! delegated {
    ($($module:ident: $($req:ident),+;)+) => {
        impl Requirements for Analyzer {
            $($(fn $req(&self, t: &mut Suite) {
                $module::$req(t);
            })+)+
        }
    };
}

delegated! {
    req001: analyzer_req1;
    req002_004: analyzer_req2, analyzer_req3, analyzer_req4;
    req005_006: analyzer_req5, analyzer_req6;
    req008: analyzer_req8;
    req013: analyzer_req13;
    req014_015: analyzer_req14, analyzer_req15;
    req016_018: analyzer_req16, analyzer_req17, analyzer_req18;
    req019_020: analyzer_req19, analyzer_req20;
    req021_022: analyzer_req21, analyzer_req22;
    req023_026: analyzer_req23, analyzer_req25, analyzer_req26;
    req027_029: analyzer_req27, analyzer_req28, analyzer_req29;
    req030_036: analyzer_req30, analyzer_req31, analyzer_req32, analyzer_req33, analyzer_req34, analyzer_req35, analyzer_req36;
    req037_042: analyzer_req37, analyzer_req38, analyzer_req39, analyzer_req40, analyzer_req41, analyzer_req42;
    req043_045: analyzer_req43, analyzer_req44, analyzer_req45;
    req046_054: analyzer_req46, analyzer_req47, analyzer_req48, analyzer_req49, analyzer_req50, analyzer_req51, analyzer_req52, analyzer_req53, analyzer_req54;
    req055_058: analyzer_req55, analyzer_req56, analyzer_req57, analyzer_req58;
    req059_061: analyzer_req59, analyzer_req60, analyzer_req61;
    req062_063: analyzer_req62, analyzer_req63;
    req064_065: analyzer_req64, analyzer_req65;
    req066_068: analyzer_req66, analyzer_req67, analyzer_req68;
    req069_073: analyzer_req69, analyzer_req70, analyzer_req71, analyzer_req72, analyzer_req73;
    req074_085: analyzer_req74, analyzer_req75, analyzer_req76, analyzer_req77, analyzer_req78, analyzer_req79, analyzer_req80, analyzer_req81, analyzer_req82, analyzer_req83, analyzer_req84, analyzer_req85;
    req086_098: analyzer_req86, analyzer_req87, analyzer_req88, analyzer_req89, analyzer_req90, analyzer_req91, analyzer_req92, analyzer_req93, analyzer_req94, analyzer_req95, analyzer_req96, analyzer_req97, analyzer_req98;
    req099_104: analyzer_req99, analyzer_req100, analyzer_req101, analyzer_req102, analyzer_req103, analyzer_req104;
    req105_111: analyzer_req105, analyzer_req106, analyzer_req107, analyzer_req108, analyzer_req109, analyzer_req110, analyzer_req111;
}

#[test]
fn requirements() {
    run_requirements(&Analyzer);
}
