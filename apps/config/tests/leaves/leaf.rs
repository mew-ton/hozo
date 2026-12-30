use super::*;

impl LeafCases for Cases {
    fn unsupported_by(&self) -> &dyn UnsupportedByCases {
        self
    }
    fn sole_base(&self) -> &dyn SoleBaseCases {
        self
    }
    fn settled(&self) -> &dyn SettledCases {
        self
    }
    fn launchable(&self) -> &dyn LaunchableCases {
        self
    }
    fn homes(&self) -> &dyn HomesCases {
        self
    }
    fn homeless(&self) -> &dyn HomelessCases {
        self
    }
    fn homeless_message(&self) -> &dyn HomelessMessageCases {
        self
    }
    fn interpreted_by(&self) -> &dyn InterpretedByCases {
        self
    }
    fn unmatched_scope_message(&self) -> &dyn UnmatchedScopeMessageCases {
        self
    }
    fn absent_namespaces(&self) -> &dyn AbsentNamespacesCases {
        self
    }
    fn absent_namespace_message(&self) -> &dyn AbsentNamespaceMessageCases {
        self
    }
    fn lacking_message(&self) -> &dyn LackingMessageCases {
        self
    }
    fn outside_message(&self) -> &dyn OutsideMessageCases {
        self
    }
    fn doubled_message(&self) -> &dyn DoubledMessageCases {
        self
    }
    fn transpiler_names(&self) -> &dyn TranspilerNamesCases {
        self
    }
    fn stray_options(&self) -> &dyn StrayOptionsCases {
        self
    }
    fn idle_options(&self) -> &dyn IdleOptionsCases {
        self
    }
    fn stray_option_message(&self) -> &dyn StrayOptionMessageCases {
        self
    }
    fn idle_option_message(&self) -> &dyn IdleOptionMessageCases {
        self
    }
    fn overlaps(&self) -> &dyn OverlapsCases {
        self
    }
    fn overlap_message(&self) -> &dyn OverlapMessageCases {
        self
    }
    fn resolved(&self) -> &dyn ResolvedCases {
        self
    }
    fn shared_seams(&self) -> &dyn SharedSeamsCases {
        self
    }
    fn unprovided_message(&self) -> &dyn UnprovidedMessageCases {
        self
    }
    fn contested_message(&self) -> &dyn ContestedMessageCases {
        self
    }
    fn mixed_message(&self) -> &dyn MixedMessageCases {
        self
    }
    fn unlisted_message(&self) -> &dyn UnlistedMessageCases {
        self
    }
    fn ambiguous_message(&self) -> &dyn AmbiguousMessageCases {
        self
    }
    fn uninstalled_message(&self) -> &dyn UninstalledMessageCases {
        self
    }
    fn bases_message(&self) -> &dyn BasesMessageCases {
        self
    }
    fn shared_seam_message(&self) -> &dyn SharedSeamMessageCases {
        self
    }
    fn load(&self) -> &dyn LoadCases {
        self
    }
    fn nearest(&self) -> &dyn NearestCases {
        self
    }
    fn manifest(&self) -> &dyn ManifestCases {
        self
    }
    fn unreadable_message(&self) -> &dyn UnreadableMessageCases {
        self
    }
    fn straying_message(&self) -> &dyn StrayingMessageCases {
        self
    }
    fn mismatched(&self) -> &dyn MismatchedCases {
        self
    }
    fn mismatched_message(&self) -> &dyn MismatchedMessageCases {
        self
    }
    fn manifest_path(&self) -> &dyn ManifestPathCases {
        self
    }
    fn commanded_message(&self) -> &dyn CommandedMessageCases {
        self
    }
    fn outdated_message(&self) -> &dyn OutdatedMessageCases {
        self
    }
    fn misnamed_message(&self) -> &dyn MisnamedMessageCases {
        self
    }
    fn used(&self) -> &dyn UsedCases {
        self
    }
    fn required(&self) -> &dyn RequiredCases {
        self
    }
    fn plugin(&self) -> &dyn PluginCases {
        self
    }
    fn named_message(&self) -> &dyn NamedMessageCases {
        self
    }
    fn repeated_message(&self) -> &dyn RepeatedMessageCases {
        self
    }
    fn repeated(&self) -> &dyn RepeatedCases {
        self
    }
    fn distinct(&self) -> &dyn DistinctCases {
        self
    }
    fn unread(&self) -> &dyn UnreadCases {
        self
    }
    fn unread_message(&self) -> &dyn UnreadMessageCases {
        self
    }
    fn unmatched(&self) -> &dyn UnmatchedCases {
        self
    }
    fn unmatched_message(&self) -> &dyn UnmatchedMessageCases {
        self
    }
    fn absent_message(&self) -> &dyn AbsentMessageCases {
        self
    }
    fn rings(&self) -> &dyn RingsCases {
        self
    }
    fn faulty(&self) -> &dyn FaultyCases {
        self
    }
    fn blocked(&self) -> &dyn BlockedCases {
        self
    }
    fn newly_blocked(&self) -> &dyn NewlyBlockedCases {
        self
    }
    fn readable(&self) -> &dyn ReadableCases {
        self
    }
    fn ring_message(&self) -> &dyn RingMessageCases {
        self
    }
    fn blocked_message(&self) -> &dyn BlockedMessageCases {
        self
    }
    fn once(&self) -> &dyn OnceCases {
        self
    }
    fn files_of(&self) -> &dyn FilesOfCases {
        self
    }
    fn in_path_order(&self) -> &dyn InPathOrderCases {
        self
    }
}

