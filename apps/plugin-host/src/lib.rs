//! プラグインの実行: 要求を渡し、終わり方と応答の形を確かめ、応答を診断にする。

use std::rc::Rc;

use generated::{Answer, BodiesState, Ended, Order, Plugin};
use hozo_common::generated::{Diagnostic, Severity};
use hozo_ir::generated::{Program, Spec};
use hozo_ir::plugin::{
    CoverageRequest, CoverageResponse, EmitRequest, EmitResponse, ReadRequest, ReadResponse,
};
use hozo_runtime::Error;

mod findings;
#[rustfmt::skip]
pub mod generated;
mod readers;
mod response;

/// 葉と、分類の述語の実装。
pub struct PluginHost;

impl generated::Leaves for PluginHost {
    fn breakage(&self, ended: &Ended) -> Result<String, Error> {
        Ok(response::breakage(ended))
    }
    fn refusal(&self, plugin: &Plugin, ended: &Ended) -> Result<Diagnostic, Error> {
        response::refusal(plugin, ended)
    }
    fn readers(&self, program: &Program, plugins: &Vec<Plugin>) -> Result<Vec<Plugin>, Error> {
        Ok(readers::readers(program, plugins))
    }
    fn read_request(&self, spec: &Spec) -> Result<String, Error> {
        let request = ReadRequest {
            protocol: spec.version.clone(),
            spec: spec.clone(),
        };
        hozo_runtime::json::to_string(&request).map_err(Error::other)
    }
    fn read_response(&self, plugin: &Plugin, ended: &Ended) -> Result<ReadResponse, Error> {
        response::consulted(plugin, ended)
    }
    fn read_findings(
        &self,
        plugin: &Plugin,
        response: &ReadResponse,
        program: &Program,
        files: &Vec<String>,
    ) -> Result<Vec<Diagnostic>, Error> {
        Ok(findings::read(plugin, response, program, files))
    }
    fn emit_request(&self, request: &EmitRequest) -> Result<String, Error> {
        hozo_runtime::json::to_string(request).map_err(Error::other)
    }
    fn emit_response(&self, order: &Order, ended: &Ended) -> Result<EmitResponse, Error> {
        response::emitted(order, ended)
    }
    fn coverage_request(&self, request: &CoverageRequest) -> Result<String, Error> {
        hozo_runtime::json::to_string(request).map_err(Error::other)
    }
    fn coverage_response(&self, plugin: &Plugin, ended: &Ended) -> Result<CoverageResponse, Error> {
        response::covered(plugin, ended)
    }
    fn emit_findings(
        &self,
        answer: &Answer,
        files: &Vec<String>,
    ) -> Result<Vec<Diagnostic>, Error> {
        Ok(findings::emit(answer, files))
    }
    fn distinct(
        &self,
        earlier: &Vec<Diagnostic>,
        later: &Vec<Diagnostic>,
    ) -> Result<Vec<Diagnostic>, Error> {
        Ok(findings::distinct(earlier, later))
    }
}

impl generated::EndingCases for PluginHost {
    fn answered(&self, v: &Ended) -> Result<bool, Error> {
        Ok(v.code == Some(0))
    }
    fn refused(&self, v: &Ended) -> Result<bool, Error> {
        Ok(v.code == Some(2))
    }
    fn broken(&self, v: &Ended) -> Result<bool, Error> {
        Ok(!matches!(v.code, Some(0 | 2)))
    }
}

impl generated::ConsultationCases for PluginHost {
    fn rejected(&self, v: &Vec<Diagnostic>) -> Result<bool, Error> {
        Ok(v.iter().any(|each| each.severity == Severity::Error))
    }
    fn accepted(&self, v: &Vec<Diagnostic>) -> Result<bool, Error> {
        Ok(v.iter().all(|each| each.severity != Severity::Error))
    }
}

/// 葉の実装と、プラグインの WASM を動かす `bodies` を持たせた、この名前空間の op。
pub fn ops(bodies: Rc<dyn BodiesState>) -> generated::Impl {
    generated::Impl::new(
        Rc::new(PluginHost),
        bodies,
        Rc::new(PluginHost),
        Rc::new(PluginHost),
    )
}
