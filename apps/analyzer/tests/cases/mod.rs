//! 要求ごとのケース（要求一つを一ファイルに）と、その補助。

mod codes;
mod decls;
mod flows;
mod marks;
mod placed;
mod program;
mod references;
mod req001;
mod req002;
mod req003;
mod req004;
mod req005;
mod req006;
mod req008;
mod req013;
mod req014;
mod req015;
mod req016;
mod req017;
mod req018;
mod req019;
mod req020;
mod req021;
mod req022;
mod req023;
mod req025;
mod req026;
mod req027;
mod req028;
mod req029;
mod req030;
mod req031;
mod req032;
mod req033;
mod req034;
mod req035;
mod req036;
mod req037;
mod req038;
mod req039;
mod req040;
mod req041;
mod req042;
mod req043;
mod req044;
mod req045;
mod req046;
mod req047;
mod req048;
mod req049;
mod req050;
mod req051;
mod req052;
mod req053;
mod req054;
mod req055;
mod req056;
mod req057;
mod req058;
mod req059;
mod req060;
mod req061;
mod req062;
mod req063;
mod req064;
mod req065;
mod req066;
mod req067;
mod req068;
mod req069;
mod req070;
mod req071;
mod req072;
mod req073;
mod req074;
mod req075;
mod req076;
mod req077;
mod req078;
mod req079;
mod req080;
mod req081;
mod req082;
mod req083;
mod req084;
mod req085;
mod req086;
mod req087;
mod req088;
mod req089;
mod req090;
mod req091;
mod req092;
mod req093;
mod req094;
mod req095;
mod req096;
mod req097;
mod req098;
mod req099;
mod req100;
mod req101;
mod req102;
mod req103;
mod req104;
mod req105;
mod req106;
mod req107;
mod req108;
mod req109;
mod req110;
mod req111;
mod req112;
mod runs;
mod said;
mod shapes;
mod trees;
mod typed;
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

use codes::*;
use decls::*;
use flows::*;
use marks::*;
use placed::*;
use program::*;
use references::*;
use runs::*;
use said::*;
use shapes::*;
use typed::*;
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
    req002: analyzer_req2;
    req003: analyzer_req3;
    req004: analyzer_req4;
    req005: analyzer_req5;
    req006: analyzer_req6;
    req008: analyzer_req8;
    req013: analyzer_req13;
    req014: analyzer_req14;
    req015: analyzer_req15;
    req016: analyzer_req16;
    req017: analyzer_req17;
    req018: analyzer_req18;
    req019: analyzer_req19;
    req020: analyzer_req20;
    req021: analyzer_req21;
    req022: analyzer_req22;
    req023: analyzer_req23;
    req025: analyzer_req25;
    req026: analyzer_req26;
    req027: analyzer_req27;
    req028: analyzer_req28;
    req029: analyzer_req29;
    req030: analyzer_req30;
    req031: analyzer_req31;
    req032: analyzer_req32;
    req033: analyzer_req33;
    req034: analyzer_req34;
    req035: analyzer_req35;
    req036: analyzer_req36;
    req037: analyzer_req37;
    req038: analyzer_req38;
    req039: analyzer_req39;
    req040: analyzer_req40;
    req041: analyzer_req41;
    req042: analyzer_req42;
    req043: analyzer_req43;
    req044: analyzer_req44;
    req045: analyzer_req45;
    req046: analyzer_req46;
    req047: analyzer_req47;
    req048: analyzer_req48;
    req049: analyzer_req49;
    req050: analyzer_req50;
    req051: analyzer_req51;
    req052: analyzer_req52;
    req053: analyzer_req53;
    req054: analyzer_req54;
    req055: analyzer_req55;
    req056: analyzer_req56;
    req057: analyzer_req57;
    req058: analyzer_req58;
    req059: analyzer_req59;
    req060: analyzer_req60;
    req061: analyzer_req61;
    req062: analyzer_req62;
    req063: analyzer_req63;
    req064: analyzer_req64;
    req065: analyzer_req65;
    req066: analyzer_req66;
    req067: analyzer_req67;
    req068: analyzer_req68;
    req069: analyzer_req69;
    req070: analyzer_req70;
    req071: analyzer_req71;
    req072: analyzer_req72;
    req073: analyzer_req73;
    req074: analyzer_req74;
    req075: analyzer_req75;
    req076: analyzer_req76;
    req077: analyzer_req77;
    req078: analyzer_req78;
    req079: analyzer_req79;
    req080: analyzer_req80;
    req081: analyzer_req81;
    req082: analyzer_req82;
    req083: analyzer_req83;
    req084: analyzer_req84;
    req085: analyzer_req85;
    req086: analyzer_req86;
    req087: analyzer_req87;
    req088: analyzer_req88;
    req089: analyzer_req89;
    req090: analyzer_req90;
    req091: analyzer_req91;
    req092: analyzer_req92;
    req093: analyzer_req93;
    req094: analyzer_req94;
    req095: analyzer_req95;
    req096: analyzer_req96;
    req097: analyzer_req97;
    req098: analyzer_req98;
    req099: analyzer_req99;
    req100: analyzer_req100;
    req101: analyzer_req101;
    req102: analyzer_req102;
    req103: analyzer_req103;
    req104: analyzer_req104;
    req105: analyzer_req105;
    req106: analyzer_req106;
    req107: analyzer_req107;
    req108: analyzer_req108;
    req109: analyzer_req109;
    req110: analyzer_req110;
    req111: analyzer_req111;
    req112: analyzer_req112;
}

#[test]
fn requirements() {
    run_requirements(&Analyzer);
}
