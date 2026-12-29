//! `Requirement.ANALYZER_REQ108` のケース。

use super::*;

pub(super) fn analyzer_req108(t: &mut Suite) {
    t.case("viewer、config、files は、output のもの。ほかは、viewed と entries の返したもの", || {
            const SPEC: &str = "namespace a {\n  exception E;\n  @entry decorator fn route();\n  export model Tok { v: string; }\n  model Wrap { tok: Tok; n: int; }\n  state cur: single<Tok>;\n  bind cur to a.*;\n  @route\n  export fn run(w: Wrap): void throws E;\n}\n";
            let program = ir(SPEC);
            let config = NamespaceConfig {
                index: 1,
                language: "go".to_string(),
                base: "t".to_string(),
                out: "gen".to_string(),
                dir: String::new(),
                transpilers: vec!["t".to_string()],
                options: TranspilerOptions(Default::default()),
                seams: Seams(Default::default()),
                language_options: TranspilerOptions(Default::default()),
            };
            let namespaces = NamespaceConfigs([("a".to_string(), vec![config.clone()])].into());
            let output = Output {
                viewer: "a".to_string(),
                config,
                files: vec![PATH.to_string()],
            };
            let got = hozo_analyzer::ops().view(&program, &namespaces, &output).unwrap();
            let viewed = hozo_analyzer::ops().viewed(&program, &output.viewer).unwrap();
            let entries = hozo_analyzer::ops().entries(&program, &namespaces, &output).unwrap();
            assert_eq!((&got.viewer, &got.config, &got.files), (&output.viewer, &output.config, &output.files));
            assert_eq!(got.synthesized.len(), 1);
            assert_eq!((&got.ops, &got.synthesized), (&viewed.ops, &viewed.synthesized));
            assert_eq!(entries.len(), 1);
            assert_eq!(got.entries, entries);
        });
}
