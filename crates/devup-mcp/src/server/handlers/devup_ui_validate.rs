use super::*;
use crate::server::tools::UiValidateDetail;
#[path = "ui_validate_sources.rs"]
mod sources;
#[path = "ui_validate_scopes.rs"]
mod scopes;
#[path = "ui_validate_owner.rs"]
mod owner;
#[path = "ui_validate_runtime.rs"]
mod runtime;

#[tool_router(router = devup_ui_validate_router, vis = "pub(super)")]
impl DevupServer {
    #[tool(
        output_schema = permissive_object_output_schema()
    )]
    #[doc = include_str!("../text/devup-ui-validate.md")]
    pub(super) async fn devup_ui_validate(
        &self,
        Parameters(mut input): Parameters<UiValidateInput>,
    ) -> Result<CallToolResult, ErrorData> {
        use devup_mcp_devup_ui::ui_validate::check_bundle;
        use devup_mcp_devup_ui::ui_validate::theme_scopes::{bundle_scopes, validate_scoped};
        let invalid = |message: String| ErrorData::invalid_params(message, None);
        let paths_mode = !input.paths.is_empty();
        if paths_mode {
            if !input.tsx.is_empty() || input.files.is_some() {
                return Err(invalid("Supply paths or tsx/files, not both".into()));
            }
            let root = input.project_root.as_deref().ok_or_else(|| invalid("paths requires projectRoot".into()))?;
            input.files = Some(sources::read_paths(root, &input.paths).map_err(invalid)?);
        }
        // Neither source supplied. This used to validate the empty string and
        // answer `ok: true, okReason: "clean"` — which reads as "this code
        // passed" about code that was never sent. There is no verdict to give
        // here, so the call is refused instead of being given a passing one.
        if input.files.as_ref().is_none_or(|files| files.is_empty()) && input.tsx.trim().is_empty()
        {
            return Err(invalid(
                "Supply either tsx or files; neither was provided, so there is nothing to validate."
                    .into(),
            ));
        }
        let mut theme_lookup = if paths_mode {
            project_context::theme_for_validation(input.project_root.as_deref()).map_err(to_mcp_error)?
        } else if let Some(files) = &input.files {
            check_bundle(files).map_err(invalid)?;
            if !input.tsx.is_empty() {
                return Err(invalid("Supply either tsx or files, not both".into()));
            }
            // A bundle's themes are matched to its files below, per directory.
            project_context::ThemeLookup { theme: None, devup_json: None, guardrail: None }
        } else {
            project_context::theme_for_validation(input.project_root.as_deref())
                .map_err(to_mcp_error)?
        };
        // A single tsx is matched to the app that owns it: by where
        // sourceName says it is, else by finding the file in the project.
        let mut token_owner = None;
        if !paths_mode
            && input.files.is_none()
            && let Some(root) = input.project_root.as_deref()
        {
            let owned = owner::for_single_tsx(root, input.source_name.as_deref(), &input.tsx, theme_lookup).map_err(invalid)?;
            theme_lookup = owned.lookup;
            token_owner = owned.owner;
        }
        // Files are checked against the nearest devup.json above each of them,
        // so one call over a repository of several apps uses each app's theme.
        // `scoped_tokens`/`scoped_guardrail` say which files that left unchecked.
        let mut scoped_tokens = None;
        let mut scoped_guardrail = None;
        // Which theme names the tokens of each file, for designValues.
        let mut design_themes = std::collections::BTreeMap::new();
        let mut remember = |scopes: &[devup_mcp_devup_ui::ui_validate::theme_scopes::ThemeScope], fallback: &dyn Fn(&str) -> Option<devup_mcp_devup_ui::theme::ProjectTheme>| {
            if input.design_values.is_none() { return }
            for file in input.files.iter().flatten() {
                let own = scopes.iter()
                    .filter(|scope| scope.dir.is_empty() || file.path.strip_prefix(scope.dir.as_str()).is_some_and(|rest| rest.starts_with('/')))
                    .max_by_key(|scope| scope.dir.len())
                    .map(|scope| scope.theme.clone());
                if let Some(theme) = own.or_else(|| fallback(&file.path)) {
                    design_themes.insert(file.path.clone(), theme);
                }
            }
        };
        let mut report = if let Some(files) = &input.files {
            let scoped = if paths_mode {
                let disk = scopes::disk_scopes(input.project_root.as_deref().unwrap_or_default(), files).map_err(invalid)?;
                let fallback = theme_lookup.theme.as_ref().map(|theme| (theme_lookup.devup_json.as_deref().unwrap_or("devup.json"), theme));
                remember(&disk.scopes, &|path| theme_lookup.theme.clone().filter(|_| disk.fallback_applies(path)));
                validate_scoped(files, &disk.scopes, fallback, &|path| disk.fallback_applies(path), scopes::NO_THEME_ABOVE, input.strict)
            } else {
                let bundle = bundle_scopes(files).map_err(invalid)?;
                remember(&bundle, &|_| match bundle.as_slice() { [only] => Some(only.theme.clone()), _ => None });
                // One supplied theme governs the whole bundle, wherever it sits.
                match bundle.as_slice() {
                    [] => validate_scoped(files, &[], None, &|_| true, "No devup.json supplied in files; token checks skipped. Bundle validation never reads the filesystem.", input.strict),
                    [only] => validate_scoped(files, &[], Some((only.devup_json.as_str(), &only.theme)), &|_| true, scopes::NO_THEME_IN_BUNDLE, input.strict),
                    several => validate_scoped(files, several, None, &|_| true, scopes::NO_THEME_IN_BUNDLE, input.strict),
                }
            };
            scoped_tokens = Some(scopes::tokens(&scoped));
            scoped_guardrail = scopes::guardrail(&scoped, theme_lookup.guardrail.clone().filter(|_| paths_mode));
            scoped.report
        } else {
            devup_mcp_devup_ui::ui_validate::validate_devup_ui_tsx(
                &input.tsx,
                theme_lookup.theme.as_ref(),
                input.strict,
            )
        };
        if paths_mode
            && let Some(root) = input.project_root.as_deref()
            && std::path::Path::new(root).join("src").is_dir()
        {
            use devup_mcp_devup_ui::ui_validate::{Violation, cursor, motion_quality, visual_behavior};
            // What a global style or shared provider elsewhere in src answers
            // for these files; src is read only for findings that exist.
            type Answer = (fn(&Violation) -> bool, fn(&str) -> bool);
            let answers: [Answer; 3] = [
                (|finding| finding.rule == "link-underline", visual_behavior::has_global_link_decoration),
                (|finding| finding.rule == "motion-without-reduced-motion", motion_quality::handles_reduced_motion),
                (cursor::answered_by_global, cursor::has_global_button_cursor),
            ];
            let asked = answers.into_iter()
                .filter(|(concerns, _)| report.violations.iter().any(concerns))
                .collect::<Vec<_>>();
            let questions = asked.iter().map(|(_, question)| *question).collect::<Vec<_>>();
            let handled = asked.iter().zip(sources::any_in_src(root, &questions))
                .filter_map(|((concerns, _), handled)| handled.then_some(*concerns))
                .collect::<Vec<_>>();
            if !handled.is_empty() {
                report.violations.retain(|finding| !handled.iter().any(|concerns| concerns(finding)));
                report.ok = report.violations.iter().all(|finding| {
                    finding.severity != devup_mcp_devup_ui::ui_validate::Severity::Error
                        && !(input.strict && finding.severity == devup_mcp_devup_ui::ui_validate::Severity::Warning)
                });
            }
        }
        // A supplied bundle is never matched to the disk, so its version stays
        // unknown; a file of the project is told what its own package does.
        if let Some(root) = input.project_root.as_deref().filter(|_| paths_mode || input.files.is_none()) {
            use devup_mcp_devup_ui::ui_validate::runtime_length::{RULE, describe};
            let mut packages = std::collections::BTreeMap::new();
            for finding in report.violations.iter_mut().filter(|finding| finding.rule == RULE) {
                let path = finding.context.get("path").and_then(|path| path.as_str()).or(input.source_name.as_deref()).unwrap_or("").to_owned();
                let package = packages.entry(path.clone()).or_insert_with(|| runtime::installed(root, &path));
                describe(finding, package.as_ref());
            }
        }
        // Site completeness, for code checked against a project: feedback on
        // every interactive element (bundle mode checks it per file), and an
        // icon for the app.
        if let Some(root) = input.project_root.as_deref() {
            if input.files.is_none() {
                report.violations.extend(
                    devup_mcp_devup_ui::ui_validate::site::interaction_findings(
                        input.source_name.as_deref().unwrap_or("input.tsx"),
                        &input.tsx,
                    ),
                );
            }
            report
                .violations
                .extend(screen_plan::missing_app_icon(root));
            if input.strict
                && report.violations.iter().any(|finding| {
                    finding.severity == devup_mcp_devup_ui::ui_validate::Severity::Warning
                })
            {
                report.ok = false;
            }
        }
        if input.asset_policies.len() > 4096 {
            return Err(invalid("assetPolicies exceeds 4096 entries.".into()));
        }
        let sources = input
            .files
            .as_ref()
            .map(|files| {
                files
                    .iter()
                    .map(|file| (file.path.as_str(), file.content.as_str()))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_else(|| vec![("", input.tsx.as_str())]);
        for &(name, tsx) in &sources {
            for diagnostic in
                devup_mcp_devup_ui::codegen::validate_asset_effects(tsx, &input.asset_policies)
            {
                let mut context = diagnostic
                    .details
                    .and_then(|v| v.as_object().cloned())
                    .unwrap_or_default();
                if !name.is_empty() {
                    context.insert("sourceName".into(), json!(name));
                }
                report.violations.push(devup_mcp_devup_ui::ui_validate::Violation {rule:"double-effect",severity:devup_mcp_devup_ui::ui_validate::Severity::Warning,byte_range:[0,0],context,message:diagnostic.message,suggestion:Some("Remove the repeated CSS effect, or acquire original-source and apply that effect in CSS.".into())});
                if input.strict {
                    report.ok = false;
                }
            }
        }
        // A mask flattens its SVG to one colour, which only the file shows.
        let masks = mask_guard::violations(&sources, input.project_root.as_deref());
        if input.strict && !masks.is_empty() {
            report.ok = false;
        }
        report.violations.extend(masks);
        // A reference with no file behind it renders an empty box, which only
        // the disk shows.
        let missing = asset_guard::violations(&sources, input.project_root.as_deref());
        if !missing.is_empty() {
            report.ok = false;
        }
        report.violations.extend(missing);
        if let Some(coverage) = &input.section_coverage {
            if coverage.node_ids.len() + coverage.asset_urls.len() + coverage.element_mappings.len() > 4096 {
                return Err(invalid("sectionCoverage exceeds 4096 entries.".into()));
            }
            let mut missing = asset_guard::mapped_coverage_violations(&sources, &coverage.node_ids, &coverage.element_mappings);
            missing.extend(asset_guard::asset_coverage_violations(
                &sources,
                &coverage.asset_urls,
            ));
            if missing.iter().any(|item| item.severity == Severity::Error || (input.strict && item.severity == Severity::Warning)) {
                report.ok = false;
            }
            report.violations.extend(missing);
        }
        // These keys are assembled here rather than serialized from
        // `UiValidation`, so anything the struct's own documentation
        // explains reaches nobody unless it is answered here too. Three
        // things in this response cannot be read off it:
        //
        // `ok: true` next to ten violations looks like a contradiction
        // until you know severity decides it and count does not, so the
        // severity split is reported and `okReason` names the case.
        //
        // `checkedTokens: 4` next to `availableTokenCount: 81` reads as
        // "4 of 81 checked". It is not: one counts references the code
        // makes, the other definitions the theme holds. `tokens` says
        // which is which in the key names, where a reader cannot miss it.
        //
        // And with no theme the token check is skipped rather than passed,
        // which a bare `checkedTokens` cannot distinguish.
        use devup_mcp_devup_ui::ui_validate::Severity;
        let mismatched = token_binding_violations(&input);
        if !mismatched.is_empty() {
            report.ok = false;
        }
        report.violations.extend(mismatched);
        relax_unbound_token_matches(&mut report.violations, &input);
        let mut design_result = None;
        if let Some(design) = &input.design_values {
            let artifact = self.artifacts.get(&design.artifact_id).await;
            let compared = design_values::run(
                design,
                artifact.as_ref().map(|artifact| &*artifact.payload),
                &sources,
                &|path| if input.files.is_some() { design_themes.get(path) } else { theme_lookup.theme.as_ref() },
            );
            if compared.violations.iter().any(|finding| finding.severity == Severity::Error) {
                report.ok = false;
            }
            report.violations.extend(compared.violations);
            design_result = Some(compared.result);
        }
        if input.strict {
            report.ok = report.violations.iter().all(|finding| {
                !matches!(finding.severity, Severity::Error | Severity::Warning)
            });
        }
        let count_severity = |severity| {
            report
                .violations
                .iter()
                .filter(|finding| finding.severity == severity)
                .count()
        };
        let errors = count_severity(Severity::Error);
        let warnings = count_severity(Severity::Warning);
        let infos = count_severity(Severity::Info);
        // `clean` has to mean "checked, and nothing was wrong". With no theme
        // resolved the unknown-token check never ran, so code that references
        // tokens is unverified rather than clean. This is the monorepo case
        // that answered `clean` for a `$bg` reference while no devup.json had
        // been read at all.
        let token_check_skipped = match &scoped_tokens {
            Some(tokens) => tokens["unverifiedReferences"].as_u64().unwrap_or(0) > 0,
            None => theme_lookup.theme.is_none() && report.checked_tokens > 0,
        };
        let theme_available = match &scoped_tokens {
            Some(tokens) => tokens["unknownTokenCheckRan"] == true,
            None => theme_lookup.theme.is_some(),
        };
        let ok_reason = match (errors, warnings, infos, input.strict) {
            (1.., _, _, _) => "error-violations",
            (_, 1.., _, true) => "strict-warnings",
            (_, 1.., 1.., _) => "warnings-and-info",
            (_, 1.., _, _) => "warnings-only",
            (_, _, 1.., _) => "info-only",
            _ if token_check_skipped => "clean-unverified-tokens",
            _ => "clean",
        };
        let mut result = json!({
            "ok": report.ok,
            "okReason": ok_reason,
            "strict": input.strict,
            "violations": report.violations,
            "violationCounts": { "error": errors, "warning": warnings, "info": infos },
            "themeNotes": report.theme_notes,
            "checkedTokens": report.checked_tokens,
            "availableTokenCount": report.available_token_count,
            "tokens": scoped_tokens.clone().unwrap_or_else(|| json!({
                "referencedByTsx": report.checked_tokens,
                "definedByTheme": report.available_token_count,
                "unknownTokenCheckRan": theme_available,
                "devupJson": theme_lookup.devup_json,
                "owner": token_owner,
            })),
            "themeAvailable": theme_available,
            "themeGuardrail": if scoped_tokens.is_some() { scoped_guardrail } else { theme_lookup.guardrail },
        });
        if let Some(design) = design_result {
            result["designValues"] = design;
        }
        if input.section_coverage.is_some() {
            result["sectionCoverageVerification"] = json!({"sourceStructure":"Original source-map element/file mappings are compared where unambiguous.","nodeIdentity":"Source order is structural evidence only; extracted or reordered trees require updated mappings.","runtimeVerified":false,"renderedTargets":"Use semantic selectors in .devup/rendered-targets.json; no Figma attributes are required in JSX."});
        }
        if let Some(name) = &input.source_name {
            for finding in result["violations"].as_array_mut().unwrap() {
                finding["sourceName"] = json!(name);
            }
        }
        attach_layout_and_source_links(&mut result, &input);
        navigation::attach_validation(&mut result, &input);
        if !report.ok {
            result.as_object_mut().unwrap().extend(
                validation_guidance::guidance(&input, &report, theme_lookup.theme.as_ref())
                    .as_object()
                    .unwrap()
                    .clone(),
            );
        }
        if let Some(action) = &report.next_action {
            result["nextAction"] = action.clone();
        }
        // A violation is a located, proven gap in devup-ui knowledge, which
        // makes this the one moment where naming the skill is a measurement
        // rather than a nudge. Raised only when the skill is actually absent:
        // telling a caller who already has it to install it is the noise that
        // teaches them to skip the field.
        let lookup = skills::Lookup::new(
            input.project_root.as_deref(),
            self.output_policy.primary_root(),
            self.client_name(),
        );
        if !report.violations.is_empty()
            && lookup.installed_paths("devup-ui").is_empty()
            && let Some(skill) = skills::find_by_name("devup-ui")
        {
            result["skillGap"] = json!({
                "skill": "devup-ui",
                "why": include_str!("../text/mod-devup_ui_validate-48eac31a.md"),
                "install": skill.install_action(&lookup),
            });
        }
        if paths_mode { result["pathsRead"] = json!(sources.len()); }
        if matches!(input.detail, UiValidateDetail::Summary) { sources::summarize(&mut result, &sources); }
        Ok(tool_result(result))
    }
}
