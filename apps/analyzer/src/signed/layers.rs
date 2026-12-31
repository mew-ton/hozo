//! 呼び出しの層（ANALYZER_REQ112）。

use super::*;

impl<'a> Signing<'a> {
    /// 呼び出し `called` の層の、適用と、運ぶ宣言（書いた順）。
    pub(super) fn layers<'c>(&self, called: &'c Call) -> Vec<(&'c Application, &'a Decorator)> {
        let known: &'a Known = self.known;
        let layers = called.decorators.iter();
        let layers =
            layers.filter_map(|application| Some((application, known.layer(application)?)));
        layers.collect()
    }

    /// 本体の中に、層を持つ呼び出しがあるか。
    pub(super) fn layered(&self, op: &Op) -> bool {
        let mut found = false;
        if let Some(body) = &op.body {
            statements(&body.statements, &mut |seen| {
                if let Seen::Call(call) = seen {
                    found |= !self.layers(call).is_empty();
                }
            });
        }
        found
    }

    /// 名前空間 `space` に書いた呼び出しの、例外と効果。`inside` は、本体を辿っている層の、デコレータ。
    pub(super) fn call_outcome(
        &mut self,
        called: &Call,
        (space, inside): (&str, &[String]),
        proceed: &Outcome,
    ) -> Outcome {
        let mut found = self.callee_outcome(&called.callee, space, proceed);
        for (application, carrier) in self.layers(called).into_iter().rev() {
            let again = inside.contains(&carrier.name);
            let deeper = [inside, std::slice::from_ref(&carrier.name)].concat();
            let seen = (space, false, again);
            found = self.applied_outcome(application, carrier, seen, (&found, &deeper));
            let (_, effects) = brought(self.known, std::slice::from_ref(application));
            let callees: Vec<&Callee> = carrier.implicit_calls.iter().collect();
            let said = |_: &str| EffectState::Unknown;
            self.carries(&mut found, (&effects, &callees), space, &said);
        }
        found
    }

    /// 呼び出しの読む state。`inside` は、本体を辿っている層の、デコレータ。
    pub(super) fn call_reads(&mut self, called: &Call, inside: &[String]) -> Vec<String> {
        let mut found = self.callee_reads(&called.callee);
        for (application, carrier) in self.layers(called) {
            if let Some(body) = carrier.body.as_ref() {
                if !inside.contains(&carrier.name) {
                    let deeper = [inside, std::slice::from_ref(&carrier.name)].concat();
                    self.statement_reads(&body.statements, &mut found, &deeper);
                }
            }
            let (reads, _) = brought(self.known, std::slice::from_ref(application));
            self.listed_reads(&reads, &mut found);
            for callee in &carrier.implicit_calls {
                for state in self.callee_reads(callee) {
                    add(&mut found, &state);
                }
            }
        }
        found
    }
}
