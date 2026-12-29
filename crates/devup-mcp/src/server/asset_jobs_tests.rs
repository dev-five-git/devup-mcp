use super::*;

fn export_operation(outputs: &[&str]) -> PendingOperation {
    PendingOperation::Export {
        outputs: outputs.iter().map(|output| (*output).into()).collect(),
        previous_design_fingerprints: None,
        component_name: None,
        include_diagnostics: false,
        root_layout: devup_mcp_devup_ui::codegen::RootLayout::default(),
        asset_names_per_node: true,
        scope: "node".into(),
        theme_options: Default::default(),
        strict: false,
        output_paths: Default::default(),
        page_scaffold: None,
        frame_ids: vec![],
        all_screens: false,
        asset_captures: vec![],
        web_ready_images: false,
        asset_output_paths: Default::default(),
        asset_public_root: None,
        fields: vec![],
        response_selection: Default::default(),
        delivery: super::super::delivery::DeliveryMode::Auto,
        width_policy: None,
    }
}

#[test]
fn image_modes_have_distinct_jobs_and_same_mode_recovers_its_job() {
    let selection = devup_mcp_figma::AssetSelection {
        usage_aspect_ratio: None,
        max_width: None,
        srcset: false,
        visible_scope_node_id: None,
        asset_id: "sample:fills:0".into(),
        format: devup_mcp_figma::AssetFormat::Png,
        scale: 1.0,
        render_mode: devup_mcp_figma::AssetRenderMode::Node,
        quality: None,
        lossless: None,
    };
    let mut request = CollectionRequest::new(
        devup_mcp_figma::FigmaTarget::parse(
            "https://www.figma.com/design/Fixture/Example?node-id=1-1",
        )
        .unwrap(),
        devup_mcp_figma::CollectionScope::Node,
    );
    request.asset_selections = vec![selection];
    let mut operation = export_operation(&["assetManifest"]);
    if let PendingOperation::Export { asset_captures, .. } = &mut operation {
        asset_captures.clone_from(&request.asset_selections);
    }
    let jobs = AssetJobs::default();
    let (node, created) = jobs.acquire(&operation, &request, false).unwrap();
    assert!(created);
    let (same, created) = jobs.acquire(&operation, &request, false).unwrap();
    assert!(!created);
    assert_eq!(node.id, same.id);
    request.asset_selections[0].render_mode = devup_mcp_figma::AssetRenderMode::Fill;
    let (fill, created) = jobs.acquire(&operation, &request, false).unwrap();
    assert!(created);
    assert_ne!(node.id, fill.id);
    request.asset_selections[0].render_mode = devup_mcp_figma::AssetRenderMode::Auto;
    let (automatic, created) = jobs.acquire(&operation, &request, false).unwrap();
    assert!(created);
    assert_ne!(automatic.id, node.id);
    assert_ne!(automatic.id, fill.id);
    request.asset_selections[0].format = devup_mcp_figma::AssetFormat::Webp;
    request.asset_selections[0].quality = Some(20);
    request.asset_selections[0].lossless = Some(false);
    let (quality20, _) = jobs.acquire(&operation, &request, false).unwrap();
    request.asset_selections[0].quality = Some(21);
    let (quality21, _) = jobs.acquire(&operation, &request, false).unwrap();
    assert_ne!(quality20.id, quality21.id);
    request.asset_selections[0].lossless = Some(true);
    let (lossless, _) = jobs.acquire(&operation, &request, false).unwrap();
    assert_ne!(lossless.id, quality21.id);
    let variant_jobs = AssetJobs::default();
    let mut ids = std::collections::BTreeSet::new();
    for variant in 0..6 {
        let mut changed = request.clone();
        match variant {
            0 => changed.asset_selections[0].max_width = Some(240),
            1 => changed.asset_selections[0].srcset = true,
            2 => changed.asset_selections[0].scale = 1.5,
            3 => changed.asset_selections[0].visible_scope_node_id = Some("parent".into()),
            4 => changed.asset_selections[0].usage_aspect_ratio = Some(1.25),
            _ => {
                changed.asset_selections[0].render_mode =
                    devup_mcp_figma::AssetRenderMode::OriginalSource
            }
        }
        let (job, created) = variant_jobs.acquire(&operation, &changed, false).unwrap();
        assert!(created);
        assert!(ids.insert(job.id.clone()));
        let (same, created) = variant_jobs.acquire(&operation, &changed, false).unwrap();
        assert!(!created);
        assert_eq!(same.id, job.id);
    }
    request.asset_selections.clear();
    request.web_ready_images = true;
    let (cached_preset, _) = jobs.acquire(&operation, &request, false).unwrap();
    cached_preset.captured(&[serde_json::from_value(json!({"assetId":"cached:fills:0","nodeId":"cached","field":"fills/0","sourceKind":"image-fill",
        "format":"webp","scale":1,"quality":80,"lossless":false,"status":"failed","errorCode":"DEVUP_ASSET_NODE_HIDDEN"})).unwrap()]);
    let cached = cached_preset.response_with(true).unwrap();
    assert_eq!(cached["exportJob"]["assets"].as_array().unwrap().len(), 1);
    assert_eq!(cached["exportJob"]["assets"][0]["quality"], 80);
    cached_preset.state.lock().unwrap().state = "paused";
    cached_preset.resume();
    assert_eq!(cached_preset.state.lock().unwrap().state, "running");
    cached_preset.cancel();
    cached_preset.finish(Err(DevupError::new(
        ErrorCode::DevupInvalidInput,
        "cancelled synthetic pending preset",
        false,
    )));
    let cancelled = cached_preset.response().unwrap_err();
    assert_eq!(cancelled.details["exportJob"]["state"], "cancelled");
    assert_eq!(cancelled.details["assetJob"]["state"], "cancelled");
    assert!(cancelled.details["exportJob"]["nextAction"].is_null());
    assert_eq!(
        automatic.state.lock().unwrap().assets[0]["renderMode"],
        "auto"
    );
    assert_eq!(fill.state.lock().unwrap().assets[0]["renderMode"], "fill");
    fill.finish(Ok(
        json!({"resources":[{"assetMetadata":{"assets":[{"assetId":"sample:fills:0",
        "renderMode":"fill","renderInfo":{"outputSize":{"width":32,"height":16}},
        "suggestedFilename":"gallery-picture-fill.png"}]}}]}),
    ));
    let progress = fill.response_with(true).unwrap();
    assert_eq!(
        progress["exportJob"]["assets"][0]["renderInfo"]["outputSize"]["width"],
        32
    );
    assert_eq!(
        progress["exportJob"]["assets"][0]["suggestedFilename"],
        "gallery-picture-fill.png"
    );
}