#[test]
fn leaves() {
    run_leaves(&Config, &Cases);
}

impl NamedExamples for Cases {
    fn silent(&self) -> Option<Manifest> {
        Some(go_http_server())
    }
    fn supplying(&self) -> Option<Manifest> {
        Some(http())
    }
}

#[test]
fn named() {
    run_named(&Config, &Cases);
}

impl WrittenExamples for Cases {
    fn commanded(&self) -> SourceFile {
        let content = "command = [\"old\"]\n[[transpiler]]\nrequires_vocabulary = [\"http\"]\n";
        source("plugins/old/hozo-plugin.toml", content)
    }
    fn outdated(&self) -> SourceFile {
        let content =
            "[[transpiler]]\nname = \"a\"\n[[transpiler]]\nrequires_vocabulary = [\"http\"]\n";
        source("plugins/old/hozo-plugin.toml", content)
    }
    fn current(&self) -> SourceFile {
        source("plugins/new/hozo-plugin.toml", "name = \"new\"\n")
    }
}

#[test]
fn written_examples() {
    run_written(&Config, &Cases);
}

impl TitledExamples for Cases {
    fn matching(&self) -> Manifest {
        plugin("web", &[], vec![])
    }
    fn misnamed(&self) -> Manifest {
        let mut misnamed = plugin("web", &[], vec![]);
        misnamed.name = "Web".to_string();
        misnamed
    }
}

#[test]
fn titled_examples() {
    run_titled(&Config, &Cases);
}

impl PathsExamples for Cases {
    fn confined(&self) -> Manifest {
        plugin("design", &["spec/prd.hozo", "spec/adr.hozo"], vec![])
    }
    fn straying(&self) -> Manifest {
        plugin("web", &["spec/web.hozo", "../outside.hozo"], vec![])
    }
}

#[test]
fn paths_examples() {
    run_paths(&Config, &Cases);
}

impl FilledExamples for Cases {
    fn complete(&self) -> Unit {
        unit(1, &["go"])
    }
    fn lacking(&self) -> Unit {
        unit(1, &[])
    }
}

impl PlacedExamples for Cases {
    fn inside(&self) -> Unit {
        placed("gen/a")
    }
    fn outside(&self) -> Unit {
        placed("../gen/a")
    }
}