#[test]
fn r10_terminal_jobs_never_offer_repeated_status_as_next_action() {
    for correction in [false, true] {
        let job = AssetJob {
            id: "r10".into(),
            key: "r10".into(),
            budget: json!({}),
            started: Instant::now(),
            resume: Notify::new(),
            cancellation: Notify::new(),
            cancelled: std::sync::atomic::AtomicBool::new(false),
        delivery: Default::default(),
            paths: BTreeMap::new(),
            state: Mutex::new(JobState {
                state: "running",
                stage: "snapshot",
                calls: vec![],
                completed_calls: 0,
                error: None,
                result: None,
                finished: None,
                assets: vec![json!({"assetId":"pending:fills:0","status":"pending"})],
            }),
        };
        assert_eq!(
            job.response().unwrap()["exportJob"]["nextAction"]["arguments"]["jobAction"],
            "status"
        );
        job.state
            .lock()
            .unwrap()
            .calls
            .push(json!({"stage":"asset-export","state":"running","startedMs":0}));
        let progress = job.response().unwrap();
        assert!(progress["exportJob"]["calls"][0]["elapsedMs"].is_u64());
        assert!(progress["exportJob"]["assetTimeoutMs"].is_u64());
        let next = if correction {
            json!({"tool":"devup_figma_export","arguments":{"url":"https://www.figma.com/design/test?node-id=1-1","frameIds":["2:1"]}})
        } else {
            Value::Null
        };
        job.finish(Err(DevupError::with_details(
            ErrorCode::DevupFigmaNodeNotFound,
            "test",
            false,
            json!({"nextAction":next}),
        )));
        let error = job.response().unwrap_err();
        assert_eq!(error.details["exportJob"]["nextAction"], next);
        assert_eq!(error.details["assetJob"]["aliasOf"], "exportJob");
        assert_eq!(error.details["exportJob"]["assets"][0]["status"], "failed");
        assert_eq!(
            error.details["exportJob"]["assets"][0]["acquisitionState"],
            "not-attempted"
        );
        assert_eq!(error.details["exportJob"]["assetProgress"]["pending"], 0);
        assert_eq!(error.details["exportJob"]["assetProgress"]["failed"], 1);
        assert_eq!(
            error.details["exportJob"]["assetProgress"]["maxRetainedAssetBytes"],
            devup_mcp_figma::MAX_COLLECTED_ASSET_BYTES
        );
        if !correction {
            assert!(error.details["exportJob"]["nextActionReason"].is_string());
        }
        job.finish(Ok(json!({"status":"complete"})));
        assert!(job.response().unwrap()["exportJob"]["nextAction"].is_null());
    }
}

#[test]
fn r3_shared_path_reports_only_matching_bytes_as_written() {
    let path =
        std::env::temp_dir().join(format!("devup-r3-collision-{}.bin", rand::random::<u64>()));
    std::fs::write(&path, b"first").unwrap();
    let hash = |bytes: &[u8]| {
        Sha256::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    };
    let path_text = path.to_string_lossy().to_string();
    let job = AssetJob {
        id: "test".into(),
        key: "test".into(),
        budget: json!({}),
        started: Instant::now(),
        resume: Notify::new(),
        cancellation: Notify::new(),
        cancelled: std::sync::atomic::AtomicBool::new(false),
        delivery: Default::default(),
        paths: BTreeMap::from([
            ("a".into(), path_text.clone()),
            ("b".into(), path_text.clone()),
        ]),
        state: Mutex::new(JobState {
            state: "running",
            stage: "projection-and-write",
            calls: vec![],
            completed_calls: 0,
            error: None,
            result: None,
            finished: None,
            assets: vec![
                json!({"assetId":"a","status":"exported","sha256":hash(b"first")}),
                json!({"assetId":"b","status":"exported","sha256":hash(b"second")}),
            ],
        }),
    };
    job.finish(Ok(
        json!({"outputPaths":{"asset:a":path_text,"asset:b":path_text}}),
    ));
    let response = job.response().unwrap();
    assert_eq!(response["exportJob"]["assets"][0]["fileState"], "written");
    assert_eq!(
        response["exportJob"]["assets"][1]["fileState"],
        "not-written"
    );
    std::fs::remove_file(path).unwrap();
}

#[test]
fn polls_answer_compact_rows_and_reference_the_alias() {
    let job = AssetJob {
        id: "compact".into(),
        key: "compact".into(),
        budget: json!({}),
        started: Instant::now(),
        resume: Notify::new(),
        cancellation: Notify::new(),
        cancelled: std::sync::atomic::AtomicBool::new(false),
        delivery: Default::default(),
        paths: BTreeMap::from([
            ("a".into(), "/out/a.svg".into()),
            ("b".into(), "/out/b.svg".into()),
        ]),
        state: Mutex::new(JobState {
            state: "running",
            stage: "asset-export",
            calls: vec![],
            completed_calls: 1,
            error: None,
            result: None,
            finished: None,
            assets: vec![
                json!({"assetId":"a","status":"exported","byteLength":10,"sha256":"0".repeat(64),
                    "exportDiagnostics":{"large":"x".repeat(4096)},"renderInfo":{"large":"y".repeat(4096)}}),
                json!({"assetId":"b","status":"pending"}),
            ],
        }),
    };

    let compact = job.response().unwrap();
    let rows = compact["exportJob"]["assets"].as_array().unwrap();
    assert_eq!(compact["exportJob"]["assetRows"], "compact");
    assert!(rows[0].get("exportDiagnostics").is_none(), "{compact}");
    assert!(rows[0].get("renderInfo").is_none(), "{compact}");
    assert_eq!(rows[0]["sha256"], "0".repeat(64));
    assert_eq!(rows[0]["requestedOutputPath"], "/out/a.svg");
    // Exported but not yet written: the state says why.
    assert_eq!(rows[0]["fileState"], "pending");
    assert!(
        rows[0]["fileStateReason"]
            .as_str()
            .unwrap()
            .contains("projection-and-write")
    );
    assert_eq!(rows[1]["fileStateReason"], "Not acquired yet.");
    assert_eq!(
        compact["exportJob"]["assetDetail"]["arguments"]["responseFields"],
        json!(["exportJob.assets"])
    );
    // The alias names the job; it no longer repeats it.
    assert_eq!(
        compact["assetJob"],
        json!({"aliasOf":"exportJob","jobId":"compact","state":"running"})
    );
    assert!(
        serde_json::to_vec(&compact).unwrap().len() < 4096,
        "{compact}"
    );

    let full = job.response_with(true).unwrap();
    assert_eq!(full["exportJob"]["assetRows"], "full");
    assert!(full["exportJob"]["assets"][0]["renderInfo"].is_object());
    assert!(full["exportJob"].get("assetDetail").is_none());
}

#[test]
fn r26_polls_keep_the_delivery_of_the_first_call() {
    let job = |delivery| AssetJob {
        id: "p26".into(),
        key: "p26".into(),
        budget: json!({}),
        started: Instant::now(),
        resume: Notify::new(),
        cancellation: Notify::new(),
        cancelled: std::sync::atomic::AtomicBool::new(false),
        delivery,
        paths: BTreeMap::new(),
        state: Mutex::new(JobState {
            state: "running",
            stage: "acquisition",
            calls: vec![],
            completed_calls: 0,
            error: None,
            result: None,
            finished: None,
            assets: vec![],
        }),
    };
    let resource = job(super::super::delivery::DeliveryMode::Resource);
    let next = resource.response().unwrap()["exportJob"]["nextAction"].clone();
    assert_eq!(next["arguments"]["delivery"], "resource");
    assert_eq!(next["arguments"]["jobAction"], "status");
    let auto = job(super::super::delivery::DeliveryMode::Auto);
    let next = auto.response().unwrap()["exportJob"]["nextAction"].clone();
    assert!(next["arguments"].get("delivery").is_none());
}

#[test]
fn r39_unattempted_assets_make_a_partial_job_with_resume_and_one_count_per_request() {
    let job = AssetJob {
        id: "p39".into(),
        key: "p39".into(),
        budget: json!({}),
        started: Instant::now(),
        resume: Notify::new(),
        cancellation: Notify::new(),
        cancelled: std::sync::atomic::AtomicBool::new(false),
        delivery: Default::default(),
        paths: BTreeMap::new(),
        state: Mutex::new(JobState {
            state: "running",
            stage: "projection-and-write",
            calls: vec![],
            completed_calls: 0,
            error: None,
            result: None,
            finished: None,
            assets: vec![
                json!({"assetId":"1:1:node","status":"exported"}),
                json!({"assetId":"1:2:node","status":"pending"}),
                json!({"assetId":"1:2:fills:0","status":"pending"}),
            ],
        }),
    };
    job.finish(Ok(json!({"status":"complete"})));
    let job_json = job.response().unwrap()["exportJob"].clone();
    assert_eq!(job_json["state"], "partial");
    assert_eq!(job_json["nextAction"]["arguments"]["jobAction"], "resume");
    assert_eq!(job_json["assetProgress"]["total"], 2);
    assert_eq!(job_json["assetProgress"]["exported"], 1);
    assert_eq!(job_json["assetProgress"]["failed"], 1);
    assert_eq!(job_json["assetProgress"]["substeps"], 3);
}

#[test]
fn r39_identical_bytes_are_marked_duplicate_and_substeps_count_once() {
    let job = AssetJob {
        id: "dup".into(),
        key: "dup".into(),
        budget: json!({}),
        started: Instant::now(),
        resume: Notify::new(),
        cancellation: Notify::new(),
        cancelled: std::sync::atomic::AtomicBool::new(false),
        delivery: Default::default(),
        paths: BTreeMap::new(),
        state: Mutex::new(JobState {
            state: "running",
            stage: "asset-export",
            calls: vec![],
            completed_calls: 1,
            error: None,
            result: None,
            finished: None,
            assets: vec![
                json!({"assetId":"1:2:node","status":"exported","sha256":"aa"}),
                json!({"assetId":"1:2:fills:0","status":"exported","sha256":"aa"}),
                json!({"assetId":"1:3","status":"exported","sha256":"bb"}),
                json!({"assetId":"1:4","status":"exported","sha256":"aa"}),
            ],
        }),
    };
    let response = job.response().unwrap();
    let rows = response["exportJob"]["assets"].as_array().unwrap();
    assert!(rows[0].get("duplicateOf").is_none());
    assert!(rows[1].get("duplicateOf").is_none());
    assert!(rows[2].get("duplicateOf").is_none());
    assert_eq!(rows[3]["duplicateOf"], "1:2:node");
    assert_eq!(response["exportJob"]["assetProgress"]["total"], 3);
    assert_eq!(response["exportJob"]["assetProgress"]["substeps"], 4);
}

#[test]
fn r39_node_request_adopts_written_source_fill_evidence() {
    let path = std::env::temp_dir().join(format!("devup-r39-{}.webp", rand::random::<u64>()));
    std::fs::write(&path, b"source").unwrap();
    let hash = Sha256::digest(b"source").iter().map(|byte| format!("{byte:02x}")).collect::<String>();
    let job = AssetJob {
        id: "source".into(), key: "source".into(), budget: json!({}), started: Instant::now(),
        resume: Notify::new(), cancellation: Notify::new(),
        cancelled: std::sync::atomic::AtomicBool::new(false), delivery: Default::default(),
        paths: BTreeMap::new(),
        state: Mutex::new(JobState { state: "running", stage: "projection-and-write", calls: vec![],
            completed_calls: 0, error: None, result: None, finished: None,
            assets: vec![json!({"assetId":"44:1558:node","status":"pending"})] }),
    };
    job.finish(Ok(json!({"assetManifest":{"assets":[{"assetId":"44:1558:fills:0","status":"exported","sha256":hash}]},
        "outputPaths":{"asset:44:1558:node":path}})));
    let response = job.response().unwrap();
    assert_eq!(response["exportJob"]["state"], "complete");
    assert_eq!(response["exportJob"]["assets"][0]["status"], "exported");
    assert_eq!(response["exportJob"]["assets"][0]["fileState"], "written");
    assert_eq!(response["exportJob"]["assetProgress"]["total"], 1);
    std::fs::remove_file(path).unwrap();
}

fn finished_job(paths: BTreeMap<String, String>, assets: Vec<Value>) -> AssetJob {
    AssetJob {
        id: "facts".into(),
        key: "facts".into(),
        budget: json!({}),
        started: Instant::now(),
        resume: Notify::new(),
        cancellation: Notify::new(),
        cancelled: std::sync::atomic::AtomicBool::new(false),
        delivery: Default::default(),
        paths,
        state: Mutex::new(JobState {
            state: "running",
            stage: "projection-and-write",
            calls: vec![],
            completed_calls: 0,
            error: None,
            result: None,
            finished: None,
            assets,
        }),
    }
}

fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// Feedback 011: every output path reports what is on disk, and an unwritten
/// row says why instead of only `not-written`.
#[test]
fn feedback_output_paths_report_disk_facts_and_unwritten_reasons() {
    let dir = std::env::temp_dir().join(format!("devup-f011-{}", rand::random::<u64>()));
    std::fs::create_dir_all(&dir).unwrap();
    let written = dir.join("hero.png").to_string_lossy().to_string();
    std::fs::write(&written, b"hero bytes").unwrap();
    let collided = dir.join("shared.png").to_string_lossy().to_string();
    std::fs::write(&collided, b"someone else").unwrap();
    let missing = dir.join("missing.png").to_string_lossy().to_string();
    let quarantined = dir.join("anonymous.png").to_string_lossy().to_string();
    let job = finished_job(
        BTreeMap::from([
            ("hero".into(), written.clone()),
            ("collided".into(), collided.clone()),
            ("missing".into(), missing.clone()),
        ]),
        vec![
            json!({"assetId":"hero","status":"exported","sha256":sha(b"hero bytes")}),
            json!({"assetId":"collided","status":"exported","sha256":sha(b"mine")}),
            json!({"assetId":"missing","status":"exported","sha256":sha(b"lost")}),
        ],
    );
    job.finish(Ok(json!({"outputPaths":{
        "asset:hero":written,"asset:collided":collided,"asset:missing":missing}})));
    let response = job.response().unwrap();
    let rows = response["exportJob"]["assets"].as_array().unwrap();
    assert_eq!(rows[0]["fileState"], "written");
    assert_eq!(rows[0]["fileFacts"]["exists"], true);
    assert_eq!(rows[0]["fileFacts"]["bytes"], 10);
    assert_eq!(rows[0]["fileFacts"]["sha256"], sha(b"hero bytes"));
    assert_eq!(rows[0]["outputPathRedirected"], false);
    assert!(rows[0].get("fileStateReason").is_none());
    assert_eq!(rows[1]["fileState"], "not-written");
    assert_eq!(rows[1]["fileFacts"]["sha256"], sha(b"someone else"));
    assert!(rows[1]["fileStateReason"].as_str().unwrap().contains("different bytes"));
    assert_eq!(rows[2]["fileState"], "not-written");
    assert_eq!(rows[2]["fileFacts"]["exists"], false);
    assert!(rows[2]["fileStateReason"].as_str().unwrap().contains("does not exist"));

    // A quarantined projection publishes nothing; the reason says so.
    let job = finished_job(
        BTreeMap::from([("anonymous".into(), quarantined.clone())]),
        vec![json!({"assetId":"anonymous","status":"exported","sha256":sha(b"x")})],
    );
    job.finish(Ok(json!({"status":"review-required","assetQuarantine":{"state":"review-required"},"outputPaths":{}})));
    let row = &job.response().unwrap()["exportJob"]["assets"][0];
    assert_eq!(row["fileState"], "not-written");
    assert!(row["fileStateReason"].as_str().unwrap().starts_with("Quarantined"));
    assert_eq!(row["requestedPathFacts"]["exists"], false);

    // A failed projection rolled back its transaction.
    let job = finished_job(
        BTreeMap::from([("rolled".into(), missing.clone())]),
        vec![json!({"assetId":"rolled","status":"exported","sha256":sha(b"x")})],
    );
    job.finish(Err(DevupError::new(ErrorCode::DevupInvalidInput, "refused", false)));
    let failed = job.response().unwrap_err();
    let row = &failed.details["exportJob"]["assets"][0];
    assert_eq!(row["fileState"], "not-written");
    assert!(row["fileStateReason"].as_str().unwrap().contains("rolled back"));
    std::fs::remove_dir_all(dir).unwrap();
}

/// A derived grayscale reuses its colour original's file: that is a written,
/// redirected path, not a false not-written.
#[test]
fn feedback_grayscale_reuse_is_written_at_a_redirected_path() {
    let dir = std::env::temp_dir().join(format!("devup-f011-gray-{}", rand::random::<u64>()));
    std::fs::create_dir_all(&dir).unwrap();
    let color = dir.join("logo.png").to_string_lossy().to_string();
    std::fs::write(&color, b"colour original").unwrap();
    let requested = dir.join("logo-muted.png").to_string_lossy().to_string();
    let job = finished_job(
        BTreeMap::from([("gray".into(), requested)]),
        vec![json!({"assetId":"gray","status":"exported"})],
    );
    // The projected manifest carries the delivered (canonical) hash.
    job.finish(Ok(json!({
        "assetManifest":{"assets":[{"assetId":"gray","status":"exported","sha256":sha(b"colour original")}]},
        "outputPaths":{"asset:gray":color}})));
    let row = &job.response().unwrap()["exportJob"]["assets"][0];
    assert_eq!(row["fileState"], "written", "{row:#}");
    assert_eq!(row["outputPathRedirected"], true);
    assert!(row.get("fileStateReason").is_none());
    std::fs::remove_dir_all(dir).unwrap();
}

/// A kept reply is repeated only while what it links to is still held. A refresh of
/// the same design replaces the artifact, so the reply kept from before it used to
/// come back as a success whose every resource answered "resource not found".
#[tokio::test]
async fn a_kept_reply_is_not_repeated_once_its_artifact_is_gone() {
    use super::super::{DevupAuth, DevupServer, Services};
    use devup_mcp_figma::{
        AuthStatus, CollectedPayload, CollectionScope, CollectionStats, FigmaTarget, FigmaUpstream,
        PayloadCompleteness, RawNode, Snapshot,
    };
    struct Offline;
    #[async_trait::async_trait]
    impl DevupAuth for Offline {
        async fn status(&self) -> Result<AuthStatus, DevupError> {
            panic!("unexpected authentication")
        }
        async fn login(&self) -> Result<AuthStatus, DevupError> {
            panic!("unexpected login")
        }
        async fn logout(&self) -> Result<AuthStatus, DevupError> {
            panic!("unexpected logout")
        }
    }
    #[async_trait::async_trait]
    impl FigmaUpstream for Offline {
        async fn list_tools(&self) -> Result<Vec<String>, DevupError> {
            panic!("unexpected upstream discovery")
        }
        async fn call_read_tool(&self, _: ReadToolCall) -> Result<UpstreamResult, DevupError> {
            panic!("unexpected upstream read")
        }
    }
    let target =
        FigmaTarget::parse("https://www.figma.com/design/Fixture/Example?node-id=1-1").unwrap();
    let request = CollectionRequest::new(target.clone(), CollectionScope::Node);
    let payload = || CollectedPayload {
        target: target.clone(),
        scope: CollectionScope::Node,
        metadata: json!({}),
        snapshot: Snapshot {
            file_key: "Fixture".into(),
            version: Some("1".into()),
            roots: vec!["1:1".into()],
            nodes: BTreeMap::from([(
                "1:1".into(),
                RawNode {
                    id: "1:1".into(),
                    node_type: "FRAME".into(),
                    fields: serde_json::Map::from_iter([("name".into(), json!("Screen"))]),
                    extra: Default::default(),
                    field_errors: Default::default(),
                },
            )]),
            diagnostics: vec![],
        },
        variables: None,
        styles: None,
        completeness: PayloadCompleteness::ResolvedValuesOnly,
        source_version: Some("1".into()),
        stats: CollectionStats::default(),
        assets: vec![],
        reference_png: None,
        failures: vec![],
    };
    let server = DevupServer::new(Services::new(Arc::new(Offline), Arc::new(Offline)));
    let key = super::super::ArtifactRequestKey::from_collection(&request);
    let first = server
        .artifacts
        .insert(key.clone(), payload())
        .await
        .unwrap();
    let export = async || {
        server
            .start_asset_job(export_operation(&["tsx"]), request.clone(), false)
            .await
            .unwrap()
    };
    let before = export().await;
    assert_eq!(before["cache"]["artifactId"], first.artifact_id);
    assert_eq!(
        export().await["exportJob"]["jobId"], before["exportJob"]["jobId"],
        "while the artifact is held, the kept reply is the answer"
    );

    // What refresh:true does: the same request is captured again under a new id.
    let second = server.artifacts.insert(key, payload()).await.unwrap();
    assert_ne!(first.artifact_id, second.artifact_id);
    let after = export().await;
    assert_eq!(after["cache"]["artifactId"], second.artifact_id);
    assert!(server.artifacts.get(&first.artifact_id).await.is_none());
}

#[test]
fn a_reply_names_every_artifact_it_links_to() {
    let reply = json!({"artifactId": "a", "cache": {"artifactId": "a"},
        "frames": [{"artifactId": "b"}, {"nodeId": "1:1"}]});
    assert_eq!(linked_artifacts(&reply), ["a", "b"]);
    assert!(linked_artifacts(&json!({"status": "complete"})).is_empty());
}
