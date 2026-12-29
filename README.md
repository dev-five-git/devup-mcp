# devup-mcp

`/devup` starts `devup_project_plan` intake for projects, features, bug fixes,
Figma pages and refactors. Read sources, settle every question, confirm the ERD
and plan, then split supervisor work units; Figma screen planning is one branch.


Rust-native MCP server that reads Figma designs and generates DevupUI artifacts. One binary acts as a local stdio MCP server and a read-only client of Figma Remote MCP.

저장소는 Cargo workspace이며 `devup-mcp` 실행 crate, OAuth·upstream·snapshot을 담당하는 `devup-mcp-figma`, TSX·theme projection을 담당하는 `devup-mcp-devup-ui`, PNG 비교 library/CLI인 `devup-mcp-visual`로 구성됩니다. 별도 IR/auth/server crate 없이 MCP 제품 설치 단위는 `devup-mcp` 하나입니다.

## 도구

총 17개 도구를 제공합니다. 아래 도구와 `devup_project_plan`으로 설계 수집, 프로젝트 계획, 구현과 검증을 이어갑니다.

- `devup_figma_export`: Figma를 한 번 수집해 요청한 `outputs`만 투영합니다. TSX가 산출물이고, `componentTsx`·`responsiveTsx`·`devup.json`·source map·asset manifest·reference PNG를 같은 수집에서 함께 얻거나, `cache.artifactId`로 재수집 없이 추가 투영할 수 있습니다. raw snapshot·raw payload는 구현이 아니라 진단에 쓰는 것이라 `debug: true`로만 열립니다.
- `devup_figma_search`: page, section, frame, component를 이름으로 탐색. URL에 `node-id`가 있으면 **그 노드와 그 아래로 범위를 좁히고**, 없으면 파일 전체를 검색합니다. 둘 중 무엇을 했는지는 응답의 `scope`가 알려줍니다
- `devup_figma_explore`: 링크된 요구사항/라벨 주변의 실제 화면 후보를 공간 순서로 탐색
- `devup_figma_auth`: Figma에 닿는 **두 경로**(브리지 플러그인·direct OAuth)를 함께 보고(`status`) — 붙어 있는 플러그인의 파일·현재 페이지·선택까지. 그 밖에 브라우저 OAuth 로그인, 로그아웃, 사전 등록 자격증명 주입(`configure`), 참조 데이터까지 붙인 `doctor`. **로그인을 요청하기 전에 `status`부터 부르세요** — 플러그인이 붙어 있으면 로그인은 필요 없습니다
- `devup_skills`: devup-mcp가 내놓는 코드에 필요한 에이전트 스킬이 이 워크스페이스에 있는지 보고(`status`)하고, devup-mcp가 품고 있는 것을 설치(`install`). **텍스트를 응답에 실어 보내는 게 아니라 스킬 디렉터리에 설치해서 에이전트 자신의 로더가 읽게 합니다** — 한 번 읽은 문서는 한 번 쓰이지만, 설치된 스킬은 이후 모든 세션에 계속 적용됩니다. 어느 디렉터리인지는 `clientInfo`로 판별한 런타임이 정하고, `projectRoot`로 어느 프로젝트인지 지정합니다 `retro`는 작업 뒤 회고 명령 `/devup-retro`가 쓰는 읽기 전용 액션입니다(아래 “작업 뒤 회고” 참고).
- `devup_project_context`: 프로젝트의 실제 `devup.json` 토큰, `openapi.json` 엔드포인트, Vespertide 모델을 읽음. 중첩 체크아웃과 빌드 산출물 디렉터리는 스캔에서 제외하고 무엇을 제외했는지 보고
- `devup_site_check`: 운영 중인 홈페이지나 로컬 서버를 점검해 SEO·접근성·보안·성능 문제를 심각한 순서로 보여 주고, 원인이 되는 소스 파일과 줄을 찾음
- `devup_ui_validate`: 생성한 TSX를 프로젝트의 실제 `devup.json`에 대조해 검증. `ok`는 개수가 아니라 심각도로 판정
- `devup_stack_diff`: DB 모델부터 생성된 API 클라이언트까지의 층간 드리프트 탐지. 모든 발견은 명시적 `confidence`를 가짐
- `devup_visual_compare`: 소비자가 만든 `actual.png`를 reference PNG 하나와 비교. **스스로 렌더하지 않고 브라우저를 띄우지도 명령을 실행하지도 않습니다** — 경로는 allowlist 안이어야 합니다. 기본 threshold는 0.005(0.5%). renderer 환경 manifest가 없거나 불완전하거나 유효하지 않으면 `visual.passed`가 true여도 판정은 `inconclusive`입니다
- `devup_feature_trace`: 명시적 anchor(`routePath`, `figmaNodeId`/`artifactId`, `operationId` 또는 `apiPath`+`method`, `componentPath`, `tableName`)에서 출발해 화면→API→라우트→모델→컬럼 슬라이스와 acceptance matrix를 읽어냄. **요구사항 산문만 주면 거절합니다.** 각 hop은 근거가 있거나 `UNVERIFIED`로 표시되고, 생성 산출물 소유권·UI 재사용 순위·잘림 상한을 함께 보고합니다
- `devup_runtime_audit`: 생성한 화면을 여러 viewport 폭에서 재 볼 **브라우저 실행 계획**을 검증해 쓰고(`plan`), 소비자 프로젝트의 실행기(`harness/runtime-audit`)가 쓴 보고서를 그 계획에 묶어 검증합니다(`ingest`). **서버는 브라우저를 띄우지도 명령을 실행하지도 않습니다** — 계획은 선언형 데이터뿐이고, 계획 id와 파일 해시에 묶이지 않은 보고서는 거절하며 모든 개수를 항목에서 다시 셉니다
- `devup_assets`: public 자산과 소스·seed·저장 URL 참조를 조사하고, 의미 있는 이름으로 옮기는 계획·적용·롤백을 제공합니다. DB 변경은 검토할 SQL로 생성하며 직접 실행하지 않습니다.
- `devup_source_sync`: 재생성한 TSX와 이전 생성본·현재 구현을 AST로 비교합니다. 검증 가능한 스타일·미수정 텍스트만 병합하며 API, 이벤트, 접근성 코드를 보존하고 충돌은 쓰기 전에 반환합니다.
- `devup_screen_plan`: 페이지를 쓰기 **전에** Figma 화면마다 어느 URL이 될지 계획하고(`draft`), 열린 결정을 구현 전에 질문 라운드로 연달아 모두 물은 뒤 확정하고(`confirm`), 확정된 계획을 실제 라우트와 runtime audit 보고서에 대조해 URL × 폭 표로 보고(`status`). 라우트는 근거(그 프레임으로 만든 기존 페이지, 기존 href에 묶인 nav 라벨, `navigationTargets`, 프로젝트 설정)로만 제안하고, 레이어 이름으로 추정한 것은 `name-match`로 드러내 묻고, 나머지는 `UNVERIFIED` 질문이 됩니다. 확정 뒤에는 묻지 않고 가정(`assume`)으로 기록하며, `auditPlan`으로 URL마다 페이지·섹션·에셋·위치·상태를 모두 검증하는 audit 계획을 쓰고 `defer`로 결정을 미뤄 두고 멈추지 않습니다

`devup_figma_to_ui`와 `devup_figma_to_json`은 각각 `devup_figma_export`에 `outputs: ["tsx"]`, `outputs: ["devupJson"]`을 넘긴 것과 같아서 제거했습니다. 도구가 셋이면 모든 클라이언트가 세 개의 스키마를 컨텍스트에 싣고도 어느 것을 부를지 매번 판단해야 했습니다.

devup-mcp는 Figma Plugin API의 readable data property를 raw JSON으로 보존하고, 알려지지 않은 runtime field는 `extra`, 실패한 getter는 `fieldErrors`로 유지합니다.

### 응답에 무엇이 들어오는가

`devup_figma_export`는 **요청한 `outputs`가 만드는 키만** 추가합니다. `outputs`를 생략했을 때의 스키마 기본값은 **`["tsx"]`** 하나뿐이며, 아래 표는 무엇을 더 요청할 수 있는지에 대한 **레퍼런스**이지 한 번에 전부 요청하라는 목록이 아닙니다.

`devupJson`은 기본값에서 빠졌습니다. **프로젝트에 이미 `devup.json`이 있으면 코드가 맞춰야 할 대상은 그 파일**이지 Figma에서 새로 뽑은 이름 집합이 아니고, 그 파일을 읽는 도구는 `devup_project_context`입니다. `devupJson`은 프로젝트에 아직 `devup.json`이 없거나, 그 파일이 정의하지 않은 토큰을 새로 들일 때만 함께 요청하세요.

| output | 추가되는 키 |
|---|---|
| `tsx` | `tsx` |
| `componentTsx` | `componentTsx` |
| `responsiveTsx` | `responsiveTsx`, `responsiveSlots`, (표현 불가한 값이 있으면) `responsiveUnrepresented` |
| `devupJson` | `devupJson`, `themeCounts`, `themeCompleteness`, `conflicts`, `unresolvedVariables` |
| `sourceMap` / `assetManifest` | 같은 이름의 키 |
| `referencePng` | `referencePng`, (플러그인이 `get_screenshot`과 같은 그림을 다 그리지 못해 캔버스의 그 자리를 그렸으면) `referencePngNote` |
| `rawSnapshot` / `rawPayload` | 같은 이름의 키 — **`debug: true` 필요** |

그 밖에 항상 붙는 것은 `status`, `quality`, `completeness`, `cache`, `collection`, `source`, `targetKind`, `failures`, `assetSummary`, `outputPaths`뿐입니다.

조건이 맞을 때만 붙는 키는 다음과 같습니다.

| 키 | 나오는 조건 |
|---|---|
| `fidelity` / `completenessReport` | 결과가 exact/complete가 **아닐 때**, 또는 `includeDiagnostics: true`일 때 |
| `deliverable` | `status`가 `complete`이고 TSX를 만들었을 때 |
| `warnings` | 숨김 노드처럼 실패가 아닌 자산 문제가 있을 때 |
| `frames` | Section에서 여러 화면을 한 번에 export했을 때 |
| `selection` / `nextAction` | `status`가 `selection_required`일 때 |
| `widthBehavior` | `tsx`(Section 배치에서는 `componentTsx`도)를 만들었을 때. 단일 화면은 최상위, Section 배치는 `frames[]` 각 항목 ([그린 폭이 아닌 폭](#그린-폭이-아닌-폭--widthbehavior와-widthpolicy)) |
| `verificationScope` | 생성 TSX의 폭(`widthBehavior.designWidth`, 반응형이면 수집한 폭들)을 알 때 |

`fidelity`와 `completenessReport`를 기본에서 뺀 이유는 깨끗한 결과에서 `quality`가 이미 한 말을 되풀이할 뿐이기 때문이고, 그만큼(측정값 797 B) 매 응답이 가벼워집니다.

#### `assetSummary` — 자산이 "없음"인지 "못 받음"인지

자산은 없는 것과 못 받은 것이 전혀 다른 상황인데 예전에는 둘 다 빈 목록으로 보였습니다. 지금은 `assetSummary`가 구분해 줍니다.

- `status`: `none`(자산이 없다) · `unknown`(스냅샷이 불완전해 판단 불가) · `not-collected` · `partial` · `collected`
- `discovery`: `complete` | `incomplete`, `discoveryReason`: `index-only` | `snapshot-incomplete`
- `discoveredCount` / `collectedCount` / `manifestIncluded`
- `unavailable[]`: 항목마다 `assetId`, `nodeId`, `errorCode`와 **`reason`** — `hidden-node`(숨김 노드) · `export-failed`(export 실패) · `not-requested`(애초에 요청하지 않음) · `capture-not-in-artifact`(요청했지만 이 artifact엔 그 format/scale이 없음)
- `export-failed`에는 **`errorDetail`** 이 붙습니다 — 실패한 단계, 걸린 시간, Figma나 전송이 한 말 그대로(최대 500자). 예전에는 플러그인 스크립트가 예외를 버려서 코드만 남았고, 인스턴스 안쪽 레이어 여섯 개가 각각 11초씩 걸려 실패한 이유를 아무도 알 수 없었습니다. `failures[]`의 같은 항목에도 `errorDetail`이 실리고, Figma 런타임이 보고 있는 페이지 밖의 데이터를 가져오지 못한 경우면 `hint`가 할 일을 말합니다

숨김 노드 실패는 `failures[]`가 아니라 `warnings[]`로 갑니다. 구현을 막는 실패가 아니기 때문입니다.

그 여섯 개의 원인은 Figma 데스크톱 앱의 탭이었습니다. 플러그인이 도는 파일의 탭이 다른 파일의 탭 뒤에 놓여 있는 동안, Figma 런타임은 아직 불러오지 않은 데이터가 필요한 읽기 — 인스턴스 안쪽 레이어의 export, 다른 페이지의 메인 컴포넌트, id로 찾는 변수와 스타일 — 마다 10초를 기다린 뒤 "Unable to establish connection to Figma after 10 seconds"로 답했습니다. 그 탭을 누르자 같은 읽기가 곧바로 답했습니다 — 그 문구로 10.4 s 만에 실패하던 검색이 0.2 s에 답했고, 공지 화면이 쓰는 변수·스타일이 0/14·0/23에서 14·23으로 돌아왔습니다. 분 단위로 다시 재 보니 탭이 뒤로 간 지 1분째는 답하고 2분째부터 같은 문구로 실패했고, 탭을 앞에 둔 채 창만 최소화해도 3분째부터 같았습니다 — 그 파일이 화면에 보이지 않는 것이 원인입니다(아래 "그 파일을 화면에 띄워 두세요"). 처음에는 몇 시간 열어 둔 플러그인 창을 원인으로 보았습니다. 플러그인은 그 파일의 탭에서만 실행되므로, 다시 실행하는 처방이 통한 것도 파일이 앞으로 왔기 때문으로 보입니다. 이 문구가 오면 `hint`(자산)와 `nextAction.how`(읽기)가 창을 열고 그 파일의 탭을 누르라고 말하고, 해석하지 못한 변수·스타일이 있으면 `completenessReport.resources`에 Figma가 한 말(`lookupError`)과 같은 `hint`가 실립니다.

`rawSnapshot`과 `rawPayload`는 수집한 디자인을 raw로 담은 것이라 `debug: true` 없이는 거절됩니다. 화면을 구현하는 데는 필요 없습니다 — 실제 캡처 10개 화면에서 tsx가 node·text·typography·asset·layout 기대치를 100% 담고 있습니다. 쓰는 자리는 하나입니다: **화면이 이상해 보일 때 생성기 탓인지 디자인이 원래 그런지 판정하는 것.** 그때는 디자인을 코드 옆에 놓고 읽어야 하고, 그게 이 플래그입니다.

에러는 호출 자체가 잘못된 경우(`DEVUP_INVALID_INPUT`, 없는 node/파일, 만료·부적합한 `artifactId` 등) JSON-RPC `-32602 INVALID_PARAMS`로, 그 밖의 실패는 `-32603 INTERNAL_ERROR`로 옵니다. 인자를 고쳐 다시 부를 일인지 멈추고 보고할 일인지를 메시지를 파싱하지 않고 구분할 수 있습니다. 정확한 `code`와 `retryable`은 예전처럼 `data`에 그대로 실립니다.

**이 구분은 플러그인이 던진 오류에도 적용됩니다.** 스크립트가 던지는 코드는 25종인데 그중 JSON payload를 함께 싣는 것은 둘뿐이라, 나머지는 `pluginCode: null`에 일반 안내만 달려 도착했습니다. 지금은 **메시지에서 코드를 읽어** `pluginCode`에 채우고, 호출자가 고칠 수 있는 것만 그에 맞는 `code`로 올립니다.

| 플러그인 코드 | `code` | JSON-RPC |
|---|---|---|
| `DEVUP_NODE_NOT_FOUND` · `DEVUP_PAGE_NOT_FOUND` | `DEVUP_FIGMA_NODE_NOT_FOUND` | **-32602** |
| `DEVUP_ENVELOPE_TOO_LARGE` · `DEVUP_EXPLORE_PROJECTION_TOO_LARGE` | `DEVUP_FIGMA_RESPONSE_TOO_LARGE` | -32603 |
| 그 밖(수집 내부 조건) | `DEVUP_SNAPSHOT_UNSUPPORTED` | -32603 |

없는 node를 가리키는 링크는 **가장 흔한 실수**인데 예전에는 `-32603 INTERNAL_ERROR`로 와서, 위 문단이 약속한 구분이 바로 그 지점에서 깨졌습니다. 내부 수집 조건까지 호출자 실수로 올리지는 않습니다 — 고칠 것이 없는 사람에게 인자를 고치라고 보내는 셈이기 때문입니다.

devup-mcp는 Figma Remote MCP에 직접 붙습니다 — OAuth discovery, Dynamic Client Registration, PKCE S256, 일시적인 `127.0.0.1` callback을 구현합니다. Figma는 MCP Catalog에 승인된 client의 registration만 허용하므로 등록은 allowlist에 있는 `client_name`으로 이루어집니다(기본값 `Codex`). Figma PAT나 사용자가 만든 OAuth app은 필요하지 않습니다.

## 빌드와 설치

### MCP Bundle (`.mcpb`) — 툴체인 없이 한 번에 설치

릴리스마다 `devup-mcp-<version>.mcpb` 파일 하나가 함께 올라갑니다. 이 하나에 Linux x86_64, Windows x86_64, macOS universal 바이너리가 **모두** 들어 있고, `manifest.json`의 `server.mcp_config.platform_overrides`가 실행 시점에 호스트의 운영체제에 맞는 바이너리를 고릅니다. 운영체제별로 어떤 파일을 받아야 하는지 고를 필요가 없고, Rust 툴체인도 Node 런타임도 `cargo install`도 필요하지 않습니다.

1. [Releases](https://github.com/dev-five-git/devup-mcp/releases)에서 `devup-mcp-<version>.mcpb`를 받습니다.
2. `.mcpb`를 지원하는 호스트(예: Claude for macOS/Windows)에서 파일을 엽니다.
3. 설치 대화상자의 **Workspace directory**에 코드를 생성할 프로젝트 디렉터리를 지정합니다. 이 디렉터리가 devup-mcp가 파일을 쓸 수 있는 **유일한** 위치이며, `..`·다른 drive·symlink로 그 밖을 가리키는 경로는 기록 전에 거절됩니다. 여러 root가 필요하면 아래 stdio 설정으로 `--allow-write-root`를 반복해 등록하세요.

`.mcpb`는 그냥 zip이므로 `unzip -l`로 내용을 확인할 수 있고, 안의 바이너리는 같은 릴리스에 따로 올라가는 것과 같은 파일입니다. CI는 pack 직후 아카이브를 다시 읽어 Unix 바이너리에 실행 비트가 남아 있는지 확인하고, 없으면 릴리스를 게시하지 않습니다. 그럼에도 macOS에서 설치 직후 서버가 `EACCES`로 실패한다면 호스트가 압축을 풀면서 권한을 지운 경우이며([mcpb#294](https://github.com/modelcontextprotocol/mcpb/issues/294)), 그때는 같은 릴리스의 `devup-mcp-macos-universal` 바이너리를 직접 받아 아래 stdio 설정으로 등록하면 됩니다.

### 소스에서 빌드

Rust 1.101 이상이 필요합니다. compile-in Figma 탐색 행동 fixture를 직접 실행하려면 CI와 동일한 Node.js 24가 필요하며 제품 binary에는 Node가 필요하지 않습니다.

```bash
cargo install --git https://github.com/dev-five-git/devup-mcp.git --branch owjs3901/figma-remote-mcp devup-mcp
```

설치 또는 binary 교체 후에는 먼저 로컬 진단을 실행합니다.

```bash
devup-mcp --version
devup-mcp --self-check
```

`--version`은 package version과 build ID를, `--self-check`는 network/OAuth 없이 binary,
credential backend 초기화와 server 구성을 안전한 JSON으로 확인합니다. 둘 다 성공하지만
등록된 connector가 `Transport closed`를 반환하면 MCP host가 교체 전 process의 종료된
stdio pipe를 보유한 상태이므로 host의 MCP 연결을 재시작하거나 다시 등록해야 합니다.
새로 실행된 server가 host가 보유한 이전 pipe를 스스로 복구할 수는 없습니다.

### 최신 유지 — 다음 시작 때 바뀝니다

**직접 올려 두지 않아도 최신 릴리스로 수렴합니다.** 릴리스 확인(24시간 주기, 첫 확인은 `initialize` 20초 뒤)이 새 버전을 찾으면 이 플랫폼의 에셋을 받아 `devup-mcp.exe.staged`로 두고, 그 파일이 **실제로 실행돼 `--self-check`에 답해야만** 그 자리에서 실행 파일의 이름을 넘겨받습니다.

**적용은 다음 실행부터입니다. 재시작 한 번이면 됩니다.**

| 시점 | 일어나는 일 | 그 세션이 도는 build |
|---|---|---|
| 세션 N | 감지 → 다운로드 → 검증 → **교체** | 이전 build (이미 메모리에 로드됨) |
| 세션 N+1 | — | **새 build** |

**실행 중인 프로세스는 절대 교체하지 않습니다.** 위 문단이 말한 그대로, 이미 host가 쥔 stdio pipe는 교체된 binary가 복구할 수 없기 때문입니다. 바꾸는 것은 **디스크의 파일**뿐이고, 이 프로세스가 실행 중인 image는 spawn 시점에 로드된 것이라 rename이 닿지 않습니다. 그래서 검증 직후 바로 교체해도 안전하며, 교체가 일어난 세션은 stderr에 그 사실을 적고 계속 이전 build로 돕니다.

기동 시점의 승격은 이제 **복구 경로**입니다 — 검증까지 끝낸 파일을 두고 프로세스가 죽은 경우에만 쓰입니다.

| 상태 | 뜻 |
|---|---|
| `owned` | 이 프로세스가 설치 위치의 주인이라 스테이징합니다 |
| `package-managed` | binary가 패키지 매니저 디렉터리(`_npx`, `node_modules`, `.cargo` 등) 안에 있습니다. 그쪽이 자기 주기로 갱신하므로 건드리지 않습니다 |
| `not-writable` | 설치 디렉터리에 쓸 수 없으므로 설치한 주체의 몫입니다 |
| `unsupported-platform` | 이 플랫폼/아키텍처용으로 발행된 에셋이 없습니다 |
| `disabled` | `DEVUP_MCP_NO_AUTO_UPDATE`로 껐거나, **`DEVUP_MCP_NO_UPDATE_CHECK`로 릴리스 확인 자체를 껐습니다.** 후자면 새 릴리스를 발견하는 일이 없어 스테이징이 할 일이 없으므로, 스테이징을 끄지 않았어도 결과는 꺼진 것과 같습니다. `note`가 둘 중 어느 쪽인지 알려줍니다 |

`server.updateAvailable.autoUpdate`가 이 상태와 `stagedForNextStart`, 이 플랫폼의 `asset`, 그리고 **교체할 파일의 실제 경로인 `installedPath`**를 함께 보고합니다. 자동이 물러난 경우 사람이 무엇을 고쳐야 하는지가 응답 안에 있습니다.

검증되지 않은 bytes는 이름을 넘겨받지 못하고 그 자리에서 삭제됩니다 — 매 시작마다 같은 파일을 다시 검사하지 않기 위해서입니다. 승격은 삭제가 아니라 rename이라 직전 binary가 `devup-mcp.exe.previous`로 남고, 되돌리는 일은 rename 한 번입니다.

**런처로 설치했다면 이 기능은 필요 없습니다.** `npx ... @latest` 같은 런처는 매 실행마다 최신을 해결하므로 그쪽이 더 나은 방법이고, 두 갱신 주체가 한 경로를 두고 다투는 것이 둘 중 하나만 있는 것보다 나쁩니다. 그런 설치는 위 표의 `package-managed`로 스스로 물러나며, 아니라면 `DEVUP_MCP_NO_AUTO_UPDATE=1`로 끄십시오.

서버 시작 시 OAuth 준비가 실패하면 **프로세스가 죽지 않고 진단 가능한 오류로 나옵니다.** HTTP 클라이언트 초기화가 실패하면 `DEVUP_FIGMA_DIRECT_UNAVAILABLE`로 `Cannot start Figma OAuth: HTTP client initialization failed. Check TLS configuration and system certificate initialization, then restart devup-mcp.`와 함께 원인 체인을 붙여 돌려줍니다. endpoint URL이 잘못됐으면 `DEVUP_INVALID_INPUT`입니다. 예전에는 이 경로가 panic이라 무엇이 잘못됐는지 알 수 없었습니다 — TLS나 시스템 인증서 설정을 먼저 확인하세요.

소스에서 검증하려면 다음을 실행합니다.

```bash
cargo fmt --all -- --check
node --test crates/devup-mcp-figma/tests/explore_script_behavior.mjs plugin/tests/withdraw.test.mjs harness/runtime-audit/test/checks.test.mjs
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo test -p devup-mcp --test stdio_smoke
cargo insta test --workspace --all-features --check
cargo build --workspace --release
```

## MCP 설정

stdio MCP를 지원하는 클라이언트에 다음과 같이 등록합니다.

```json
{
  "mcpServers": {
    "devup-mcp": {
      "command": "devup-mcp",
      "args": ["--allow-write-root", "/absolute/path/to/workspace"]
    }
  }
}
```

시스템 브라우저는 `devup_figma_auth`의 `login`을 명시적으로 호출할 때만 열립니다. 변환 도구는 자격증명이 없으면 브라우저를 열지 않고 로그인이 필요하다는 오류를 반환합니다. 인증 정보는 운영체제 credential store에만 저장되며 `logout`은 해당 정보만 삭제합니다. `DEVUP_FIGMA_CREDENTIAL_STORE=memory`로 시작하면 운영체제 저장소를 건드리지 않고 비어 있는 메모리 저장소로 시작합니다 — 저장된 로그인을 지우지 않고 로그인 없는 동작을 확인할 때 씁니다.

### 연결 상태와 인증

```json
{ "action": "status" }
```

`action`은 `status`, `login`, `logout`, `configure`, `doctor` 중 하나이며, 스키마가 이 목록을 그대로 게시합니다. **`status`는 OAuth 상태가 아니라 Figma에 닿는 경로 전체를 보고합니다.** `login`/`logout`도 동작을 마친 뒤 같은 보고를 돌려줍니다.

```json
{
  "connected": true,
  "status": "connected",
  "activePath": "bridge",
  "preferredPath": "bridge",
  "paths": {
    "bridge": {
      "available": true,
      "role": "relay",
      "listening": false,
      "port": 1993,
      "host": { "pid": 32536, "version": "0.12.0", "buildId": "f1962d5", "thisProcess": false },
      "attachedFiles": [{
        "fileKey": null,
        "fileName": "Landing",
        "currentPage": { "id": "0:1", "name": "Page 1" },
        "selection": [{ "id": "1:2", "name": "Hero", "type": "FRAME" }],
        "selectionCount": 1,
        "fileKeyNote": "This plugin could not report its file key ..."
      }],
      "attachedFilesNote": "The files the attached plugins have open, with the page in view and what is selected on it - as the devup-mcp holding the bridge port sees them ...",
      "reason": "Another devup-mcp on this machine (pid 32536, ...) holds the bridge port 1993 and the plugins attach to it; this process reads through it. ..."
    },
    "direct": {
      "available": false,
      "credentialSource": "none",
      "credentialSourceNote": "Where the OAuth *client registration* credential came from ...",
      "tokenState": "absent",
      "callbackPort": { "port": null, "free": null },
      "registrationClientName": { "value": "Codex", "isDefault": true },
      "reason": "No access token is stored. ... While a bridge plugin is attached this path is needed only for ..."
    }
  },
  "nextAction": {
    "tool": "devup_figma_export",
    "arguments": { "outputs": ["tsx"] },
    "note": "One Devup Bridge plugin is attached, so no url is needed: ..."
  }
}
```

- `connected`/`activePath` — 지금 읽기가 실제로 어느 경로로 가는지. 플러그인이 붙어 있으면 `bridge`, 아니면 토큰이 있을 때 `direct`, 둘 다 없으면 `null`입니다.
- **최상위 `status`가 `disconnected`인 것은 두 경로가 모두 막혔을 때뿐입니다.** 예전에는 direct(OAuth) 하나만 보고 `disconnected`라고 답해서, 플러그인이 붙어 있는데도 에이전트가 사용자에게 로그인을 요청했습니다. `status` 키는 그대로라 그 값만 읽는 호출자도 깨지지 않습니다.
- `paths.bridge.attachedFiles` — 붙어 있는 플러그인마다 파일 이름, 보고 있는 페이지, 선택한 노드(앞 20개)와 전체 수. 파일 키를 보고하지 못한 플러그인(예: manifest에 `enablePrivatePluginApi`가 없던 예전 빌드)은 `fileKey: null`이며, 페이지·선택을 보고하기 전에 빌드된 플러그인은 `selection: null`입니다. `inView`는 Figma가 그 파일을 지금 화면에 보여 주는지이고, `false`면 `inViewNote`가 할 일을 말합니다(아래 "그 파일을 화면에 띄워 두세요").
- `nextAction` — 지금 상태에서 할 다음 호출. 플러그인 하나면 url 없는 `devup_figma_export`, direct만 열려 있으면 frame 링크가 필요한 export, 둘 다 막혔으면 `options`에 플러그인 실행(권장)과 로그인을 차례로 담습니다.

`login`은 **막지 않고 경고합니다.** 플러그인이 붙어 있을 때 부르면 로그인은 그대로 진행하고, 응답에 `warning`이 붙습니다 — 브리지가 모든 읽기를 맡으며, 로그인은 플러그인이 다 답하지 못한 읽기(파일이 화면에 보이지 않는 동안 Figma가 내주지 않은 데이터, `get_screenshot`처럼 그리지 못한 참조 PNG, 오래된 플러그인이 모르는 읽기)를 한도를 쓰는 direct 경로로 다시 읽게 할 뿐이라는 내용입니다.

```json
{ "action": "doctor" }
```

`doctor`는 같은 보고에 `preferredPathNote`와 클라이언트 설정 참조 데이터(`clientSetup`)를 더합니다. `status`와 `doctor` 모두 네트워크 호출을 전혀 하지 않습니다.

연결을 "인증"과 떼어 놓으려고 별도 도구(`devup_figma_connection` 등)를 두는 방안도 검토했지만 두지 않았습니다. 도구가 하나 늘면 모든 클라이언트가 매 세션 그 스키마를 싣고, 이름을 바꾸면 기존 호출이 깨집니다. 대신 `devup_figma_auth`의 설명과 `status`의 응답이 두 경로를 먼저 말합니다.

**경로는 둘이고 대등하지 않습니다.** `preferredPath`가 언제나 `bridge`인 이유입니다 — 브리지는 로그인도 필요 없고 Figma 한도도 쓰지 않습니다.

한 기기에 devup-mcp가 여럿 떠 있어도(MCP 클라이언트·세션마다 하나씩 뜨는 것이 정상입니다) **모두가 같은 플러그인을 씁니다.** 플러그인이 붙는 포트를 잡은 프로세스가 호스트가 되고, 나머지는 호스트를 통해 읽습니다. `paths.bridge.role`이 이 프로세스가 무엇을 하는지 말하고, 상태마다 고치는 방법이 다르니 구분해서 읽어야 합니다.

| `role` | 뜻 | 할 일 |
|---|---|---|
| `host` | 이 프로세스가 포트를 쥐었고(`listening: true`) 플러그인이 여기에 붙습니다 | `attachedFiles`가 비어 있으면 대상 파일에서 `Devup Bridge` 플러그인을 실행하세요 |
| `relay` | 다른 devup-mcp가 쥔 포트를 통해 읽습니다. `host`가 그 프로세스의 pid·버전·buildId입니다 | 호스트와 같습니다. `attachedFiles`는 어느 프로세스에서 보든 같습니다 |
| `connecting` | 포트를 쥔 프로세스가 방금 떠나 이어받거나 다시 붙는 중입니다(`handoverFrom`이 떠난 프로세스) | 몇 초 뒤 `status`를 다시 부르세요. 플러그인은 2초마다 스스로 다시 붙습니다 |
| `unavailable` | 이 프로세스는 지금 브리지를 쓸 수 없습니다. `issue`가 이유입니다 | `reason`과 `nextAction`의 첫 항목이 고치는 방법입니다 |
| `off` | `DEVUP_FIGMA_BRIDGE_PORT`가 `off`/`0`이거나 포트 번호가 아닙니다 | 브리지를 쓰려면 그 값을 지우세요 |

`issue`는 다음 중 하나입니다 — `legacy-host`(이 기능 이전의 devup-mcp가 포트를 쥐었습니다. 그 클라이언트를 재시작·갱신하면 이 프로세스가 스스로 이어받습니다), `foreign-program`(devup-mcp가 아닌 프로그램), `incompatible-protocol`(중계 규약의 판이 다른 devup-mcp — 틀린 답을 내느니 잇지 않습니다), `authentication-failed`(같은 사용자의 devup-mcp임을 증명하지 못함), `secret-unavailable`, `bind-failed`. 어느 경우든 `status`는 몇 초 안에 답하고 기다리지 않습니다.

`legacy-host`와 `foreign-program`은 포트를 쥔 쪽이 자신을 밝히지 않으므로, 운영체제에 그 포트에서 듣는 프로세스를 물어 **pid·이름·실행 파일 경로**를 붙입니다 — 예전 devup-mcp면 `host`에(버전은 알 수 없어 `null`), 다른 프로그램이면 `holder`에 싣고 `reason`에도 적습니다. 실행 파일 경로를 보면 어느 클라이언트가 설치한 것인지 드러납니다. 묻는 데는 외부 명령(Windows `netstat`·`tasklist`·PowerShell, macOS `lsof`·`ps`, Linux `/proc`)이 들어서, `status`는 그것을 기다리지 않고 먼저 답한 뒤 알게 되는 대로 덧붙입니다. 포트를 쥔 프로그램을 이 사용자 권한으로 실행해 보지는 않습니다.

**`available: true`는 지금 실제로 읽기를 보낼 수 있을 때만입니다** — 플러그인이 보이고, 그것에 닿는 길(이 프로세스의 포트, 또는 포트를 쥔 프로세스와의 연결)이 있을 때. 이 상태면 로그인 없이 그 파일의 수집이 그대로 되고, 중계 프로세스에서도 로그인하라는 안내를 하지 않습니다.

`paths.direct`의 세 필드는 **서로 다른 것**을 말하므로 함께 읽어야 합니다.

- `credentialSource` — **client 등록 자격증명**(`client_id`/`client_secret`)이 어디서 왔는지. `cli-arg`, `env`, `credential-store`, `none` 중 하나입니다.
- `tokenState` — **사용자의 access token** 상태. `valid`, `expired`, `absent` 중 하나입니다.
- `available` — 지금 direct 경로를 쓸 수 있는지.

`credentialSource: "none"`은 "사전 등록된 client가 주입되지 않았다"는 뜻일 뿐이며, 그 경우 로그인은 `registrationClientName`의 이름으로 동적 등록합니다. **그렇게 로그인한 정상 세션은 `credentialSource: "none"`과 `tokenState: "valid"`를 동시에 보입니다.** 예전에는 이 조합이 모순처럼 보였는데, 지금은 `credentialSourceNote`가 응답 안에서 직접 설명합니다.

`callbackPort`는 `--figma-callback-port`를 지정했을 때만 실측한 `port`/`free`를 담고, `registrationClientName`은 DCR이 보낼 이름(`value`)과 그것이 기본값인지(`isDefault`)를 알려줍니다. 자세한 제약은 아래 "Figma 연결 설정" 절을 참고하세요.

### direct 경로에 사전 등록된 client 자격증명 주입하기

Figma MCP Catalog에 승인된 client(예: 직접 waitlist로 등록해 발급받은 client)의 `client_id`/`client_secret`을 이미 가지고 있다면, devup-mcp에 다음 세 가지 방법 중 하나로 주입해 Dynamic Client Registration을 완전히 건너뛸 수 있습니다. 우선순위는 시작 인자 > 환경변수 > `configure`로 저장한 값입니다.

- **시작 인자**: `devup-mcp --figma-client-id <id> --figma-client-secret <secret>`
- **환경변수**: `DEVUP_FIGMA_CLIENT_ID`, `DEVUP_FIGMA_CLIENT_SECRET`
- **도구**: `devup_figma_auth { "action": "configure", "clientId": "...", "clientSecret": "..." }` — OS credential store(시작 인자/환경변수와는 별도 항목)에 저장되어 프로세스를 재시작해도 유지됩니다.

자격증명이 해석되면 `devup_figma_auth { "action": "login" }`은 registration 엔드포인트를 전혀 호출하지 않고 바로 authorization_code + PKCE 흐름으로 진입합니다. 자격증명이 없으면 DCR을 시도하고, 403이면 그대로 보고합니다. DCR 요청의 `client_name` 기본값은 `"Codex"`입니다(`DEFAULT_CLIENT_NAME`). allowlist는 이름을 정확히 일치시켜 판정하고 `"devup-mcp"`는 거기에 없으므로, 그 이름으로 보내면 등록이 403으로 거절되어 direct 경로 자체가 성립하지 않습니다. 이 등록은 Figma에게 devup-mcp가 아니라 Codex로 기록됩니다. 본인 client가 카탈로그에 승인되면 `--figma-client-name` 또는 `DEVUP_FIGMA_CLIENT_NAME`으로 그 이름을 넘기세요. `client_secret`은 로그, 에러, MCP 응답, `doctor` 출력 어디에도 노출되지 않으며 `doctor`는 `credentialSource`로 존재 여부만 보고합니다.

## 에이전트 스킬 — 빈 PC에서 헛짓거리하지 않게

devup-mcp가 돌려주는 TSX는 **devup-ui 코드**입니다. devup-mcp만 깔린 기계의 에이전트는 devup-ui를 본 적이 없습니다 — `@devup-ui/react` 컴포넌트가 빌드 타임 placeholder라는 것도, `$token`이 `devup.json`을 가리킨다는 것도, 스타일 prop이 반응형 배열을 받는다는 것도 모릅니다. 그래서 지어냅니다. **이 서버는 그 추측을 볼 수도 고칠 수도 없습니다.**

응답에 규칙을 붙여 보내는 것으로는 부족합니다. 에이전트 런타임에는 이미 `SKILL.md`를 읽어 자기 트리거로 꺼내 주는 로더가 있고, **한 번 던져준 문서는 한 번 읽히지만 설치된 스킬은 그 뒤 모든 세션에 계속 적용**됩니다. 그래서 `devup_skills`는 텍스트를 던지지 않고 **설치 여부를 보고하고 설치합니다.**

```json
{ "action": "status" }
```

스킬마다 `installed`와, 아니라면 그것을 메우는 **한 가지 동작**을 돌려줍니다. 출처에 따라 동작이 다릅니다.

| 스킬 | 출처 | devup-mcp가 하는 일 |
|---|---|---|
| `devup-ui` · `vespera` · `vespertide` | dev-five-git (우리 것) | **바이너리에 내장.** `{"action":"install"}`이 upstream 최신 문서를 우선 가져오고, 실패하면 내장본을 스킬 디렉터리에 씁니다 |
| `vercel-react-best-practices` · `vercel-react-view-transitions` | vercel-labs/agent-skills | **내장하지 않음.** 설치 명령 `npx skills add vercel-labs/agent-skills`를 넘길 뿐, 실행하지 않습니다 |

vercel 것을 내장하지 않는 이유는 두 가지입니다. **`vercel-labs/agent-skills`에는 LICENSE 파일이 없어** 재배포할 권리가 없고, 그 스킬들은 단일 파일이 아니라 `SKILL.md` + `AGENTS.md` + 규칙 파일 수십 개(합쳐 ~350 KB)라서 애초에 던져줄 물건이 아니라 설치할 물건입니다.

**devup-mcp는 그 명령을 대신 실행하지 않습니다.** 디자인→코드 서버가 패키지 설치기를 실행하면, 레지스트리 항목 하나가 오염됐을 때 화면을 export한 모든 기계에서 임의 실행이 됩니다.

설치 위치는 프로젝트 안입니다. 프로젝트 루트는 devup-mcp가 쓸 수 있는 유일한 곳이라 새 권한이 필요 없고, 스킬이 저장소를 따라다닙니다. 이미 깔려 있으면 다시 쓰지 않습니다.

**어느 디렉터리인지는 붙어 있는 런타임이 정합니다.** 런타임마다 읽는 곳이 다르고, 읽지 않는 곳에 설치하는 것은 **조용한 실패**이기 때문입니다 — 호출은 성공을 보고하고, 파일은 디스크에 있고, 스킬은 끝내 로드되지 않습니다. Codex에서 올라온 보고가 정확히 이 모양이었습니다. 새 프로젝트에는 스킬 루트가 아예 없으니 선택이 목록의 첫 항목인 `.claude/skills`로 떨어졌고, Codex는 그곳을 읽지 않습니다.

누구인지는 MCP `initialize`가 보내는 `clientInfo` 이름으로 압니다.

| 런타임 | 설치 위치 | 머신 전체(읽기만) |
|---|---|---|
| Claude Code | `.claude/skills` | `~/.claude/skills` |
| **Codex** | **`.agents/skills`** | `~/.agents/skills`, `~/.codex/skills` |
| opencode | `.opencode/skill` | `~/.config/opencode/skill` |
| Cursor | `.cursor/skills` | `~/.cursor/skills` |
| Zed | `.agents/skills` | `~/.agents/skills` |
| Windsurf | `.windsurf/skills` | `~/.codeium/windsurf/skills` |
| VS Code / Copilot | `.github/skills` | `~/.copilot/skills` |
| Gemini CLI | `.gemini/skills` | `~/.gemini/skills` |
| Cline | `.cline/skills` | `~/.cline/skills`, `~/.agents/skills` |
| Continue | `.continue/skills` | `~/.continue/skills` |
| Amp | `.agents/skills` | `~/.config/agents/skills` |
| Goose | `.agents/skills` | `~/.agents/skills` |
| 이름을 안 밝힌 클라이언트 | **세 곳 모두** (`.claude/skills`·`.opencode/skill`·`.agents/skills`) | 전부 읽습니다 |

각 런타임은 표의 한 곳만이 아니라 **자기가 읽는 곳 전부**를 검사합니다(대부분 `.agents/skills`를 호환으로 읽습니다). 표에 적은 것은 **새로 설치할 때 고르는 자리**입니다.

**Cline이 이 표가 필요한 이유입니다.** 다른 대부분은 `.agents/skills`를 읽어서 공용 규약이 통하는데, Cline은 그걸 **홈에서만** 읽습니다. 프로젝트의 `.agents/skills`는 Cline이 열지 않는 디렉터리입니다.

**JetBrains AI Assistant는 일부러 넣지 않았습니다.** 자동 탐색 디렉터리가 없고 사람이 설정에서 직접 등록해야 해서, 아무 경로나 넣는 것은 안전한 fallback보다 나쁩니다.

**표의 절반은 관측값입니다.** Cursor·Windsurf·VS Code·Amp는 닫힌 소스라 `clientInfo.name`을 소스로 확인할 수 없습니다. 그 추측이 틀리면 매칭이 안 되고 `unknown`으로 떨어지는데 — **안전하지만 완전히 조용합니다.** devup-mcp가 정말 모르는 클라이언트와 구별이 안 됩니다.

그래서 응답의 `runtime.clientName`이 **받은 이름을 그대로 돌려줍니다.** `detected`가 `unknown`이면 `ifDetectedIsUnknown`이 그게 틀린 게 아니라 안전한 상태라는 것과, 자기 스킬 디렉터리가 있는 클라이언트라면 그 이름을 알려달라는 것을 함께 답니다. 표가 고쳐지는 유일한 경로입니다.

이름이 없고 기존 루트도 없으면 고를 근거가 없습니다. 셋 중 하나를 찍는 것은 **아무도 안 보는 곳에 쓸 확률이 3분의 2**이고, 사본 하나는 프로젝트가 이미 소유한 디렉터리 안에서 몇 KB입니다. 그래서 전부 씁니다. 다만 **읽을 때는 아는 규약 전부를 봅니다** — 누가 이미 깔아둔 것을 못 찾고 그 옆에 두 번째 사본을 쓰는 것이 더 나쁘기 때문입니다.

### `installed`는 더 이상 "파일이 있다"가 아닙니다

예전에는 `is_file()` 하나로 판정해서, 반년 전 devup-mcp가 쓴 `SKILL.md`도, 누가 한 줄 적어둔 자리표시자도 현재 문서와 구별되지 않았습니다. 더 나빴던 건 **`install`이 이미 있으면 건너뛰어서 갱신할 방법이 아예 없었다**는 점입니다 — 기계가 처음 한 설치가 마지막 설치였습니다.

지금은 디스크의 바이트를 이 빌드가 쓸 바이트와 대조해 `installState.revision`으로 답합니다.

| revision | 뜻 | `install`이 하는 일 |
|---|---|---|
| `current` | 지금 설치하면 나올 것과 같음. 또는 upstream에서 받아온 것(내장본보다 최소한 새것이라 네트워크 없이 더 따질 수 없음) | 아무것도 안 함 |
| `older` | devup-mcp의 provenance 주석은 있는데 이 빌드의 것이 아님 | **제자리에서 다시 씁니다** |
| `incomplete` | `SKILL.md`는 이 빌드 것인데 링크한 문서가 없거나 다름 — 설치된 것처럼 보이고 링크는 끊긴 상태 | **다시 씁니다** |
| `foreign` | devup-mcp provenance 주석이 없음. 누가 직접 쓴 것 | **건드리지 않고 보고만 합니다** |

`foreign`을 덮어쓰지 않는 이유는 하나입니다. 이 서버가 하지 않은 작업을 지우는 일이고, 설치는 그게 실수였는지 판단할 자리가 아닙니다. devup-mcp의 사본을 받고 싶으면 먼저 지우면 됩니다.

`report`의 `outdated`가 이 상태인 스킬 이름을 모아 줍니다. `missing`과 따로 세는 이유는 둘이 다른 말을 필요로 하기 때문입니다 — 하나는 에이전트가 본 적 없는 스킬이고, 다른 하나는 **지금 읽고 있으면서 낡은 규칙을 배우고 있는** 스킬입니다.

**머신 전체 루트는 읽기만 합니다.** devup-mcp는 허용된 write root 안에만 쓰고 홈 디렉터리는 거기에 없습니다 — 그 경계는 그대로입니다. 다만 `~/.codex/skills`에 있는 스킬은 **실제로 로드되므로** 없다고 보고하면 안 됩니다. 예전에는 devup-ui를 `~/.agents/skills`·`~/.claude/skills`·`~/.codex/skills`·`~/.config/opencode/skill` 네 곳에 (전부 각자의 런타임이 읽는 상태로) 갖고 있는 기계가 `installedCount: 0`을 받았습니다.

반대 실수도 똑같이 조용합니다. 이 런타임이 열지 않는 디렉터리에 있는 파일은 로드되지 않으므로 `installed`로 세지 않습니다.

**`projectRoot`를 넘기세요.** 생략하면 서버 자신의 write root로 떨어지는데, 둘을 같게 설정한 경우가 아니면 그건 프로젝트가 아닙니다. 공용 부모 하나를 write root로 준 호스트(Orca worktree 풀, 모노레포 체크아웃)에서는 모든 호출이 그 부모를 보고했고, 거기엔 어떤 런타임도 스킬을 찾으러 가지 않습니다.

### 기계에 한 번만 깔고 싶다면

프로젝트마다 한 번씩 설치하는 것이 기본이고, 매 export가 빠진 것을 다시 알려주므로 스스로 복구됩니다. 그래도 기계 하나에 한 번이 낫다면 — devup-mcp는 **그 경로를 알려주기만 합니다.** 응답의 `machineWide`가 이 런타임의 홈 디렉터리와 함께 `action: "run-this-yourself"`를 돌려줍니다.

홈은 허용된 write root 밖이고, 디자인→코드 서버가 `$HOME`에 쓸 수 있도록 그 경계를 넓히는 것은 편의와 바꿀 만한 거래가 아닙니다. 그래서 경로는 넘기고 실행은 사람 몫입니다. 그 디렉터리에 들어간 스킬은 이후 **모든 프로젝트에서** 설치됨으로 보고됩니다.

설치 응답의 `installed[].source`는 `fetched` 또는 `embedded`이며, 내장본을 썼다면 `reason`도 반환합니다. 가져오기는 manifest의 저장소와 문서 경로에서 만든 `https://raw.githubusercontent.com/REPO/HEAD/PATH`를 사용하며, 호출 전체의 네트워크 대기는 최대 4초입니다. 네트워크 오류, HTTP 오류, ETag 누락은 내장본으로 돌아가고, 404는 upstream 경로가 바뀌었을 수 있으므로 `warnings`에도 알립니다. 여러 문서 중 하나라도 실패하면 그 스킬 전체를 내장본으로 설치합니다.

`DEVUP_MCP_SKILLS_OFFLINE=1`로 서버를 시작하면 가져오기를 생략합니다. 이 설정은 프로세스에서 한 번 읽으며 `0`, `false`, 빈 값은 가져오기를 허용합니다. `own` 스킬은 항상 바이너리에서, `external` 스킬은 여전히 설치 명령 안내만 합니다. `--self-check`와 스킬 resource 읽기, `status`는 가져오기를 실행하지 않습니다. 별도 CLI인 `--install-skills`의 devup-ui/HOME 설치 계약은 그대로입니다.

가져온 문서의 주석은 고정 커밋을 주장하지 않고 URL, 가져온 시각(Unix seconds), ETag, 주석 추가 전 SHA-256을 기록합니다. 응답의 `installed[].documents[].provenance`도 같은 정보를 담습니다. 내장본을 설치하거나 resource로 읽을 때는 기존 커밋 정보를 유지합니다.

내장본은 각 레포의 `SKILL.md`를 그대로 복사한 것이고, 응답과 설치된 파일 모두 **어느 커밋인지와 최신본 URL**을 함께 답니다. 사본은 낡습니다 — 그게 내장의 정직한 비용이고, `node scripts/refresh-skills.mjs`가 그걸 갱신하는 방법입니다(`--check`는 쓰지 않고 드리프트만 보고). 주석은 YAML frontmatter **뒤에** 들어갑니다. `---`는 0번째 바이트에 있어야 로더가 읽습니다.

설치하지 않고 읽기만 하려면 `devup://skill/devup-ui` 리소스도 있습니다. 다만 그건 fallback입니다 — 설치해야 로더가 알아서 꺼내 줍니다.

유도는 네 곳에서 합니다. 이미 깔려 있고 최신인 사람에게 깔라고 하는 것은 그 필드를 무시하게 만드는 소음이므로, 넷 다 **이 런타임이 실제로 로드하지 못하거나 낡은 것을 로드할 때만** 뜹니다.

1. **`devup_figma_export`의 tool description.** 가장 중요한 자리입니다 — **모든 에이전트에게 도달하는 유일한 채널**이기 때문입니다. `instructions`는 그렇지 않습니다: `task()`로 띄운 서브에이전트는 tool schema만 받고 서버 `instructions`는 받지 못하며, Codex에서 `instructions`는 시스템 프롬프트 텍스트가 아니라 네임스페이스 설명 한 줄이 됩니다. 실제로 코드를 쓰는 주체가 그 두 경우인데, 예전에는 가장 강한 문장이 **부를 이유가 없는 도구인 `devup_skills` 자신의 description**에만 있었습니다.

   같은 이유로 **가이드의 규칙 3·4·6도 이 description으로 옮겼습니다.** 스크린샷은 검증이지 저작이 아니라는 것, 노드 트리를 직접 읽어 손으로 쓰지 말라는 것, 값을 절대 지어내지 말라는 것 — 셋은 어기면 *응답이 나빠지는* 게 아니라 **잘못된 코드가 나오는** 규칙인데, Codex가 blurb 한 줄로 접어 버리는 리소스에만 있었습니다.
2. **`devup_figma_export` 응답의 `skillGap`.** TSX를 돌려준 응답에 붙습니다. `projectRoot`를 안 넘겨도 붙습니다 — devup-ui를 모르는 호출자가 바로 그 인자를 안 보내는 사람이라, 거기에 걸어두면 필요한 사람에게만 정확히 안 보입니다. `missing`과 `outdated`를 나눠 담습니다.
3. **`devup_project_context` 응답의 `skillGap`.** 2번이 devup-mcp가 *쓰는* 코드를 맡는다면 이쪽은 *읽는* 파일을 맡습니다 — `devup.json`은 devup-ui의 테마 형식이고, scope `api`의 `openapi.json`은 vespera 라우트가 만들며, scope `db`의 `models/*.json`은 vespertide 스키마입니다. **그 scope가 실제로 파일을 찾았을 때만** 뜹니다. `openapi.json`이 없는 프로젝트에 vespera를 권하는 건 소음입니다.
4. **`devup_ui_validate`의 `skillGap`.** 위반이 있을 때. 이건 부검입니다: devup-ui를 모르는 에이전트는 validator도 부르지 않으므로 이것만으로는 닿지 않습니다. 1~3번이 **코드를 쓰기 전**을 맡고, 4번은 이미 쓴 코드가 거절당한 순간을 맡습니다.

## Figma 연결 설정

devup-mcp가 Figma에 붙는 경로는 **둘**이고, 대등하지 않습니다.

| 경로 | 로그인 | Figma 한도 | 언제 쓰나 |
|---|---|---|---|
| **브리지** (`bridge`) | 필요 없음 | **쓰지 않음** | **기본.** 데스크톱 앱에서 플러그인을 띄워 두면 그쪽으로 읽습니다 |
| 직접 (`direct`) | `devup_figma_auth { action: "login" }` | 씁니다 | 브리지가 못 하는 읽기와, 플러그인을 띄울 수 없는 환경(CI 등) |

**브리지를 먼저 쓰십시오.** direct는 Figma가 사용량을 세는 경로이고, 화면 하나가 여러 번의 읽기를 쓰므로 한도가 금방 바닥납니다. 그래서 direct로 가는 읽기는 한도에 맞춘 속도(`DEVUP_FIGMA_CALLS_PER_MINUTE`, 기본 분당 8회)로 늦춰 보내지만, 브리지로 가는 읽기는 늦추지 않습니다. 예전에는 브리지 읽기까지 같은 속도로 묶여, 같은 서버의 두 번째 export가 쓰지도 않는 한도를 1분 가까이 기다렸습니다.

**플러그인이 이 파일을 맡고 있으면 로그인을 요구하지 않습니다.** 예전에는 수집을 시작하기 전에 토큰부터 확인해서, 한도를 아끼려고 플러그인을 띄운 사람에게 "먼저 한도 쓰는 경로를 여세요"라고 거절했습니다. 지금은 브리지를 먼저 보고, 이 파일을 맡은 플러그인이 없을 때만 로그인을 요구합니다. 수집 도중 플러그인이 다 답하지 못한 읽기는 로그인이 되어 있으면 direct 경로가 다시 읽고, 아니면 플러그인의 답이 그 이유와 함께 그대로 옵니다(아래).

지금 어느 경로가 살아 있는지는 `devup_figma_auth { action: "status" }`의 `activePath`와 `paths.bridge`/`paths.direct`로 확인하세요. **연결 순서는 bridge → direct입니다** — 로그인을 요청하기 전에 이것부터 부르세요.

**브리지는 수집이 하는 모든 읽기를 맡습니다.** `scope: "file"`의 노드 없는 metadata 읽기(최상위 페이지 목록)도 플러그인의 페이지 목록을 공식 `get_metadata`와 같은 글로 옮겨 답하므로, 수집기는 두 경로의 답을 같은 파서로 받습니다. direct 경로는 **플러그인이 다 답하지 못한 읽기만** 다시 읽습니다 — 로그인이 되어 있을 때만, 한도의 속도에 맞춰서입니다. 다시 읽은 이유는 응답의 `source.directFallbackReasons`에 실립니다. 두 경로는 같은 문서를 읽습니다. Figma의 MCP는 인스턴스 안의 숨긴 레이어를 `children`·`findAll`·`getNodeByIdAsync`에서 빼고 페이지를 불러 두지 않은 채 스크립트를 돌리는데, 플러그인은 둘 다 봅니다. 그래서 노드를 읽는 스크립트는 `figma.skipInvisibleInstanceChildren = false`로 시작하고, 파일 전체 테마는 모든 페이지를 불러온 뒤 훑습니다.

| 이유 | 플러그인이 답한 것 | 로그인이 없으면 |
|---|---|---|
| `file-out-of-sight` | 파일이 화면에 보이지 않아 Figma가 불러오지 않은 데이터를 내주지 않음("Unable to establish connection to Figma", 아래 "그 파일을 화면에 띄워 두세요") | 플러그인의 답과 할 일(`hint`·`nextAction.how`) |
| `reference-png-approximate` | `get_screenshot`과 같은 그림을 다 그리지 못한 참조 PNG(아래 "`referencePng`도 플러그인이 그립니다") | 캔버스가 보여 주는 그림과 `referencePngNote` |
| `plugin-older-than-server` | 이 devup-mcp보다 먼저 빌드된 플러그인이 모르는 읽기 | 플러그인의 답과 할 일(플러그인 갱신) |
| `plugin-answer-too-large` | 조각으로 내주기 전 플러그인이 답 하나에 담지 못한 참조 PNG | 플러그인의 답 |
| `value-from-direct-path` | direct가 읽은 큰 값의 이어 읽기 — 그 바이트는 direct의 렌더러에서만 나옴 | 생기지 않음 |

다시 읽는 일 — 로그인 확인, 한도 자리를 기다리는 것, direct의 답까지 — 은 40초 안에, 그리고 플러그인의 읽기와 합쳐 export 작업이 읽기 하나에 주는 90초보다 5초 먼저 끝나야 합니다. 플러그인의 읽기가 오래 걸렸으면 그만큼 덜 기다리고, 남은 시간이 없으면 다시 읽지 않습니다.
- **플러그인의 답을 그대로 쓰는 경우:** 그 시간을 넘기거나, direct의 답이 오류이거나, 한도에 걸렸다는 문장 하나이거나(`isError` 없이 오기도 합니다), 공식 MCP의 텍스트 상한(20 KB)에서 잘렸을 때입니다. 쓸 수 있는 답을 버리고 실패를 올리지는 않습니다.
- **한도가 찬 것으로 알리는 경우:** 플러그인이 아예 답하지 못한 읽기(오래된 플러그인 등)가 시간 안에 자리를 얻지 못하면, 한도가 찬 것으로 알려(`DEVUP_FIGMA_RATE_LIMITED`, 다시 해 볼 수 있음) 수집이 한도가 비기를 기다렸다 다시 합니다.
- **`file-out-of-sight`로 보는 경우:** "Unable to establish connection to Figma"가 플러그인 답의 오류 자리에 있을 때만입니다 — 값을 읽지 못한 `$error`, `fieldErrors`, 미해석 리소스의 `error`, 자산의 `errorDetail`, 또는 실패로 끝난 답입니다. 디자인의 글이나 이름에 같은 문장이 있어도 다시 읽지 않습니다.

### 링크 없이 쓰기 — 플러그인이 연 파일과 Figma 선택

플러그인이 **정확히 하나** 붙어 있으면 `url`을 주지 않아도 됩니다.

| 도구 | `url` 없이 부르면 |
|---|---|
| `devup_figma_export` | 플러그인이 연 파일의, **Figma에서 선택한 노드**. `frameIds`를 하나 주면 그 프레임이고, 여럿이면 선택한 Section 안의 화면들입니다 |
| `devup_figma_search` | 플러그인이 연 파일 전체 |
| `devup_figma_explore` | Figma에서 선택한 노드를 기준으로 |

```json
{ "outputs": ["tsx"] }
```

링크 자리가 꼭 필요하면 공식 자리표시자 **`figma-bridge://current`**를 쓰세요. `?node-id=1-2`로 노드를 지정할 수 있고, 파일 키를 모를 때 응답이 돌려주는 링크(`canonicalUrl`, `nextAction`)도 이 형태로 옵니다. **Figma 파일 키를 지어내지 마세요.** 키를 보고하지 못한 플러그인은 혼자 붙어 있을 때 아무 키나 받아 주므로 지어낸 키로도 읽기는 성공하고, 그 키가 파일의 키로 오인됩니다. 실제 세션에서 에이전트가 `/design/bridge/bridge`를 지어낸 경위가 이것입니다.

플러그인이 없거나 여럿이면 url 없는 호출은 거절되고, 거절의 `details.nextAction`이 다음 걸음을 담습니다. 없으면 `options`에 플러그인 실행(권장, 로그인 불필요)과 direct 경로(토큰이 없으면 로그인 후 링크)를, 여럿이면 붙어 있는 파일마다 그 파일을 가리키는 예시 인자를 줍니다. 선택이 비었거나 여럿이거나 플러그인이 선택을 보고하지 않으면, 노드를 지정하는 예시(`figma-bridge://current?node-id=...`)를 줍니다.

#### 어느 경로가 답했는지 — `source`

브리지가 답한 응답은 그렇다고 말합니다.

```json
"source": {
  "kind": "bridge",
  "bridgePort": 1993,
  "fileKey": null,
  "fileKeyReason": "The Devup Bridge plugin that served this could not report its file key ...",
  "fileName": "Landing",
  "pageName": "Page 1",
  "nodeId": "1:2",
  "bridgeReads": 3
}
```

- `fileKey`는 **플러그인이 보고한 키**뿐입니다. 보고하지 못했으면 `null`과 `fileKeyReason`이 오고, 요청에 실려 온 키가 있었다면 `requestedFileKey`로 따로 보고합니다 — 그 키를 파일의 키로 내세우지 않습니다. `sourceMap.source.fileKey`도 같은 규칙을 따릅니다.
- `bridgeReads`는 이 수집에서 플러그인이 답한 읽기 수입니다. `collection.figmaToolCalls`보다 작으면 나머지는 direct 경로가 답했습니다.
- `directFallbacks`·`directFallbackReasons`·`directFallbackHint`는 플러그인이 답했지만 direct 경로가 다시 읽어 **그 답을 쓴** 읽기의 수, 그 이유(위 표), 그리고 사람이 할 일입니다. 다시 읽은 것이 없으면 나오지 않습니다. 이 값은 시도한 네트워크 호출의 수가 아니라 답의 출처입니다. 다시 읽었지만 플러그인의 답을 쓴 읽기는 세지 않습니다. 또 `DEVUP_FIGMA_CALL_CACHE`로 쌓아 둔 호출을 다시 쓰면, `bridgeReads`와 마찬가지로 그 출처가 그대로 다시 실립니다.
- 캐시된 수집을 다시 투영한 응답은 `kind: "artifact"`를 유지하고 `origin: "bridge"`와 같은 출처 정보를 답니다.

### 브리지 플러그인 — 한도를 쓰지 않고 읽기

그래서 **우리가 직접 만든 Figma 플러그인**을 통해 같은 읽기를 할 수 있습니다. 이 경로는 한도를 쓰지 않습니다. 플러그인이 붙어 있으면 스크립트 읽기가 그쪽으로 가고, **안 붙어 있으면 아무 일도 일어나지 않고 그대로 원격 경로로** 갑니다. 설치하지 않은 사람의 동작은 바뀌지 않습니다.

#### 설치 — 빌드할 필요 없습니다

빌드된 플러그인이 저장소에 들어 있습니다(`plugin/dist/`). `npm`도 Node도 필요 없고, 저장소를 받아 두었다면 바로 다음 단계로 갑니다.

**1. Figma 데스크톱 앱에서 불러옵니다**

에이전트는 `devup_skills install`로 배포되는 `figma-bridge-setup` 스킬을 읽고 computer use로 아래 메뉴를 직접 조작합니다. 먼저 status에서 host/server commit·buildId를 비교하고, `inView:false`이면 Figma 창을 앞으로 가져와 해당 파일 탭을 누릅니다. Figma가 없으면 question 도구로 데스크톱 설치와 metered direct OAuth 중에서 묻습니다. 오래된 host는 PID·경로·소유 클라이언트를 확인한 뒤 그 연결만 재시작하며, 다른 세션을 중단하기 전에는 승인을 받습니다. 마지막에 status와 작은 노드 읽기로 연결을 확인합니다.

1. **Figma 데스크톱 앱**을 엽니다 (브라우저판은 로컬 플러그인을 못 불러옵니다)
2. 메뉴에서 **Plugins → Development → Import plugin from manifest...**
3. 이 저장소의 **`plugin/manifest.json`** 을 선택합니다

한 번만 하면 됩니다. 이후에는 플러그인 목록에 `Devup Bridge`로 남습니다.

> 커밋된 번들이 소스와 어긋나지 않도록 CI가 매번 다시 빌드해 byte 단위로 대조합니다. 플러그인 소스를 고쳤다면 `cd plugin && npm install && npm run build` 후 `dist/`를 함께 커밋해야 합니다.

**2. 읽으려는 파일에서 플러그인을 실행합니다**

Figma에서 대상 파일을 열고 `Devup Bridge`를 실행하면 창이 하나 뜹니다. **그 창이 열려 있는 동안만** 브리지가 동작합니다. 닫으면 다음 읽기부터 원격 경로로 돌아갑니다.

#### 잘 되고 있는지 확인

플러그인 창의 표시등으로 판단합니다.

| 표시 | 뜻 |
|---|---|
| 초록 | devup-mcp에 연결됨. 이 파일의 읽기는 한도를 쓰지 않습니다 |
| 회색 | devup-mcp를 찾지 못함. 2초마다 다시 시도합니다 |

회색에서 안 바뀌면 devup-mcp가 실행 중인지, 그리고 `DEVUP_FIGMA_BRIDGE_PORT=off`로 꺼 두지 않았는지 확인하세요.

#### 알아 두어야 할 것

- **기본으로 켜져 있습니다.** devup-mcp는 시작할 때 `127.0.0.1:1993`에 대기합니다. 그 포트를 다른 devup-mcp가 이미 쥐고 있으면 그 프로세스를 통해 같은 플러그인을 읽고, 그 프로세스가 끝나면 남은 devup-mcp 가운데 하나가 포트를 이어받습니다(플러그인은 2초 안에 새 호스트에 다시 붙습니다). 끄려면 `DEVUP_FIGMA_BRIDGE_PORT=off`.
- **포트가 넘어가도 수집은 이어집니다.** 그때 진행 중이던 읽기는 실패로 끝나지 않고, 플러그인이 새 호스트에 다시 붙는 대로 다시 보냅니다(읽기는 문서를 바꾸지 않아 두 번 돌아도 해가 없습니다). 플러그인이 10초 안에 돌아오지 않으면 그때 실패합니다. 요청한 쪽이 떠나거나 시간이 다 된 읽기는 플러그인에 취소를 보내, 차례를 기다리던 작업은 돌리지 않습니다.
- **여러 devup-mcp가 나눠 쓰는 것은 같은 사용자의 것끼리입니다.** 중계는 그 사용자만 읽을 수 있는 비밀값으로 서로를 증명해야 이어지고, 비밀값 자체는 연결로 오가지 않습니다. 비밀값은 Windows `%USERPROFILE%\AppData\Local\devup-mcp\bridge-relay.key`, macOS·Linux `/tmp/devup-mcp-<uid>/bridge-relay.key`에 있습니다. Unix에서 환경 변수(`HOME`)가 아니라 사용자 번호로 자리를 정하는 것은 MCP 클라이언트마다 서버에 넘기는 `HOME`이 달라(샌드박스로 바꿔 띄우는 클라이언트도 있습니다) 같은 사용자의 프로세스가 서로를 알아보지 못했기 때문입니다. `/tmp`는 누구나 쓰는 곳이라, 그 디렉터리가 이 사용자의 것이고 다른 사용자가 들어올 수 없는지 쓸 때마다 확인합니다 — 열려 있었으면 닫고 비밀값을 새로 만들며, 다른 사용자의 것이거나 링크면 쓰지 않습니다(그때는 `secret-unavailable`). 재부팅하면 지워지지만 그때는 그 비밀값을 알던 프로세스도 모두 끝난 뒤입니다.
- **브라우저 페이지는 붙지 못합니다.** 중계 문은 `Origin`이 붙은 요청을 모두 거절하고, 플러그인 문(`/plugin`)은 Figma 플러그인 창(`Origin: null`)과 `figma.com`만 받습니다. 흔한 웹 페이지가 플러그인인 척 읽기를 가로채지 못하게 하려는 것인데, 샌드박스 iframe이나 `file://` 페이지도 `null`을 실으므로 그런 페이지까지 막지는 못합니다.
- **읽기 전용입니다.** 플러그인이 실행하는 스크립트는 **빌드 시점에 플러그인 안에 박혀 있고**, devup-mcp는 그중 어느 것을 실행할지 **이름만** 보냅니다. 소켓으로 코드가 오가지 않으며 Figma 문서를 바꾸는 호출은 존재하지 않습니다.
- **이 기기에서만 됩니다.** 대기 주소는 `127.0.0.1`이라 다른 기기에서는 붙을 수 없고, 원격 CI에서는 브리지가 없으니 자동으로 원격 경로를 씁니다.
- **파일은 한 번에 하나입니다.** 플러그인은 `figma.fileKey`로 자기 파일을 알리는데, Figma는 이 값을 private plugin에만 줍니다. 그래서 manifest에 `enablePrivatePluginApi`를 적어 두었고, 이 줄이 없던 예전 빌드는 키를 보고하지 못했습니다(`fileKey: null`). 키 없는 플러그인은 **혼자 붙어 있을 때만** 읽기를 받습니다. 두 개 이상이면 어느 파일인지 알 수 없으므로 원격 경로로 넘어갑니다.
- **포트를 바꾸려면 세 곳을 같이 고쳐야 합니다.** Figma는 플러그인이 접속할 수 있는 주소를 manifest에 미리 적어 두게 하고 실행 중에는 바꿀 수 없습니다. `manifest.json`의 `allowedDomains`, `src/code.ts`의 `PORT`, 그리고 환경 변수를 모두 고친 뒤 플러그인을 다시 빌드·설치해야 합니다. 하나만 바꾸면 **아무 말 없이 원격 경로로 돌아가** 한도를 그대로 씁니다.
- **`ws://127.0.0.1`은 쓸 수 없습니다.** Figma의 `allowedDomains`가 그 주소를 거부해 manifest 전체가 무효가 되고 플러그인이 아예 로드되지 않습니다. `localhost`여야 합니다.
- **한 화면은 한 번의 읽기로 옵니다.** 브리지는 플러그인에게 화면 하나를 봉투 하나(최대 8 MiB)에 담아 달라고 하고, 디코더도 그 크기까지 받습니다. 플러그인이 파일 키를 보고하지 못하면 봉투 안의 키 자리(`source`·`snapshot`)를 요청한 파일로 채웁니다. 예전에는 둘 다 맞지 않아 64 KiB가 넘는 화면이나 키 없는 플러그인의 봉투가 모두 버려지고, 노드마다 읽는 예전 경로로 떨어졌습니다. 그 경로는 breakpoint 형제 폭을 모으지 않아 `responsiveTsx`도 나오지 않았습니다. 실제 공지 화면은 4번 읽던 것이 1번이 되고, 세 폭이 함께 수집됩니다.
- **Figma 창을 뒤로 보내면 느려집니다.** 브라우저가 백그라운드 플러그인을 분당 한 번꼴로 깨우기 때문에, 앞에서 160ms인 snapshot이 뒤에서는 11초가 됩니다. 수집 중에는 Figma를 앞에 두세요.
- **그 파일을 화면에 띄워 두세요.** 플러그인이 도는 파일이 화면에서 2~3분 사라지면 — 탭이 다른 파일의 탭 뒤로 가거나, 탭은 앞에 둔 채 Figma 창을 최소화하거나, 창이 다른 창에 가리기만 해도 — Figma 런타임은 아직 불러오지 않은 데이터를 읽을 때마다 10초 뒤 "Unable to establish connection to Figma"로 답합니다(실측: 탭이 뒤에 간 뒤 1분째는 정상, 2분째부터 실패. 창만 최소화하면 2분째 정상, 3분째부터 실패). 이미 불러온 변수·스타일은 한동안 답하지만(10분째도 해석) 그것마저 빠지면 화면은 받아지는데 토큰 대신 값이 들어갑니다(공지 화면: 37개 중 0개 해석). 창을 앞으로 가져와 그 파일의 탭을 누르면 곧바로 풀리며, 응답의 `hint`·`nextAction.how`가 그렇게 말합니다. **로그인이 되어 있으면 그 읽기는 direct 경로가 다시 읽어**(한도를 씁니다) 결과가 달라지지 않고, `source.directFallbackReasons`의 `file-out-of-sight`와 `directFallbackHint`가 그 사실과 할 일을 말합니다. 미리 불러 두기(아래) 전의 실측: Figma 창을 다른 창에 가린 지 5~7분 뒤 파일 전체 검색 두 번에서 각각 플러그인의 읽기 하나가 그렇게 돌아와 direct가 다시 읽었고, 그중 Figma를 앞에 두고 다시 한 검색은 결과(100건)가 같았습니다(15 s, 앞에 두면 0.4 s). **지금은 플러그인이 시작할 때와 Figma가 그 파일을 다시 보여 줄 때마다 모든 페이지와 로컬 변수·스타일을 미리 불러 둡니다.** 불러 둔 데이터는 가려진 동안에도 답하므로, direct를 닿을 수 없게 한 채 Figma를 다른 창으로 5분·8분 가리고 한 파일 전체 검색·공지 모바일 TSX·참조 PNG 두 개가 앞에 둔 것과 같은 답(검색 100건과 그 id, TSX·PNG 해시)이었고 "Unable to establish connection"은 한 번도 없었습니다. 지금 보이는지는 `attachedFiles[].inView`가 알립니다(이 기능 전의 devup-mcp가 포트를 쥐고 있으면 그 필드가 빠집니다).
- **플러그인이 답한 실패는 플러그인의 답으로 옵니다.** 스크립트가 던진 코드나 Figma 런타임의 말은 원격 `use_figma`와 같은 모양으로 올라가, 두 경로가 같은 오류로 분류됩니다 — 없는 노드는 `DEVUP_FIGMA_NODE_NOT_FOUND`(-32602), 그 밖은 `stage: "plugin-execution"`. 예전에는 브리지를 거친 모든 실패가 `DEVUP_FIGMA_DIRECT_UNAVAILABLE`이어서, Figma 런타임이 보고 있는 페이지 밖의 데이터를 가져오지 못했다는 "Unable to establish connection to Figma after 10 seconds"가 direct 경로의 장애로 읽혔습니다 — 그 읽기는 direct 경로에 간 적이 없습니다. 이 문구에는 `nextAction.how`가 할 일(그 파일의 탭 누르기)을 답니다. 포트를 쥔 호스트를 거친 실패도 같습니다. 호스트가 `scriptError`로 알리고, 그 표시를 보내지 않는 예전 호스트면 호스트가 스스로 쓰는 문구인지로 가립니다.
- **`referencePng`도 플러그인이 그립니다 — 거절하지 않습니다.** `get_screenshot`은 노드를 조상들의 맥락 — 채움(그라디언트·사진 포함), 잘라 내기, 불투명도, 블렌드 모드, 레이어 블러, 드롭 섀도 — 안에서 그리되 **다른 레이어는 모두 빼고**, 노드의 렌더 영역(그림자·밖으로 넘친 자식 포함, 잘라 내는 조상이 자른 만큼)으로 그립니다. 플러그인은 그 영역을 늘 같은 설정(`useAbsoluteBounds: false`, scale 1이되 긴 변은 direct의 `maxDimension`과 같은 8192px까지, sRGB)으로 export합니다.
  - **그 영역에 다른 레이어가 닿지 않으면** 캔버스의 그 자리(`contentsOnly: false`)가 곧 그 그림입니다. 플러그인은 그것과 export에 빠지는 페이지 배경을 보내고, 브리지가 그 위로 평평하게 덮습니다.
  - **닿으면** 플러그인은 노드만(`contentsOnly: true`) export하고 조상들을 설명합니다 — 변환·크기·모서리, 채움, 불투명도·블렌드, 잘라 내기, 효과, 마스크, 채움에 쓴 사진의 원본. 나머지는 devup-mcp가 그립니다: 단색·그라디언트(선형·방사·각·마름모)·사진(PNG·JPEG·GIF, FILL·FIT·TILE·CROP) 채움, 둥근 모서리로 잘라 내기, 블렌드 모드 18가지, 알파·밝기 마스크, 레이어 블러, 드롭 섀도(spread 포함, 레이어 뒤로 보이지 않게 한 그림자는 레이어 아래를 잘라 냄)와 안쪽 그림자, 사각형 조상의 테두리(단색·그라디언트, 점선 없음, 모서리가 각진 것), 조상과 노드 자신의 배경 블러. 노드의 배경 블러가 아래 레이어를 머금으면 노드를 제 채움과 자식들의 export로 그리고, 노드의 마스크는 그 전부(채움·배경 블러·자식)를 자릅니다. 마스크는 Figma가 렌더 영역을 주지 않으므로 제 상자로 export해 놓고, 마스크를 이루는 레이어 안의 노드는 `get_screenshot`처럼 그리지 않습니다(그 아래만 보입니다). devup-mcp가 디코딩하지 않는 사진 — PNG·JPEG·GIF가 아닌 것(WebP 등), 긴 변이 8192px를 넘는 것, 대부분이 메타데이터인 것 — 은 플러그인 창(브라우저)이 디코딩해 긴 변 8192px 이하의 PNG로 돌려주고, 합성기는 원본 크기에 맞춰 배치합니다. 창은 한 번에 하나만 디코딩하고, 장면 하나의 사진들이 변환 시간 20초를 나눠 씁니다. 바꾸는 데 512 MiB가 넘게 들 사진(변환이 만드는 버퍼를 먼저 풀리는 것 없이 모두 더함: 사진 바이트의 사본 다섯 — 이쪽의 원본, 창으로 가는 메시지, 창이 받은 사본, Blob, 디코더가 읽는 것 —, 디코딩한 그림과 줄일 때의 사본, 캔버스, 그 캔버스로 만든 PNG와 그 사본 셋)과 시간이 다 된 뒤의 사진은 원래 바이트로 보냅니다.
  - **그리지 못하는 것**이 있으면 캔버스의 그 자리를 그리고, 응답의 `referencePngNote`가 이유와 닿은 레이어를 댑니다. 다음이 여기에 듭니다. 로그인이 되어 있으면 direct의 `get_screenshot`이 대신 답합니다(`reference-png-approximate`).
    - 사각형이 아닌 조상의 테두리, 점선 테두리, 모서리 이음이 둥글거나 깎인 바깥·가운데 테두리, 단색·그라디언트가 아닌 테두리
    - 아래 레이어를 머금는 배경 블러가 노드 안의 레이어에 있거나, 자식을 둘 수 없는 노드(사각형·벡터 등)나 테두리가 있는 노드에 있는 경우
    - 회전·필터가 있는 사진 채움, 그 밖의 칠, 노이즈·텍스처처럼 devup-mcp가 모르는 효과
    - 8M 픽셀이 넘는 영역, 합쳐 64 MiB가 넘는 사진
    - 오프셋과 spread를 합쳐 영역 둘레에 그려 둔 여백(최대 512px)보다 먼 곳에서 드리워지는 그림자
    - 그리는 데 1.5 GiB가 넘는 메모리나 40억 번이 넘는 블러·그림자 spread 계산이 드는 경우 — 그리기 전에, 레이어마다 남는 마스크와 그림·사진의 디코딩까지 셉니다. 디코딩은 디코더를 만들기 전에 헤더만 읽고 셉니다. PNG·GIF 디코더에는 그 허용량을 걸고, PNG 디코더가 그 밖에서 잡는 것(풀어내는 행, 텍스트 청크마다의 항목)도 셉니다. JPEG 디코더는 상한을 받지 않으므로, 프레임 헤더의 샘플링으로 센 계수 버퍼와 바이트 사본까지 셉니다. 프레임 헤더 앞에 단독 마커(SOI·RST·채움 0)가 있는 JPEG는 디코딩하지 않습니다
    - 플러그인 창이 PNG로 바꿔 주지 못한 사진(창도 디코딩하지 못했거나, 바꾸는 데 512 MiB가 넘게 들거나, 변환 시간이 다 됐거나, 이 디코딩 전에 빌드된 플러그인이거나, 플러그인이 형식·크기·바이트 수로 알아보지 못한 경우) 가운데 PNG·JPEG·GIF가 아닌 것(WebP — 그 디코더는 상한을 받지 않고, 헤더로 셀 수 없는 버퍼를 잡습니다), 8192px보다 넓은 PNG(넓은 인터레이스 16비트 PNG는 디코더가 풀어내는 행이 허용량을 넘습니다), 허용량 안에서 디코딩되지 않는 PNG·GIF(큰 메타데이터를 가진 PNG 등)
    - 헤더를 읽을 수 없는 그림·사진
    - 플러그인이 export하지 못한 부분, 그리다 멈춘 경우
  - **답 하나(6 MiB)에 들어가지 않는 답**은 플러그인이 붙들어 두고 4 MiB 조각으로 내주며, 브리지가 이어 받습니다. 조각의 위치가 어긋나지 않도록 붙들어 둔 글은 ASCII로 씁니다. 레이어 이름은 흔히 한글입니다.
    - **붙든 답:** 다 읽히거나 2분이 지날 때까지 남고, 다른 요청 때문에 밀려나지 않습니다.
    - **바쁠 때:** 붙든 답이 192 MiB 이상 쌓여 있으면 플러그인은 새 그림을 그리지 않고 바쁘다고 답하며(`DEVUP_REFERENCE_PNG_BUSY`), 브리지는 45초까지 다시 묻습니다. 그 사이에도 다른 요청의 조각 읽기는 처리됩니다. 192 MiB는 새 그림을 받아들이는 문턱이지 상한이 아닙니다 — 그 아래에서 받아들인 답 하나(최대 90 MiB)만큼 넘을 수 있습니다.
    - **사라진 답:** 읽기 전에 사라진 답(플러그인을 다시 실행한 경우 등)은 한 번 다시 받습니다.
    - **너무 큰 답:** 조합에 드는 것까지 실은 답이 90 MiB(브리지가 받는 96 MiB 아래)를 넘으면 조합을 버리고 캔버스 그림만 이유와 함께 보냅니다.

  브리지는 `get_screenshot`과 같은 이미지 블록 하나로 돌려주고, 수집기는 두 경로의 답을 같은 검증으로 받습니다.
- **devup-mcp보다 오래된 플러그인은 새 읽기를 모른다고 답합니다**(`DEVUP_BRIDGE_UNKNOWN_SCRIPT`). 시도조차 되지 않은 읽기라, 플러그인이 파일 키를 보고했고 로그인이 되어 있으면 그 읽기만 direct 경로가 대신 읽습니다(한도를 씁니다). 로그인이 없으면 로그인 요구가 아니라 플러그인의 답과 할 일 — 플러그인을 불러온 저장소를 갱신하고 다시 실행 — 이 옵니다. 조각으로 내주기 전의 플러그인이 참조 PNG를 브리지 답 하나(8 MiB)에 담지 못할 때(`DEVUP_REFERENCE_PNG_TOO_LARGE`, direct는 16 MiB까지 받습니다)도 같은 길을 갑니다.

자세한 내부 구조와 스크립트 생성 방식은 [`plugin/README.md`](plugin/README.md)에 있습니다.

### 로컬 Dev Mode MCP를 쓰지 않는 이유

Figma 데스크톱 앱의 로컬 Dev Mode MCP(`http://127.0.0.1:3845/mcp`)는 세 번째 경로로 안내했으나 제거했습니다. 읽기 도구 6개(`get_design_context`, `get_variable_defs`, `get_screenshot`, `get_motion_context`, `get_metadata`, `get_figjam`)만 제공하고 그중에 `use_figma`가 없습니다. devup-mcp의 수집은 snapshot·explore·section index·theme 모두 `use_figma`로 스크립트를 실행하므로 로컬에서는 실행할 도구 자체가 없습니다. 도구들이 `fileKey`를 받지 않고 데스크톱 앱에 열려 있는 파일만 가리키는 것도 같은 이유로 맞지 않습니다. "OAuth 없이 바로 쓸 수 있다"는 안내는 확신에 차서 틀린 안내였고, 믿은 쪽이 한 턴을 버린 뒤에야 알게 됩니다.

### 원격 OAuth 등록 제약 (실측)

Figma Remote MCP 등록 엔드포인트는 `POST https://api.figma.com/v1/oauth/mcp/register`입니다. 요청 본문의 `client_name`은 정확히 일치하는 allowlist로만 승인됩니다.

| client_name | 결과 |
|---|---|
| `Codex` | 200 (client_id + client_secret 발급) |
| `Claude Code` | **403** (2026-09-06 실측; 이전 표에는 200으로 적혀 있었음) |
| `OpenCode` | 403 |
| `opencode` | 403 |
| `Cursor` | 403 |
| `VS Code` | 403 |

403 응답 본문은 JSON이 아니라 평문 `Forbidden`입니다. 그래서 많은 클라이언트가 `Invalid OAuth error response ... Raw body: Forbidden`으로 파싱까지 깨집니다. `X-Figma-Plugin-Bundle` 헤더나 User-Agent를 바꿔도 결과는 바뀌지 않습니다. 신규 client 등록은 waitlist를 통해서만 가능합니다: <https://www.figma.com/mcp-catalog/>.

`redirect_uri`도 형태가 고정되어 있습니다.

| redirect_uri | 결과 |
|---|---|
| `http://127.0.0.1:<port>/callback` | 200 |
| `http://127.0.0.1:<port>/mcp/oauth/callback` | 400 |
| `http://localhost:<port>/mcp/oauth/callback` | 400 |

경로는 정확히 `/callback`이어야 하고 호스트는 `127.0.0.1`이어야 합니다 (`localhost` 불가). Figma PAT(`figd_...`)는 `Authorization: Bearer`, `X-Figma-Token` 어느 방식으로도 원격 MCP에서 지원되지 않습니다.

### 숨은 함정 — 콜백 포트 점유

로컬 OAuth 콜백이 쓰는 포트를 OS나 보안 소프트웨어(예: 사내 보안 에이전트)가 이미 점유하고 있으면, 브라우저는 리다이렉트에 "성공"한 것처럼 보이지만 그 요청은 다른 프로세스로 전달됩니다. 클라이언트는 **아무 에러 없이** `Waiting for authorization...` 상태로 영원히 남습니다. 로그인이 멈춘 것처럼 보이면 가장 먼저 콜백 포트를 다른 프로세스가 쓰고 있지 않은지 확인하세요.

기본값은 OS가 매번 빈 임시 포트를 골라주므로(`0`) 이 충돌을 피합니다. 사전 등록한 client의 `redirect_uri`가 고정 포트로 등록되어 있어 특정 포트를 고정해야 한다면 `devup-mcp --figma-callback-port <port>`를 지정하세요. 이 경우 devup-mcp는 그 포트가 이미 사용 중이면 **연결을 기다리지 않고** `DEVUP_FIGMA_CALLBACK_PORT_IN_USE` 오류를 즉시 반환합니다. `devup_figma_auth { "action": "doctor" }`의 `paths.direct.callbackPort.free`에서도 지정한 포트가 실제로 비어 있는지 실측한 값을 확인할 수 있습니다.

### opencode에서 direct 경로 미리 설정하기

Dynamic Client Registration을 건너뛰려면 `mcp.<name>.oauth`에 이미 발급받은 `clientId`/`clientSecret`을 직접 지정합니다.

```json
{
  "mcp": {
    "figma": {
      "type": "remote",
      "url": "https://mcp.figma.com/mcp",
      "oauth": {
        "clientId": "<allowlist된 client_name으로 등록해 발급받은 client_id>",
        "clientSecret": "<allowlist된 client_name으로 등록해 발급받은 client_secret>",
        "scope": "mcp:connect",
        "callbackPort": 19876,
        "redirectUri": "http://127.0.0.1:19876/callback"
      }
    }
  }
}
```

Codex는 allowlist에 있어 별도 설정 없이 등록할 수 있습니다. `Claude Code`는 한때
200이었으나 2026-09-06 실측에서 403으로 거절됐습니다 — allowlist는 Figma가 바꿀 수
있으며, 위 표는 측정 시점의 기록입니다.

devup-mcp는 **직접 경로만** 씁니다. 호스트(Codex)에 등록된 공식 Figma MCP를 빌리는
우회 경로는 만들지 않습니다 — devup-mcp가 스스로 `Codex`로 등록해 Figma 원격 MCP에
붙고, 수집에 필요한 `use_figma`를 그 연결로 직접 부릅니다. 호스트에 Figma MCP를
따로 설정할 필요가 없고, 설정돼 있어도 devup-mcp는 그것을 쓰지 않습니다.

```bash
claude mcp add --transport http figma https://mcp.figma.com/mcp
codex mcp add figma --url https://mcp.figma.com/mcp
```

### Figma → DevupUI

```json
{
  "url": "https://www.figma.com/design/<file-key>/<name>?node-id=1-2",
  "outputs": ["tsx"],
  "componentName": "OptionalComponentName",
  "rootLayout": "standalone",
  "scope": "node",
  "outputPaths": { "tsx": "optional/path/Component.tsx" }
}
```

결과에는 `tsx`와 함께 `status`, `quality`, `cache`, `collection`, `source`가 포함됩니다. import 목록과 사용 token은 별도 키로 보내지 않습니다 — 각각 TSX의 첫 줄과 본문의 `$token`이 이미 같은 내용을 담고 있어, 응답에 두 번 싣는 만큼이 그대로 낭비였습니다. Auto Layout은 `Flex`, 일반 container는 `Box`, text는 `Text`로 변환하고 theme binding이 있으면 JSX prop에서 `$token`을 우선 사용합니다. 변수 token은 비어 있지 않은 Figma `codeSyntax.WEB`을 우선하고, 없으면 변수 경로의 마지막 이름을 정규화합니다. 따라서 TSX의 `$token`, `devup.json` key와 source map이 같은 이름을 사용합니다. `rootLayout` 기본값인 `standalone`은 선택한 root의 크기·위치 제약까지 포함하고 Figma instance의 실제 자식 상태를 펼쳐 정의되지 않은 component 참조를 만들지 않습니다. 이미 레이아웃을 소유한 React 부모 안에 삽입할 때는 `rootLayout: "embedded"`로 root의 외부 크기·위치 제약만 생략합니다.

대형 화면의 진단 details와 verdict/layout 메타데이터는 `metadataDelivery.uri`가 가리키는 `projection-details.json` resource로 전달할 수 있습니다. inline에는 이슈 개수·ID·severity와 검토 안내를 유지하고, 각 `fullDetailsResource.jsonPointer` 또는 `metadataPreviewFields`의 pointer로 원본을 찾습니다. preview의 생략 개수·상한은 명시하며, 필수 체크리스트에 따라 resource를 읽기 전에는 검증을 완료로 보고하지 마십시오. 코드·theme·에셋 파일과 resource byte/hash 계약은 동일합니다.

### Figma → devup.json

`outputs: ["tsx", "devupJson"]`와 `devupJsonMode: "used-only"`를 함께 지정하면 생성 코드가 실제 참조하는 토큰과 typography 의존성만 반환합니다. `projectRoot`에 기존 theme가 있으면 `themeDiff`가 없는 정의와 이름 충돌을 보고하고, `devupJsonMode: "missing-only"`는 기존 값을 보존한 추가분만 반환합니다. 기본값은 `full`입니다. 읽을 수 없는 스타일은 `skippedStyles`와 이름·노드 ID가 있는 경고로 분리하며, strict 모드는 거절합니다. 변수/미지정 fontSize의 백분율 lineHeight는 문자열로 보존합니다.

코드 출력은 정적입니다. `interactiveCandidates`, 프로토타입/상태 TSX 주석, `ambiguityQuestions`, 필수 `reviewChecklist`를 실제 라우트와 동작에 연결하고 `devup_ui_validate`로 검증해야 합니다. `projectRoot`는 기존 UI/라우트와 환경 키 **이름**만 병합합니다. `devup_project_context`의 `routes` scope와 validator의 `renderedHtml` href 집계는 정적 증거이며 클릭 성공을 증명하지 않습니다. 고정 navigation 밑줄은 활성 상태를 단정하지 않고 info 검토 후보로 보고합니다. `responsiveGroups`와 `breakpointCompletion`은 export한 폭과 남은 폭을 구분하며, 구현/시각 검증은 별도입니다.

중첩 `I44:8533;10:973` 노드 ID도 URL/assetRequests로 지정할 수 있습니다. SVG native export 실패 시 지원되는 실제 subtree geometry만 read-only로 복구하며, 지원되지 않는 mask/paint/effect는 실패 원인을 보존합니다. 실패한 에셋에는 생성 경로를 표시하지 않습니다. `DEVUP_ASSET_TIMEOUT_MS`는 1000–600000 ms 범위이며 기본값은 90000 ms입니다. 진단에 단계별 시간이 포함되며 Figma 내부 renderer timeout 자체를 바꾸지는 않습니다. 새 스크립트를 적용하려면 갱신된 bridge host와 재빌드한 plugin을 함께 사용하십시오.

```json
{
  "url": "https://www.figma.com/design/<file-key>/<name>?node-id=1-2",
  "outputs": ["devupJson"],
  "scope": "file",
  "outputPaths": { "devupJson": "optional/path/devup.json" }
}
```

결과는 `theme.colors`, `theme.typography`, `theme.length`, `theme.shadow`를 포함하는 결정적 JSON 문자열과 counts, completeness를 반환합니다.

텍스트 스타일의 글자 크기가 변수에 묶여 있고 그 변수의 모드가 브레이크포인트 이름(`Mobile`·`Tablet`·`Desktop`·`PC`, 또는 숫자)이면, 그 스타일은 모드마다 한 칸인 반응형 typography 배열이 됩니다 — `Mobile`은 첫 칸, `Tablet`은 셋째 칸(768px), `Desktop`·`PC`는 다섯째 칸(1280px)이고, 칸마다 그 모드에서 풀린 크기를 씁니다. 퍼센트 행간은 크기가 고정이면 Figma가 그리는 정수 px 행간으로, 크기가 변수에 묶였거나 없으면 `150%`처럼 퍼센트 그대로 씁니다(CSS가 적용되는 글자 크기에 맞춰 늘입니다). 예전에는 그 경우 테마 전체를 `DEVUP_THEME_CONFLICT`로 거절했습니다. 모드가 브레이크포인트 이름이 아니거나(`Light`·`Dark` 등), 스타일 이름에 이미 브레이크포인트가 들어 있거나, 크기가 모든 모드에서 같거나, 두 모드가 한 칸에 놓이거나, 풀리지 않는 모드가 있으면 크기는 예전처럼 변수의 토큰(`$textTest`)입니다. 숫자 모드 이름은 0–5번 칸입니다. 모드가 모두 브레이크포인트 이름인 컬렉션의 길이 변수는 `length` 토큰 하나를 반응형 배열로 써서 모든 테마에 넣습니다(`containerX: ["20px", null, "40px"]`, 모드마다 값이 같으면 값 하나). 플러그인은 모드 이름을 테마 키(`theme.length.mobile`)로 쓰는데, devup-ui에서 그것은 그 `data-theme`일 때만 값이 있는 토큰입니다. 테마에 같은 이름의 토큰이 이미 있으면 그 테마의 값을 두고 `conflicts`에 남깁니다. 브레이크포인트 길이 둘이 같은 이름에 다른 값을 가지면 정해진 순서로 하나를 고르고, 그 충돌은 `conflicts`에 mode `@breakpoints`로 남습니다. 색은 devup-ui가 배열을 받지 않아 예전처럼 모드 이름을 테마 키로 씁니다. 다른 컬렉션의 변수를 가리키는 alias는 그 컬렉션에 모드가 하나뿐이면(라이브러리의 primitive 등) 그 하나의 값으로 풉니다. 테마는 파일 전체든 노드 범위든, 노드가 묶지 않았더라도 변수가 alias로 가리키는 변수를 읽어(그 변수가 가리키는 변수까지) 함께 넣습니다. 모드가 여럿이면 어느 모드를 쓸지는 소비자가 정하므로 `unresolvedVariables`에 남깁니다.

생성 TSX는 변수에 묶인 길이(padding, gap, 한 값인 모서리 반경, 그림자의 오프셋·블러·spread, 글자 크기)를 그 변수의 `$토큰`으로 씁니다(`px="$containerX"`, `boxShadow="0 $shadowMdY 20px 0 #00000026"`). 조건은 같은 변수로 만든 테마에서 그 토큰이, 페이지가 `data-theme` 없이 보여 주는 테마에서 화면이 그려진 폭(노드가 놓인 화면 프레임의 폭)일 때 코드에 쓰는 값과 정확히 같은 것입니다(반올림해서 같은 것은 같은 것이 아닙니다: `20.004px` 토큰은 `20px` 자리에 들어가지 않습니다). 반응형 토큰이면 그 뒤로 화면 폭에 따라 디자인의 모드 값을 따라가고, 그렇지 않으면 예전처럼 px를 씁니다(Mobile 값의 화면이 800px 폭이면 토큰이 거기서 40px이므로 `20px`). 플러그인은 길이를 토큰으로 쓰지 않습니다. 폭·높이는 치수 증명이 px 값에 기대므로 예전처럼 px입니다.

`outputPath`를 생략하면 결과를 메모리와 MCP 응답에만 유지합니다. 명시하면 생성된 TSX 또는 `devup.json`만 해당 경로에 기록하고 실제 절대 경로를 응답합니다. 기본 허용 write root는 `devup-mcp` process 시작 당시의 current directory 하나이며, 그 밖의 workspace는 반복 가능한 `--allow-write-root <directory>` 시작 인자로만 추가할 수 있습니다. Tool 입력으로 root 자체를 넓힐 수 없고 `..`, 다른 drive/UNC, alternate data stream, symlink/junction을 통한 root 탈출은 기록 전에 거절됩니다.

여러 text/asset output은 모두 검증한 뒤 같은 directory의 exclusive 임시 파일에 staging하고 한 transaction으로 교체합니다. 정상 runtime 오류에서는 이미 교체한 파일을 역순으로 되돌리고 기존 파일을 복구합니다. 개별 rename은 atomic하지만 여러 directory와 process crash를 가로지르는 완전한 원자성은 일반 filesystem 특성상 보장하지 않습니다.

### 통합 수집과 다중 출력

```json
{
  "url": "https://www.figma.com/design/<file-key>/<name>?node-id=1-2",
  "outputs": ["tsx"],
  "scope": "node",
  "strict": true,
  "refresh": false,
  "delivery": "auto"
}
```

위 `outputs`는 스키마 기본값과 같은 **권장 호출**입니다. 읽을 output만 요청하세요 — 위의 [응답에 무엇이 들어오는가](#응답에-무엇이-들어오는가) 표가 **전체 목록 레퍼런스**이고, 그 표를 그대로 한 배열에 옮겨 적으라는 뜻이 아닙니다. 특히 `rawSnapshot`/`rawPayload`를 `debug: true` 없이 `outputs`에 넣은 호출은 투영 전에 `-32602`로 **거절됩니다**. 실제로 이 절의 예시가 한때 여덟 output을 전부 나열하면서 `debug`는 빠뜨리고 있었고, 그대로 복사하면 실행되지 않는 호출이었습니다.

### 한 번에 얼마나 요청할 것인가

`devup_figma_export`는 **작은 선택**을 위한 도구입니다.

- 한 호출에 **프레임 1~3개를 권장**하고, **프레임 6개·(프레임 × output) 12단위**까지만 허용합니다.
- 상한을 넘는 선택은 화면 수집을 시작하기 전에 거절하므로, `frameIds`를 배치로 나눠 부르세요.
- 계획용 어림값은 **프레임당 15~60초**입니다. 보장이 아니라 어림이며, 페이지네이션·복잡도·스로틀링이 겹치면 넘어갑니다. 클라이언트는 보통 300초에서 타임아웃합니다.
- 프레임별 투영이 일부 실패해도 **성공한 프레임의 산출물은 유지**됩니다.

이미 노드 ID를 알고 있다면(브리프에 적혀 있거나 앞선 호출이 알려줬다면) `devup_figma_explore`를 건너뛰고 `frameIds`에 바로 넘기세요. 갖고 있는 ID를 다시 찾으려고 탐색하는 것은 Figma 호출 하나를 그냥 쓰는 일입니다. 탐색은 **Section 링크밖에 없을 때** 쓰는 도구입니다.

`devup_figma_export`는 동일한 node/resource acquisition에서 여러 projection을 생성합니다. 응답의 `cache.artifactId`를 다음 요청의 `artifactId`로 넘기면 Figma를 다시 호출하지 않고 다른 output을 만들 수 있습니다. `artifactId`는 `url`·`refresh`와 동시에 쓸 수 없고, 함께 보내면 `DEVUP_FIGMA_HANDOFF_INVALID`로 거절됩니다. URL 요청은 같은 process 안에서 10분 TTL, 최대 8개·전체 128 MiB인 memory-only LRU cache를 재사용하며, `refresh: true`는 완료 cache뿐 아니라 진행 중 요청 공유도 우회해 URL을 새로 수집합니다. 수집 하나가 그 resource 출력과 함께 128 MiB를 다 쓸 수 있고, 그만큼 오래된 항목을 밀어냅니다. 예전의 항목당 32 MiB는 테스트 파일 하나의 `scope: "file"` 수집(63.6 MB)을 거절해 export를 실패시켰습니다. 동일 acquisition의 선행 작업이 취소되더라도 닫힌 in-flight 표식을 다음 요청이 원자적으로 제거하고 다시 수집하므로 같은 key가 process 수명 동안 오염되지 않습니다. `cache`에는 `reuseKind`, `ageSeconds`, `remainingTtlSeconds`, `avoidedFigmaToolCalls`, 원 수집의 `originCollection`이 포함되고, 응답 최상위 `collection`은 현재 요청이 실제로 실행한 호출만 집계합니다. `cache.capabilities`는 artifact의 `kind`(`design`, `theme-only`, `search`, `explore`, `section-index`), `collectionScope`, `resourceScope`, `referencePng` 보유 여부, redacted `assetCaptureCount`와 `sectionSelection`만 공개합니다. **`sectionSelection`이 마지막으로 검증된 Section 선택(`frameIds` 또는 `allScreens`)을 보존하므로**, artifact를 재사용할 때 `frameIds`를 다시 보내지 않아도 선택이 유지됩니다. 예전에는 `artifactId`만 넘기면 선택이 사라져 후보 목록 전체가 다시 돌아왔습니다. 내부 artifact는 asset ID·format·scale 전체를 보존하고 세 값이 정확히 같은 capture만 추가 Figma 호출 없이 재사용합니다. 재사용 요청이 이 범위를 넘으면 `DEVUP_FIGMA_HANDOFF_INVALID`로 투영과 파일 기록 전에 거절합니다. 예를 들어 node/used-resource artifact로 file 전체 `devupJson`을 만들거나 screenshot을 수집하지 않은 artifact로 `referencePng`를 만들 수 없습니다. credential, screenshot과 asset binary는 cache key나 통계에 포함하지 않고, process가 끝나면 cache도 사라집니다.

`delivery`는 `auto | inline | resource`입니다. `auto`는 JSON escape, base64와 structured/text 이중 표현을 포함한 실제 MCP wire 크기를 계산해 개별 256 KiB·합계 1 MiB 이하만 inline으로 반환하고, 그보다 큰 결과는 native MCP `ResourceLink`와 `devup://artifact/...` URI로 바꿉니다. 링크 URI는 JSON manifest를 가리키므로 link MIME은 `application/json`이고 payload MIME·길이·SHA-256은 `payload*` metadata로 분리합니다. **manifest는 `chunkUris`로 내용 청크를 직접 가리킵니다** — 링크만 따라가면 manifest에서 막히고 청크 URI 형식을 따로 알아내 손으로 조립해야 했던 문제가 없어졌습니다. 두 URI 형식은 `resources/templates/list`에도 그대로 게시됩니다.

```
devup://artifact/{artifactId}/outputs/{outputId}/manifest
devup://artifact/{artifactId}/outputs/{outputId}/chunks/{index}
``` `resource`는 크기와 무관하게 TSX/JSON/PNG를 bounded chunk resource로 제공하며, binary chunk는 base64 MCP blob입니다. asset manifest는 binary를 내장하지 않고 각 asset의 독립 resource URI·MIME·길이·SHA-256을 참조하므로 `resources/read`로 원본 bytes를 정확히 재구성할 수 있습니다. 같은 artifact와 정규화한 projection은 content hash가 같은 resource를 재사용합니다. 파일 출력과 새 resource publication을 함께 요청하면 resource 조회를 reservation 동안 차단한 하나의 transaction으로 다루며, 파일 commit이 전부 성공한 뒤에만 resource와 LRU 변경을 공개합니다. 실패하면 원래 파일을 fingerprint로 검증해 복원하고 복원 불능 backup 경로를 구조화해 보고합니다. 현재 transaction이 만든 temp는 정상 종료·rollback에서 직접 제거하지만, 소유권을 증명할 수 없는 pre-existing temp나 crash·rollback recovery backup은 자동 삭제하지 않습니다.

`referencePng`는 선택했을 때만 읽기를 정확히 한 번 더 합니다. 브리지가 맡은 파일이면 플러그인이 노드를 PNG로 export하고(위 "브리지 플러그인"), 아니면 공식 read-only `get_screenshot`을 부릅니다. 두 경로의 PNG는 크기는 같아도 픽셀 값이 조금씩 다릅니다. 데스크톱 앱과 Figma 서버의 렌더러가 달라서입니다. 같은 파일에서 `get_screenshot`과 비교해 잰 값은 다음과 같습니다.

- **다른 레이어가 닿아 devup-mcp가 그린 노드 6개:** 픽셀의 99.65~99.97%가 2/255 안이고 최대 15/255입니다. 6개는 그라디언트 위, 블러·그림자·불투명도가 걸린 조상 아래, 배경 블러를 가진 노드, 회전한 노드였습니다. 예외는 블러가 걸린 조상을 섹션이 자르는 가장자리 한 줄로, 84/255이고 그 노드 픽셀의 0.19%입니다.
- **하네스 화면 11개(360~1920 폭, 높이 7240까지):** 99.98% 이상이 2/255 안이고 최대 21/255입니다. 사진 그리드만 90.5%, 최대 37/255(16/255 초과 0.07%)입니다.
- **캔버스 그대로인 노드 12개:** 99.09% 이상이 2/255 안입니다. 작은 블러 글자가 있는 한 노드만 94.45%, 최대 67/255인데, 이는 플러그인의 export 자체가 그렇습니다.

렌더 하네스(`--channel-tolerance 24`)의 점수는 reference를 어느 경로에서 받아도 화면마다 0.02%p 안에서 같았습니다. 그래도 한 기준선의 reference는 한 경로에서 받으세요 — `source.bridgeReads`가 `collection.figmaToolCalls`와 같으면 PNG도 플러그인이 그린 것입니다. 공식 도구는 기본으로 PNG의 URL과 curl 안내를 text로만 돌려주고 긴 변을 1024px로 줄이므로, `enableBase64Response: true`와 `maxDimension: 8192`로 호출해 node 원래 크기의 PNG를 inline으로 받습니다. 결과의 image block은 정확히 하나여야 하며(곁의 text block은 읽지 않음), JSON/text에 숨긴 image나 다중 image는 거절합니다. 16 MiB compressed, 8192px, 64 MiB decoded 상한 안에서 PNG 전체를 실제 decode한 뒤 byte length와 SHA-256을 확인해 artifact에 보존하며, 단일 링크 node에만 적용됩니다. 그래서 `referencePng`를 `frameIds` 또는 `allScreens: true`와 함께 요청하면 수집 전에 거절되고, Section의 여러 Frame은 먼저 반환된 canonical URL별로 하나씩 수집해야 합니다. PNG bytes는 log·통계·cache key에 포함되지 않으며 `outputPaths.referencePng`를 명시하지 않으면 디스크에 기록하지 않습니다.

모든 완료 응답에는 다음처럼 요청한 산출물별 `quality`가 포함됩니다.

```json
{
  "status": "complete",
  "quality": {
    "acquisition": "complete",
    "projection": "exact",
    "theme": "not-requested",
    "assets": "not-requested"
  }
}
```

`acquisition`은 `complete | expected-projection | partial | failed`, `projection`은 `exact | approximated | lossy | failed | not-requested`, `theme`은 `complete | conflicted | unresolved | not-requested`, `assets`는 `complete | partial | failed | not-requested`입니다. 검색·탐색의 의도적인 얕은 graph는 `expected-projection`으로 정상 완료하지만, 포함된 field의 실패나 truncation은 `partial`입니다. mask/effect fallback은 `lossy`, absolute layout fallback은 `approximated`이며 `includeDiagnostics: false`여도 품질 판정에는 반영됩니다. 최상위 `status`는 `complete | partial | failed | selection_required` 중 하나입니다. 요청한 모든 축이 정확·완전하고 **`failures[]`가 비어 있을 때만** `complete`입니다. 축 하나라도 어긋나거나 실패가 하나라도 집계되면 `partial`이고, 수집이나 투영 자체가 죽으면 `failed`, Section 링크에서 아직 화면을 고르지 않았으면 `selection_required`입니다.

`failures[]`에는 노드 단위 투영 실패, 자산 export 실패, Section의 프레임 단위 실패가 **모두 함께** 집계됩니다. 예전처럼 최상위가 `complete`인데 안에서 자산이 실패해 있는 상태는 나오지 않습니다.

`strict: true`는 모든 요청 축이 exact/complete가 아니면 quality와 `completenessReport`를 담은 오류로 거절합니다.

모든 공개 TSX generator는 반환 전에 Rust의 고정된 TypeScript+JSX parser를 통과합니다. parser 오류는 디자인 원문을 노출하지 않고 byte range와 오류 category만 반환합니다. 응답의 `fidelity`는 생성된 mapping 수가 아니라 수집한 source snapshot에서 독립적으로 계산한 node/text segment/variable/style/asset/layout 기대 집합을 분모로 사용하고, 내부 validator가 각 항목을 `emitted | flattened | ignored` 중 정확히 하나로 검증했는지와 축별 coverage·typed impact count를 담습니다. component set, non-default variant selector와 inline instance도 최종 변환 후 source identity별 provenance를 다시 만들며, 반복된 동일 text segment는 하나의 mapping을 재사용하지 않고 occurrence별로 소비하고 multiline·중첩 text와 asset identity를 검증합니다. 알 수 없는 codegen warning/error도 각각 최소 `approximated`/`failed`로 보수적으로 판정하며, `strict`는 syntax, source-derived trace coverage, lossy/failed impact를 함께 검사합니다.

브라우저 시각 회귀는 MCP 서버가 임의 명령을 실행하지 않고 소비자 repository가 실제 font/asset/DevupUI 환경으로 `actual.png`를 만든 뒤 순수 Rust `devup-mcp-visual`로 비교합니다.

### 렌더링 하네스 — 생성 코드를 Figma가 그린 PNG와 비교

생성 코드를 플러그인의 답안과 줄 단위로 맞춰보면 둘이 일치한다는 것까지는 알 수 있지만, **둘 중 어느 쪽도 Figma가 그리는 그림과 같은지는 말해주지 못합니다.** `harness/render`는 그 질문에 답합니다 — 각 화면을 devup-ui로 빌드해 프레임 크기 그대로 열고, Figma가 같은 프레임을 렌더한 PNG와 픽셀 비교합니다.

```bash
cd harness/render && npm install
python scripts/acquire.py            # 모듈·테마·에셋·기준 PNG를 실행 중인 devup-mcp에서 가져옴
node scripts/render.mjs              # 빌드·캡처·비교, 화면별 임계값 초과 시 exit 1
```

`acquire.py`는 Figma 호출을 `fixtures/local-call-bank`에 적립하므로 재실행은 이미 지불한 만큼 무료입니다. 화면마다 **자기 테마를 node scope로** 받습니다 — 파일 하나에 여러 브랜드 컬렉션이 섞이면 `primary` 같은 토큰이 서로 덮어써서, 공지 화면이 Figma가 파랑으로 그리는 자리를 보라색으로 그렸습니다. devup-ui는 테마를 빌드 시점에 굽기 때문에 화면들은 필요한 테마별로 묶여 그룹마다 한 번씩 빌드됩니다. 리셋은 생성 코드가 전제하는 `@devup-ui/reset-css` 그대로입니다.

`thresholds.json`이 화면별로 Figma와 벌어져도 되는 최대치를 들고 있습니다. 초과하면 실패하고, 밑돌면 그렇다고 알려줍니다(= 수치를 조일 차례). 측정값:

| 화면 | 1920 | 992 / 768 | 360 / 390 |
|---|---|---|---|
| popup | **0.83%** | 2.19% | 3.59% |
| popup (플러그인 답안) | 21.06% | 7.14% | 12.02% |
| notice | **2.33%** | 4.19% | 8.29% |
| about | 4.54% | 6.94% | 11.26% |
| report **1.87%** · grid 2.96% · keyframes 6.71% | | | |

차이가 **어디** 있는지는 보조 도구가 답합니다 — `bands.mjs`(가장 많이 어긋난 구간), `drift.mjs`(단순 이동인지 실제 차이인지), `crop.mjs`(구간을 기준/캡처 나란히), `boxes.mjs`(DOM 상자를 Figma 좌표와 대조), `elements.mjs`(그림이 실제로 몇 픽셀로 나왔는지). 긴 화면을 통째로 줄인 스크린샷은 아무것도 보여주지 않습니다.

`text-check.mjs`는 픽셀이 아니라 **글자**를 봅니다. 생성기는 텍스트 노드의 `characters`를 JSX에 쓰는데, JSX는 공백에 자기 규칙이 있습니다 — 한 문장이 소스 두 줄로 나뉘면 사이에 공백 하나가 들어갑니다. 디자인에 그 공백이 없으면 화면은 디자인에 없는 단어를 찍고, 문단은 Figma가 끊지 않는 자리에서 감깁니다. JSX를 읽어 무엇이 그려질지 추론하는 건 그 규칙을 다시 구현하는 일이고, 그렇게 넘겨짚으면 없는 결함을 만들어냅니다 — 그래서 **브라우저가 실제로 찍은 글자**를 `characters`와 대조합니다. 현재 245개 텍스트 중 3개(같은 문단의 세 폭)가 디자인대로 찍히지 않습니다.

캡처·테마·에셋·빌드 산출물은 커밋하지 않습니다(`harness/render/.gitignore`). 이 하네스가 찾아낸 결함은 테마 스코프, 컨테이너가 칠하는 그림의 매니페스트 누락, 잘린 fill의 crop 행렬, 파일시스템이 못 받는 레이어 이름, 폭마다 크기가 다른 사진의 파일 공유, 투명도 0 노드의 export 거부, 그리고 positioned child 너머로 CSS가 못 미치는 높이입니다.

Section 링크에서 TSX를 요청하면 먼저 내부 screen frame 후보와 canonical URL을 `selection_required`로 반환합니다. `frameIds`로 검토한 frame만 고르거나 `allScreens: true`로 모든 화면을 시각 순서대로 batch export할 수 있으며 두 옵션은 동시에 사용할 수 없습니다. `sourceMap`은 `nodeId`·원본 `property`·`generatedProperty`·`resolution`으로 필드→생성 속성을 설명하는 sidecar입니다. TSX 문자/바이트 오프셋은 제공하지 않습니다. 생성 코드 발췌는 진단의 `generatedSource`를 확인합니다. devup.json은 JSON pointer를 사용합니다. `assetManifest`는 image hash/vector/export provenance를 항상 열거하고, `assetRequests`로 명시한 항목만 권장 1–3개, 최대 6개·scale 1~4 범위에서 read-only SVG/PNG export합니다. `assetRequests`를 쓰는 호출은 `outputs`에 `assetManifest`가 함께 있어야 하며, 빠뜨리면 거절됩니다. `outputPath`를 지정하면 binary를 해당 파일로 디코딩하고 응답의 base64를 제거하며, 생략하면 후속 소비를 위해 base64가 memory-only artifact와 해당 MCP 응답에 남을 수 있습니다.

자산 6개 초과 요청은 인증·수집·파일 쓰기 전에 거절하며 `recommendedBatchSize`, `maxAssetCount`, `recommendedAssetRequests`, `remainingAssetRequests`로 분할을 안내합니다. 느린 자산 호출은 1초 대기 후 `assetJob.jobId`, 단계별 호출 기록, 자산별 수집/파일 상태를 먼저 반환합니다. `{"jobId":"..."}`로 조회하고, `paused`이면 `{"jobId":"...","jobAction":"resume"}`로 미완료 호출만 재개합니다. 동일 인자를 다시 보내면 유실된 최초 응답의 작업을 찾습니다. 클라이언트 타임아웃은 작업을 취소하지 않습니다. 체크포인트는 **같은 서버 프로세스에서 최대 30분**, 완료 결과는 5분 보존하며 서버 재시작 후에는 복구되지 않습니다. 개별 upstream 호출은 90초에 일시정지합니다. 자산 `exported`는 검증된 바이트 수집이며, `fileState=written`은 실제 파일 바이트까지 확인한 결과입니다.

**`assetManifest`는 목록일 뿐 파일을 쓰지 않습니다.** 파일을 얻으려면 `assetRequests`로 다시 부르되, 그 호출은 **`artifactId`가 아니라 원래 `url`로** 해야 합니다. 자산 캡처 없이 수집된 artifact는 자산 요청을 처리할 수 없기 때문입니다. 그 조합으로 부르면 무엇이 없는지와 어떻게 복구하는지를 담아 거절합니다:

> `This artifact was collected without the requested asset captures. Remove artifactId and call again with the original url and assetRequests.`

기본값에서는 manifest의 `path`와 TSX의 자산 참조가 **자리표시자로 남습니다.** 이것이 기본 동작이고, `assetPublicRoot`는 **옵트인**입니다.

실제 경로로 바꾸려면 같은 호출에서 `assetPublicRoot`와 `assetRequests.outputPath`를 함께 주세요. 규칙은 이렇습니다.

- `assetPublicRoot`는 URL `/`로 서빙되는 **이미 존재하는 절대 로컬 디렉터리**여야 합니다. 상대 경로이거나 존재하지 않으면 호출자 오류입니다.
- 같은 호출에 `assetRequests.outputPath`가 **최소 한 개** 있어야 합니다. 저장된 output 매핑은 artifact에 보존되지 않으므로 `artifactId`로 재사용해도 이어지지 않고, 이 지정은 호출마다 해야 합니다.
- `outputPath`가 `assetPublicRoot` 밖이거나 허용 write root를 벗어나면 거절됩니다.

조건이 맞으면 그 루트 아래에 쓰인 파일이 manifest와 **모든 TSX output**에서 percent-encoding된 상대 URL로 바뀝니다.

내보낸 바이트가 **동일하면** 하나의 canonical `path`/`outputPath`를 공유하고, 그 canonical 경로는 응답에 실려 돌아오므로 **반환된 경로를 그대로 확인해 쓰면 됩니다.**

중복 제거의 판단 기준은 좁습니다.

- **디코드한 export 바이트의 SHA-256**으로만 판단합니다. 레이어 이름이나 검증되지 않은 `imageHash`로는 합치지 않습니다.
- 먼저 **무결성을 검증**합니다. 자산이 신고한 `byteLength`·`sha256`이 실제 디코드 결과와 다르면 합치기 전에 거절합니다.
- **내용과 포맷이 모두 같을 때만** 공유합니다. 판정 키는 (내용 해시, 확장자, MIME)이라 같은 그림의 SVG와 PNG는 각각 남습니다.
- **manifest의 노드별 항목은 그대로 유지됩니다.** 합쳐지는 것은 파일 경로이지 목록의 줄이 아니므로, 어느 노드가 어느 자산을 쓰는지는 계속 보입니다.

`assetNamesPerNode` 기본값은 여전히 `true`입니다.

asset의 파일 이름은 기본적으로 **레이어 이름**입니다 — 플러그인이 그렇게 짓기 때문입니다. 그래서 디자이너가 같은 이름을 준 노드들은 파일 하나를 공유합니다. 같은 그림이면 맞지만 아니면 손실입니다. 한 화면에서 여덟 노드가 `Logo.svg` 하나를 주장하는데 실제로는 서로 다른 그림 다섯 개였고, 폭마다 그려진 사진은 마지막으로 export된 폭의 파일만 남아 다른 폭에서는 상자와 크기가 어긋난 채 늘어납니다(파일이 상자와 같은 크기이면 `object-fit`이 무엇이든 결과가 같으므로, 플러그인에서는 이 문제가 드러나지 않습니다).

`assetNamesPerNode`는 각 asset을 **그 노드**의 이름으로 지어(`Logo-422-6921.svg`, `Frame 269-422-3392.png`) 둘을 함께 없앱니다. **기본값은 `true`입니다** — 렌더링해 보면 이쪽이 Figma가 그리는 그림에 가깝고(공지 화면 992폭 6.48% → 4.19%, about 992폭 10.79% → 6.94%), 플러그인 golden 268개는 그대로 통과합니다. golden은 `CodegenOptions`를 직접 쓰고 그 **라이브러리 기본값은 여전히 플러그인과 동일**하기 때문입니다. 플러그인과 byte 단위로 같은 이름이 필요하면 `assetNamesPerNode: false`로 끄십시오.

위 이름은 수집 단계의 내부 식별입니다. 현재 MCP의 public 출력은 canonical registry를 거쳐 의미 있는 파일명으로 바뀝니다. 이름이 모호하면 TSX·public 출력 전체를 보류하고 `assetQuarantine`으로 반환합니다. 명시적인 의미 있는 `assetRequests.outputPath`로 같은 artifact를 다시 투영하면 함께 게시됩니다. 기존 파일 정리는 `devup_assets`의 참조 조사와 이전 URL 호환 계획을 거쳐 적용합니다.

끈 상태에서 서로 다른 그림이 한 파일을 계속 주장하면 첫 번째만 기록하고 나머지는 `DEVUP_ASSET_NAME_SHARED` diagnostic으로 보고합니다 — 조용히 덮어쓰지 않습니다.

레이어 이름이 파일시스템이 받지 못하는 이름일 때(`ic:round-arrow-left`처럼 콜론이 든 이름은 Windows가 만들지 못합니다) 전달 시점에 생성 코드와 manifest를 **함께** 개명해 둘이 어긋나지 않게 합니다. 생성기 자체는 플러그인의 이름을 그대로 쓰므로 golden parity는 유지됩니다.

개명 규칙은 이렇습니다. 영숫자·`-`·`_`가 아닌 문자를 `-`로 바꾸고 앞뒤 `-`를 떼며, Windows 예약어(`CON`, `NUL`, `COM1`…)이거나 비ASCII가 있었거나 이름이 바뀌었거나 120자를 넘으면 원래 이름의 SHA-256 앞 12자리를 접미사로 붙여 서로 다른 이름이 한 파일로 합쳐지지 않게 합니다. 확장자는 ASCII 영숫자 10자까지만 남깁니다.

```
/icons/ic:round-arrow-left.svg  ->  /icons/ic-round-arrow-left-b041d24e668d.svg
```

그래서 공백이나 한글이 든 레이어 이름도 코드와 manifest 양쪽에서 같은 ASCII 경로가 됩니다.

Section 링크는 전체 subtree를 직접 변환하지 않습니다. `selection_required.nextAction`에 따라 후보를 확인한 뒤 `frameIds` 또는 `allScreens: true`로 화면별 export를 계속하며, 일부 화면 수집이 실패하면 성공한 화면은 유지하고 실패한 node는 `failures`에 보고합니다. `nextAction`은 `why`·`how`·`doNot`과 함께 첫 후보를 고르는 **그대로 실행 가능한** `example` 호출을 담습니다.

여러 화면을 한 번에 받으면 `frames[]`의 각 항목이 서로 같은 구조인지 알려줍니다. 생성 구조가 앞선 프레임과 같으면 그 프레임에 `structurallyIdenticalTo`(같은 구조인 첫 프레임의 node ID), `differsOnly`(예: `["assetReferences"]`), `comparedOutputs`가 붙습니다. 두 화면이 정말 다른지 확인하려고 TSX를 직접 대조할 필요가 없습니다.

화면 후보 판정은 `explore`, export의 `selection`, `allScreens`가 **같은 규칙 하나**를 씁니다. 셋이 서로 다른 "화면" 정의를 갖던 문제가 사라져, `allScreens`가 배너·주석 프레임을 화면으로 만들어내지 않습니다.

SECTION은 **2단계**입니다. 1단계로 `status: "selection_required"`와 선택 목록을 받고, 2단계로 `nextAction.example`을 실행해 고른 화면을 export합니다. 한 번에 Section 전체를 수집하려 하지 마세요.

SECTION 기본 응답은 화면 아티팩트가 아닌 선택 목록입니다. `selection.status`와 `selection.count`로 목록 조회 상태와 후보 수를 알 수 있으며, 최상위 `status: "selection_required"`는 아직 화면을 선택해야 한다는 뜻입니다.

목록은 **두 갈래**로 나뉩니다.

- `selection.candidates[]` — 자동으로 화면이라고 판정한 후보입니다. `node.name`, `node.nodeType`, `node.textPreview`, `canonicalUrl`로 서로 구분합니다. **`allScreens: true`는 메뉴의 모든 항목이 아니라 바로 이 자동 화면 후보를 한꺼번에 고르는 것**입니다.
- `selection.explicitCandidates[]` — 자동 판정이 화면으로 보지 않은 것들입니다. 작은 사례, 주석·텍스트, 그리고 화면 치수로 측정되지 않는 **긴 페이지** 같은 것이 여기 들어옵니다. `allScreens`는 이들을 고르지 않으므로, 필요하면 `frameIds`나 그 `canonicalUrl`로 **명시적으로** 선택하세요.

긴 페이지는 높이·비율 어느 쪽으로도 화면으로 측정되지 않습니다. 그렇다고 그 안을 뜯어 조각들만 후보로 내놓으면 정작 페이지 자체는 목록에 없게 되므로, 페이지는 `explicitCandidates`에 통째로 남기고 그 **안에 있는 자동 화면 후보도 함께** 보존합니다. 둘 중 무엇을 고를지는 호출자가 정합니다. 미리보기는 보이는 텍스트만 모아 최대 120자, 전체 최대 2KB로 제한하므로 비어 있거나 짧아도 실제 화면 내용이 없다는 뜻은 아닙니다. `nextAction.example`에는 첫 후보를 선택하는 `devup_figma_export` 호출 예시가 들어 있습니다. 예시의 `frameIds`를 검토한 후보 ID로 바꿔 호출하면 선택한 화면만 수집합니다.

#### 메뉴가 전송 한계를 넘을 때

플러그인 응답은 19 KiB(측정된 상한 20,480바이트 아래)를 넘을 수 없습니다. 후보가 많은 Section은 이 한계를 넘는데, 예전에는 **거절**했습니다 — 호출자는 아무것도 받지 못했고, 한계가 Section 크기의 성질이라 같은 요청을 다시 보내도 결과가 같았습니다.

지금은 순서대로 양보합니다.

1. **텍스트 미리보기를 먼저 버립니다.** 미리보기는 힌트일 뿐이라 선택 가능한 화면과 바꿀 값어치가 없습니다(`textPreviewState: "budget-exhausted"`).
2. 그래도 넘으면 **뒤에서부터 후보를 잘라내고 `projectionTruncated`를 세웁니다.** 이미 traversal 상한과 후보 100개 상한이 쓰던 그 플래그입니다.
3. 후보 하나도 들어가지 않으면 그때 거절하며, `discoveredCandidates`와 `retainedCandidates`를 함께 보고합니다.

**잘렸다고 조용히 넘어가지 않습니다.** 잘린 인덱스에서는 `allScreens`가 거절되고(`DEVUP_FIGMA_RESPONSE_TOO_LARGE`), 목록에 없는 ID는 `not-found-in-truncated-index`로 보고하며 "없다"고 단정하지 않습니다. 짧아도 자기가 짧다고 말하는 메뉴가 빈 응답보다 낫고, 애초에 금지된 것은 잘림이 아니라 **말 없는 잘림**이었습니다.

### 한 화면의 여러 폭 — 반응형 모듈

Section 안의 frame이 `mobile` / `tablet` / `desktop`처럼 **breakpoint 이름**을 가지면, 그 frame 하나를 요청해도 같은 이름 규칙의 형제 frame이 함께 수집됩니다(Section 자체는 수집 범위 밖이며, 그 이름은 각 frame의 `parentName`으로 전달됩니다). 이때 `tsx`나 `responsiveTsx`를 요청하면 결과에 `responsiveTsx`가 추가됩니다 — 세 폭을 하나의 트리로 접고 폭마다 다른 값을 devup-ui 반응형 배열 `[mobile, sm, tablet, lg, pc]`로 쓴 모듈입니다. 각 폭이 놓이는 slot은 frame **이름이 아니라 폭**으로 정해집니다(`≤480 / ≤768 / ≤992 / ≤1280 / 그 이상`). 컴포넌트 이름은 `componentName`이 우선이고, 없으면 Section 이름의 PascalCase에 `Page`를 붙입니다(`about` → `AboutPage`).

한 폭에만 있는 노드는 다른 폭에서 `display: none`으로 숨긴 복사본과 병합되며, 이때 복사본은 **Section 레이어 순서상 첫 폭**의 값을 가집니다 — 그래서 배열의 첫 slot에 desktop 값이 놓일 수 있습니다. 그 노드를 가진 모든 폭에서 숨긴 레이어는 어느 폭에서도 그려지지 않으므로 `tsx`처럼 모듈에서 빠집니다. 폭마다 줄바꿈 위치만 다른 텍스트는 `<Box as="br" display={[...]} />`로 쓰고, 컴포넌트 인스턴스의 variant prop이 폭마다 다르면 배열로 쓸 수 없으므로 가장 넓은 폭의 값을 쓰고 `responsiveUnrepresented`에 보고합니다. 함께 반환되는 `responsiveSlots`, `responsiveImports`, `responsiveComponents`가 slot과 import 목록입니다.

`rawPayload`는 `rawSnapshot`이 node 트리만 쓰는 것과 달리 수집 전체(variables, styles, stats, assets 포함, `referencePng` 제외)를 씁니다. 캡처를 fixture로 보관해 오프라인에서 서버와 같은 토큰 이름(`$gray200`, `typography="h4"`)으로 변환하려면 이것이 필요합니다.

### 그린 폭이 아닌 폭 — `widthBehavior`와 `widthPolicy`

`quality.projection`의 `exact`는 **그린 폭에서** 매핑이 정확하다는 뜻이지, 다른 viewport에서도 같다는 뜻이 아닙니다. absolute 자식이 있는 루트는 그린 폭을 px로 유지하므로 기본 출력은 어떤 viewport에서도 그 폭으로 그려집니다. 루트를 `w="100%"`로 넓히면 각 노드는 자기 constraint가 붙드는 가장자리에 남습니다 — Figma 기본값 MIN이면 왼쪽입니다. 그래서 오른쪽에 그린 배지의 배경과 글자가 넓은 화면에서 서로 다른 자리에 남는 식의 일이 생깁니다.

**`widthBehavior`** 는 `tsx`를 만든 응답마다(Section 배치는 `componentTsx`를 만든 `frames[]` 각 항목에도) 붙습니다. 정적 판정입니다 — constraint, auto-layout sizing, 그린 좌표를 생성된 prop과 대조할 뿐 렌더하지 않습니다(`verification.runtime: "not-performed"`). 기본 출력의 TSX는 바뀌지 않습니다.

- `designWidth`, `root.generatedWidth` / `root.fluid` — 루트가 px 폭을 유지하는지
- `root.componentSized` — 루트를 어떤 화면보다 좁게(320px 미만) 그렸는지. 그러면 화면이 아니라 호스트가 놓고 크기를 정하는 컴포넌트(64px 로딩 표시, 아이콘)라서, "넓은 화면에서 이 부분은 어디로 가나"를 묻는 `consumer-policy-required` 발견은 내지 않고 `summary.componentRootSuppressed`로 셉니다. 실제 64px 로딩 표시에 붙던 발견 5건이 그런 소음이었습니다. 생성기가 표현하지 못한 것(`generator-approximation`)과 디자인이 정한 것은 그대로 보고합니다
- `findings[]`(최대 40개) — 노드마다 `kind`, `status`, `confidence`, `evidence`(constraint, 양쪽 여백, 생성된 prop), 해당하면 `candidates`, `drawnInside`, `carries`
- `summary`, 그리고 `shapeSizeOmitted` — 위치 지정된 자식 없는 도형을 플러그인처럼 `h="100%"`에 폭 없이 쓴 노드들. 기본 출력은 그대로 두고 여기와 `projectionIssues`에서 보고합니다

| status | 누가 답하나 |
|---|---|
| `generator-approximation` | 디자인이 정한 것(STRETCH·SCALE·CENTER constraint, 직선)을 기본 출력이 표현하지 못함. `widthPolicy`가 그대로 씁니다 |
| `consumer-policy-required` | 디자인이 답하지 않는 질문 — 오른쪽에 그렸지만 왼쪽에 고정된 배지가 넓은 화면에서 어디 있어야 하는지. `candidates`에서 고릅니다 |
| `design-defined` | 디자인이 FIXED 폭으로 정한 것. 알림일 뿐입니다 |

| kind | 상황 |
|---|---|
| `right-aligned-but-held-left` | 오른쪽 가장자리 가까이 그렸지만 constraint가 왼쪽에 고정. `carries`는 그 안에 그려져 함께 옮겨질 노드 |
| `centered-but-held-left` | 양쪽 여백이 같게 그렸지만 왼쪽 고정. 후보는 left·center·stretch |
| `group-anchor-mismatch` | 그려진 컨테이너와 다른 가장자리에 고정돼, 폭이 바뀌면 둘이 갈라짐 |
| `constraint-not-expressed` | STRETCH·SCALE constraint를 기본 출력이 px 위치·폭으로 씀 |
| `center-offset-dropped` | CENTER constraint인데 중심에서 벗어나 그렸고, 기본 출력은 정확히 가운데에 둠 — 그린 폭에서도 옮겨짐 |
| `fixed-length-line-mask` | 직선을 mask로 그려, 상자가 늘어나도 선은 그린 길이에 머묾 |
| `fixed-width-in-fluid-parent` | 디자인이 FIXED로 정한 폭 |

**`widthPolicy`** 는 옵트인입니다. 주지 않으면 출력은 예전과 같습니다.

```json
{ "url": "...", "widthPolicy": { "root": "fluid", "anchors": { "2:4": "stretch", "2:6": "right", "2:12": "center" } } }
```

- 루트는 컨테이너의 폭을 받습니다(`w="100%"`, 높이는 유지. `rootLayout: "embedded"`면 원래대로 생략).
- 위치 지정된 노드의 가장자리는 이 순서로 정합니다: `anchors`에 적은 것 → 그 노드가 그려진 컨테이너를 호출자가 `right`·`center`로 고정했다면 그것 → 노드 자신의 Figma constraint. 그래서 배지 배경만 `right`로 주면 그 안의 글자도 따라갑니다.
- `right` → `right`, `stretch` → `left`+`right`(폭 없음), `scale` → `%` 폭, `center` → `left="50%"` 또는 `calc(50% ± Npx)`와 `translateX(-50%)`. 늘어나는 직선의 mask는 `maskSize="100% 100%"`, 자식 없는 도형은 자기 px 크기로 씁니다.
- 이 prop들이 그린 폭에서 원래 위치·폭을 정확히 재현한다는 것은 검증합니다(ABSOLUTE 진단의 `components.horizontal`·`width`와 `anchorSource`). 다른 폭에서 어디 놓이는지는 **호출자의 정책**이지 디자인에 대한 주장이 아닙니다.
- 캡처에 없는 node id는 거절합니다(`DEVUP_INVALID_INPUT`, `details.unknownNodeIds`) — 오타가 조용히 적용되지 않는 앵커가 되지 않도록. `jobId` 폴링에는 보낼 수 없고 원래 호출에 넣어야 합니다.
- 한 폭짜리 화면용입니다. 여러 폭을 수집한 `responsiveTsx`에는 적용되지 않습니다.

`verificationScope`는 이 응답이 무엇을 어떤 폭에서 확인했는지 따로 말합니다 — `collectedWidths`, 정적으로 확인한 것(`staticallyChecked`), 그리고 `rendered.state: "not-performed"`. 다른 폭에서 실제로 어떻게 그려지는지는 [`devup_runtime_audit`](#devup_runtime_audit--계획하고-검증할-뿐-실행하지-않는다)로 소비자 프로젝트에서 잽니다.

비용(WQUW-151 실제 화면 10개): `widthBehavior`는 0.8~2.8 KB, 계산 0.02~0.3 ms(같은 화면의 codegen 3~33 ms). 기본 출력의 TSX는 변경 전과 같습니다 — 플러그인 golden 268쌍이 통과하고, 실제 화면 10개와 합성 화면 1개의 TSX SHA-256이 변경 전 빌드와 같습니다.

**codegen이 화면 크기의 제곱으로 느려지던 것을 고쳤습니다.** 생성된 속성마다 그 속성이 sourceMap에 매핑됐는지 확인하는 감사가, 항목 하나를 볼 때마다 그 속성의 주인 노드를 sourceMap 전체에서 다시 찾았습니다(속성 수 × 항목 수²). 주인을 속성마다 한 번만 찾게 했고, 출력은 같습니다 — about 화면 세 폭의 `CodegenOutput` 전체(TSX, sourceMap, 진단, fidelity)가 변경 전과 같은 해시입니다. 실제 화면에서 폭 하나의 codegen이 약 1 s에서 70~100 ms로, 브리지로 받은 about(790 node, 세 폭) export의 투영이 15.3 s에서 0.58 s로 줄었습니다.

### 시간 트리거 Smart Animate — CSS keyframes

frame에 `After delay` 트리거로 다른 frame에 **Smart animate**하는 reaction이 있고, 그 frame이 다시 다음 frame으로 이어지면 하나의 체인입니다(처음 frame으로 돌아오면 루프). 체인의 frame들은 요청한 node의 subtree 밖에 있는 형제 frame이므로, 요청 루트가 하나일 때 snapshot 스크립트가 체인을 따라가며 추가 루트로 함께 수집합니다(다중 루트 요청은 루트 목록을 그대로 둡니다).

변환기는 플러그인의 `getReactionProps` 규칙대로 frame 사이에서 바뀌는 것 — 위치, 크기, opacity, 첫 fill, 회전(누적 delta) — 을 이름이 같은 자식에서 먼저 찾아 자식마다 `animationName={keyframes({...})}` / `animationDuration` / `animationTimingFunction` / `animationFillMode` / `animationIterationCount`(루프면 `infinite`)로 쓰고, 바뀌는 자식이 없을 때만 frame 자체에 씁니다. `0%`는 시작 frame, 각 단계는 도착 시점의 퍼센트에 직전 keyframe과 다른 속성만, 루프는 `100%`에서 시작 값으로 닫히며 duration은 되돌아가는 구간까지 셉니다. 10ms 미만 timeout은 delay로 쓰지 않습니다. `keyframes`가 쓰이면 `@devup-ui/react`에서 import됩니다.

snapshot에 없는 목적지(legacy 경로, 다중 루트 요청)는 조용히 버리지 않고 `DEVUP_CODEGEN_ANIMATION_UNREACHABLE` diagnostic으로 보고합니다.

### Figma 이름 검색

```json
{
  "url": "https://www.figma.com/design/<file-key>/<name>",
  "query": "A : STORY-F-PROOFREAD",
  "nodeTypes": ["PAGE", "SECTION", "FRAME", "COMPONENT_SET"],
  "match": "normalized",
  "limit": 20
}
```

검색 범위는 URL이 정합니다. `node-id`가 있으면 그 노드와 그 subtree만, 없으면 파일 전체를 봅니다. 응답의 `scope`가 실제로 어느 쪽을 검색했는지 보고하므로, 결과가 기대와 다를 때 범위 때문인지 이름 때문인지 구분할 수 있습니다. `limit`은 **반환할 일치 개수**입니다.

파일 전체 검색은 먼저 read-only Plugin API로 실제 `figma.root.children` page catalog를 얻고, page마다 한 번씩 전환하는 작은 query projection을 병렬 실행합니다. 전체 page snapshot을 응답하지 않으므로 큰 파일에서도 공식 MCP text 상한을 피합니다. 결과는 원문 exact, Unicode NFC·공백·대소문자를 정규화한 exact, prefix, contains 순으로 정렬하고 `match: "fuzzy"`일 때만 오타 허용 검색을 추가하며, node ID, type, page, 전체 breadcrumb와 후속 `devup_figma_export`에 그대로 전달할 canonical URL을 포함합니다.

### 링크 주변 화면 탐색

```json
{
  "url": "https://www.figma.com/design/<file-key>/<name>?node-id=1-2",
  "limit": 50,
  "includeTextPreview": true,
  "refresh": false
}
```

요구사항 제목이나 설명 node 링크가 실제 구현 화면이 아닐 때 `devup_figma_explore`를 먼저 호출합니다. `url`에는 `node-id`가 있어야 하고(없으면 `DEVUP_FIGMA_NODE_NOT_FOUND`), `limit`은 1~100 범위 밖이면 거절됩니다. anchor와 같은 공간 묶음의 frame/component 후보를 시각 순서와 canonical URL로 반환하며, 다음 요구사항 제목에서 탐색 범위를 끝냅니다.

`limit`은 **반환할 후보 개수일 뿐이고 그 이상 아무것도 아닙니다.** 디자인을 얼마나 읽을지는 바꾸지 않으므로(투영 예산은 항상 고정입니다), `limit`을 올려서 할 수 있는 일은 답을 길게 만드는 것뿐입니다. 예전에는 `limit`이 투영 예산으로 4배 확대돼 30→33으로 올렸더니 후보가 23→18로 **줄어드는** 일이 있었습니다.

잘린 이유도 이제 둘로 나눠 보고합니다.

- `truncation.candidates` — `limit`이 목록을 잘랐다는 뜻입니다. **`limit`을 올리면 나머지가 나옵니다.**
- `truncation.projection` — 수집한 스냅샷 자체가 불완전했다는 뜻입니다. **`limit`을 아무리 올려도 그 화면들은 돌아오지 않습니다.**

최상위 `truncated`는 둘의 OR입니다. 둘을 구분하지 못하면 고칠 수 없는 상황에서 `limit`만 올리며 호출을 반복하게 됩니다.

`includeTextPreview`는 **별도 예산**을 씁니다. 미리보기는 구조 투영이 쓰고 남긴 공간만 소비하므로, 켜고 끄는 것이 후보 개수·ID·`truncation.projection` 중 무엇도 바꾸지 않습니다. 같은 파일·옵션에서 이미 수집한 더 큰 탐색 결과는 exact·related-node·superset 범위로 재사용되고, 동시에 들어온 호환 요청도 공식 Figma 호출 하나를 공유합니다. `refresh: true`는 모든 재사용을 건너뜁니다. 원하는 후보의 canonical URL을 `devup_figma_export`에 넘겨 정확한 화면만 변환합니다.

탐색과 검색은 변수 catalog를 수집하지 않습니다. 정확한 UI 변환 단계에서 선택 subtree의 모든 보존 필드에 있는 `VARIABLE_ALIAS`와 paint/text/effect/grid style ID를 재귀적으로 스캔하고, 실제 사용된 ID만 공식 Figma API로 조회합니다. `outputs: ["devupJson"]`에 `scope: "file"`을 함께 준 경우에만 file 전체 로컬 catalog를 수집하고, 그 뒤 노드가 쓰는 라이브러리 변수·스타일과 변수가 alias로 가리키는 변수를 같은 방식으로 읽어 합칩니다. 그래서 문서를 함께 수집하는 파일 전체 export(`rawPayload` 등)도 테마만 받는 export와 같은 테마를 냅니다. Figma가 원시 값에 맞춰 제안하는 변수(`inferredVariables`)는 바인딩이 아니므로 사용된 것으로 세지 않습니다.

`sourcePolicy` 파라미터는 `auto`와 `direct` 둘 다 같은 동작이었으므로 제거했습니다 — 분기하지 않는 선택지는 호출자에게 틀릴 기회만 주었습니다. 경로 선택은 파라미터가 아니라 **플러그인이 붙어 있는지**가 정합니다: 붙어 있으면 브리지, 아니면 direct입니다. direct 경로는 연결과 read-only capability catalog 조회를 각각 30초, 개별 tool 호출을 5분으로 제한합니다. deadline을 넘기면 해당 remote session을 폐기하고 디자인 원문 없이 `retryable` timeout 단계만 반환합니다.

정확한 node 링크의 UI 변환은 하나 이상의 공식 `use_figma` 호출 안에서 subtree와 실제 사용 리소스를 수집합니다. 수집 스크립트는 checked-in manifest(devup-ui 변환기가 실제로 읽는 필드만)만 확인하고 — 프로토타입 체인 전체를 훑거나 미분류 필드를 `extra`에 담지 않습니다 — `null`/빈 배열/미바인딩 style ID 같은 기본값은 봉투에서 생략합니다. 결과는 항상 텍스트(`devupFastSnapshotEnvelope`)이며 PNG 같은 바이너리 transport는 없습니다. 한 subtree가 15KB 텍스트 한도를 넘으면 같은 스크립트를 `offset`을 옮겨 다시 호출하는 방식으로 텍스트 페이지네이션합니다 — 각 라운드는 그 라운드가 보낸 node에서만 리소스를 스캔해 자기 완결적이며, Rust가 여러 라운드의 node와 리소스를 병합합니다. Rust는 schema·대상 ID·node graph·리소스 참조·(페이지 중이 아닐 때의) 자식 완전성을 모두 검증한 뒤에만 결과를 채택합니다. 한 항목이라도 불일치하면 fast 결과 전체를 버리고 기존 cursor 수집을 0부터 재시작합니다. Section multi-root에서는 성공한 root와 resource는 그대로 보존하고 실패하거나 상한을 넘은 root만 legacy로 다시 수집한 뒤 원래 시각 순서로 합칩니다. direct upstream은 연결과 read-only tool catalog를 한 session에서 재사용하고 30초 TTL, 연결 종료 또는 transport 오류 때만 재연결·재검증합니다. 결과의 `stats`에는 `figmaToolCalls`, `transport`(`text` | `text-paginated` | `legacy-cursor`), `fallbackUsed`, node/variable/style 수와 byte 수만 포함되며 원본 디자인이나 인증 정보는 포함되지 않습니다.

완전성 등급은 다음과 같습니다.

- `full-local-plus-used-remote`: 로컬 전체와 사용된 외부 token을 모두 확인
- `used-tokens`: 확보한 token만 변환했으며 외부 전체를 보장하지 않음
- `resolved-values-only`: 의미 있는 token binding 없이 계산값만 확보

## 프로젝트 쪽 도구

### `devup_project_context` — 무엇을 읽고 무엇을 건너뛰는가

`scope`는 `theme`(프로젝트 `devup.json`), `api`(`openapi.json`), `db`(Vespertide `models/*.json`), `all`입니다. 호출 시점에 디스크에 실제로 있는 파일만 읽고, 세션 간 캐시하지 않으며, 없는 것을 추측하지 않습니다. 스캔 깊이는 4단계입니다.

다음 디렉터리는 스캔하지 않습니다.

- 빌드·의존성 산출물: `node_modules`, `target`, `dist`, `build`, `out`, `.next`, `.turbo`, `.nuxt`, `.venv`, `venv`, `__pycache__`, `.cache`, `coverage`, `.git`
- 중첩 체크아웃: `.worktrees`, `.worktree`, `.git-worktrees`

**제외는 조용히 일어나지 않습니다.** 무언가를 건너뛰었으면 `excludedPaths[]`에 `path`와 `reason`(`nested-checkout-directory` 또는 `nested-git-checkout`)으로 보고합니다. 파일을 하나도 못 찾았는데 제외한 것이 있으면 그 사실도 함께 보고하므로, "없음"과 "제외해서 안 보임"을 구분할 수 있습니다. 예전에는 스테일 브랜치의 `devup.json`이 권위 있는 것과 섞여 4개가 반환됐고, 어느 것이 맞는지 표시가 없었습니다.

같은 종류의 파일이 여러 개일 때는 각 항목이 `authority`(`project-root` | `package-local`)와 `appliesTo`(적용 디렉터리)를 갖고, `authorityNote`가 **어느 하나도 프로젝트 전체를 지배하지 않는다**는 사실을 알려줍니다. 코드를 쓰는 파일이 어느 `appliesTo` 안에 있는지로 골라야 합니다.

### `devup_site_check` — 홈페이지 문제와 원인

주소 하나를 점검하고, 프로젝트를 함께 주면 원인이 되는 소스를 찾습니다. 점검은 [devup-access-checker](https://github.com/dev-five-git/devup-access-checker)가 합니다. 그 도구는 항목이 **있다/없다**만 알려 주므로, 무엇이 문제인지와 얼마나 중요한지는 이 도구가 정합니다.

```json
{ "url": "https://devfive.kr", "projectRoot": "/path/to/repo/apps/landing", "areas": ["accessibility", "security"] }
```

| 필드 | 내용 |
|---|---|
| `status` | `problems` · `no-problems-found` · `unverified` · `blocked`(오류 응답이나 봇 차단) |
| `problems[]` | `severity`(`high`·`medium`·`low`) 순. `evidence`, `fix`, `sources[]` |
| `sources[].basis` | `decides`(이 파일만으로 정해짐) · `value`(보고된 값이 적힌 곳) · `candidate`(그런 것을 적는 곳. 고치기 전에 확인) |
| `unverified[]` | 판정하지 못한 항목. 통과가 아님 |
| `counts` | 문제 수와, 그 자체로는 문제가 아닌 사실(`facts`) 수 |

- 다른 페이지도 `pages`개(기본 10)까지 표본으로 봅니다. h1이 없는 페이지처럼 사이트 전체 문제는 페이지마다 원인을 찾습니다.
- 원인을 찾지 못하면 `sourceState: "not-found"`입니다. CMS에서 올린 내용이거나 CDN·서버 설정처럼 프로젝트 밖에서 정해지는 경우가 많습니다.
- 운영 화면은 지금 소스와 다른 커밋일 수 있습니다.
- 색 대비, 초점 표시, 스크립트가 그린 내용은 HTML로 알 수 없으므로 `devup_runtime_audit`로 확인합니다.

### `devup_ui_validate` — 심각도로 판정한다

응답은 다음을 담습니다.

| 필드 | 내용 |
|---|---|
| `ok` | 심각도로 판정. error가 있으면 실패, `strict: true`면 warning도 실패 |
| `okReason` | `clean` · `clean-unverified-tokens` · `info-only` · `warnings-only` · `warnings-and-info` · `strict-warnings` · `error-violations` |
| `violations[]` | `rule`, `severity`(`info`\|`warning`\|`error`), `byteRange`, `message`, `suggestion`, 그리고 위반이 놓인 JSX 여는 태그의 문서 순서 번호 `elementIndex`(0부터)와 `element`·`attribute` |
| `violationCounts` | `error` / `warning` / `info` 개수 |
| `themeNotes[]` | 비어 있는 토큰 카테고리를 종류마다 한 번씩만 요약 |
| `tokens` | `referencedByTsx`, `definedByTheme`, `unknownTokenCheckRan` |
| `checkedTokens` / `availableTokenCount` | 위 두 값과 같은 수를 예전 이름으로 유지 |
| `themeAvailable` / `themeGuardrail` | 테마를 찾았는지, 못 찾았으면 왜 |
| `layoutRisks[]` | 폭이 바뀌면 드러나는 정적 레이아웃 위험(`anchor-mismatch`, `right-aligned-but-held-left`, `centered-but-held-left`, `fixed-length-line-mask`) |
| `verificationScope` | 정적으로 검사한 것(`static`: 실행한 규칙, 토큰 검사 여부, layout 검사와 `referenceWidth`)과 렌더하지 않은 것(`runtime.state: "not-performed"`) |
| `sourceMapLink` | `sourceMap`을 넘겼을 때만. `linked`(`linkedViolations`, `unlinkedViolations`) 또는 `unavailable` |
| `designValues` | `designValues`를 넘겼을 때만. `status`(`match`·`different`·`unverified`), `differences[]`, `unverified[]`, `accepted[]`, `unusedExceptions[]`, `counts` |

규칙은 **두 갈래**입니다. 앞의 여덟은 `tsx` 하나만 줘도 돌고, 뒤의 다섯은 `files` 번들로 줄 때만 돕니다 — 파일 경로와 파일 사이의 관계를 봐야 판정할 수 있기 때문입니다.

| 갈래 | 규칙 |
|---|---|
| 항상 | `invalid-syntax`, `unknown-token`, `hardcoded-color`, `hardcoded-length`, `unknown-prop`, `runtime-value`, `missing-cursor`, `runtime-length-number` |
| `files` 번들에서만 | `file-placement`, `one-component-per-file`, `client-boundary`, `inline-style`, `react-query-states` |

`file-placement`는 **프레임워크가 강제하는 파일을 면제합니다.** `app/layout.tsx`에 default export가 없으면 빌드가 깨지므로, 그걸 지적하는 것은 따를 수 없는 권고이고 warning이라 `strict: true`에서 멀쩡한 Next.js 앱을 탈락시켰습니다. 면제 대상은 App Router의 segment 파일(`page`, `layout`, `loading`, `error`, `global-error`, `not-found`, `template`, `default`)과 metadata·이미지 규약(`sitemap`, `robots`, `manifest`, `icon`, `apple-icon`, `opengraph-image`, `twitter-image`), Pages Router의 `_app`·`_document`, 그리고 `middleware`입니다. **그 이름이 예약된 디렉터리 안에서만** 면제되므로 `src/components/error.tsx`는 여전히 일반 모듈로 판정합니다.

페이지 이름 규칙은 **라우트가 실제로 렌더하는 컴포넌트**, 즉 default export만 봅니다. 예전에는 파일 안의 모든 컴포넌트를 검사해서, 올바른 `export default function NoticePage`를 가진 파일이 그 안의 `PageContent` 헬퍼 때문에 경고를 받았습니다. `page`가 라우트 이름인 것도 라우터 디렉터리 안에서뿐이라, `src/components/page.tsx`는 라우트로 판정하지 않습니다.

`one-component-per-file`도 **라우트 segment 파일에서는 적용하지 않습니다.** 그 파일은 컴포넌트 모듈이 아니라 프레임워크 진입점이라 안의 헬퍼를 이름으로 import할 수 있는 곳이 없고, 그래서 "각 컴포넌트를 자기 파일로 옮기라"가 소비자에게 주는 것이 없습니다. 게다가 바로 위 규칙과 충돌했습니다 — `src/app/` 아래 형제 파일은 그 자체로 위반이므로, 한 라우트만 쓰는 헬퍼를 옮길 수 있는 곳이 `src/components/`뿐이었습니다. **일반 컴포넌트 파일은 그대로이고, 비공개 헬퍼도 여전히 잡습니다.**

**`tsx`도 `files`도 주지 않은 호출은 거절합니다.** 예전에는 빈 문자열을 검증해 `ok: true`, `okReason: "clean"`을 돌려줬는데, 보낸 적도 없는 코드가 통과한 것처럼 읽혔습니다.

`clean`과 `clean-unverified-tokens`는 다릅니다. 앞은 검사했고 문제가 없었다는 뜻이고, **뒤는 위반이 없었지만 `devup.json`을 찾지 못해 이 코드가 쓴 `$token`을 애초에 검사하지 못했다는 뜻**입니다.

#### 누를 수 있는 요소의 커서

`missing-cursor`는 `as="button"`이거나 `onClick`이 있는 devup-ui 요소에 커서가 없으면 경고합니다. 브라우저도 `resetCss()`도 버튼에 커서를 주지 않습니다. `cursor`, `css({ cursor })`, `_hover`의 커서, `globalCss`의 버튼 규칙이 있으면 경고하지 않고, 링크·입력칸·공용 컴포넌트·읽을 수 없는 클래스도 경고하지 않습니다.

#### 실행 중에 숫자로 넘기는 길이

`runtime-length-number`는 길이 prop(`w`, `minW`, `p`, `gap`, `top` 등)에 실행 중 숫자가 될 수 있는 값이 들어가면 경고합니다. `@devup-ui/react` 1.1.1부터는 실행 중 숫자도 4px 단위로 읽으므로, px로 여기고 넘긴 `240`이 `960px`이 됩니다. `` `${value}px` `` 문자열로 넘기면 됩니다.

타입이 `number`일 수 있으면 warning, 다른 파일에 선언돼 타입을 알 수 없으면 info입니다. 숫자 리터럴과 같은 파일의 상수, `string` 타입, `typeof`로 나눠 `px`를 붙인 값, 길이가 아닌 prop(`zIndex`, `opacity`, `flex`, `lineHeight`)은 알리지 않습니다. `projectRoot`를 주면 설치된 패키지에 변환 기능이 있는지 보고 메시지를 맞춥니다. 숫자만 든 문자열(`"240"`)도 같은 방식으로 바뀌지만 이 규칙은 찾지 못합니다.

#### 시안과 구현의 속성값 비교 (`designValues`)

토큰과 구조 검사는 값이 **존재하는지**만 봅니다. 공용 컴포넌트로 옮긴 화면이 시안과 **같은지**는 `designValues`로 확인합니다. `devup_figma_export`의 `artifactId`가 필요합니다.

- `measured`: 브라우저에서 잰 계산값을 노드별로 비교합니다. `artifactId`만 보내면 측정 함수 `collector`를 돌려주므로, 시안과 같은 폭에서 `page.evaluate(collector, [{ nodeId, selector }])`로 실행한 결과를 그대로 넘깁니다. 간격은 앞 형제와의 거리로 비교합니다.
- `tokens`: 노드가 쓰는 아이콘 경로와 색·타이포·간격 토큰을 소스와 비교합니다. `path`와 `component`(또는 큰 컴포넌트 안의 한 요소라면 여는 태그의 줄 번호 `line`)로 구현 위치를, `state`와 `conditions`(`{ "open": true }`)로 상태를 지정합니다.
- `exceptions`: 의도한 차이를 노드·속성·이유로 적습니다. `property: "*"`는 노드 전체를 뜻합니다.

```json
{
  "projectRoot": "/path/to/app",
  "paths": ["src/components/SortButton.tsx"],
  "designValues": {
    "artifactId": "…",
    "tokens": [{ "nodeId": "2056:64201", "path": "src/components/SortButton.tsx", "component": "SortButton", "state": "open", "conditions": { "open": true } }],
    "measured": [{ "nodeId": "10:3", "count": 1, "box": { "x": 0, "y": 64, "width": 400, "height": 100 }, "style": { "letterSpacing": "-0.32px" } }],
    "exceptions": [{ "nodeId": "10:3", "property": "spaceAbove", "reason": "필터가 들어갈 자리" }]
  }
}
```

이름이 달라도 `devup.json`의 모든 모드에서 값이 같은 토큰(`$textSub`와 `$editorTextSub`)은 같은 값으로 봅니다. 구현 위치를 지정하지 않으면 다른 요소의 값과 구분할 수 없으므로 미확인으로 남습니다.

다른 값은 `design-value-mismatch`·`design-token-mismatch` 오류입니다. **재지 않은 노드, 값을 모르는 조건, 다른 컴포넌트 안의 값은 통과가 아니라 `unverified`**이고 `design-unverified` 경고가 함께 나옵니다.

#### 모노레포에서 어느 `devup.json`을 쓰는가

프로젝트 루트에 `devup.json`이 있으면 그것을 씁니다. 없으면 프로젝트 안을 4단계까지 찾는데, **후보가 둘 이상이면 아무것도 고르지 않고 거절합니다.** 루트에 없는 여러 테마 중 무엇도 프로젝트 전체를 지배하지 않으므로 "그" 테마라는 것이 존재하지 않기 때문입니다.

예전에는 정렬 순서상 첫 번째를 조용히 골랐고, 그 결과 모노레포 루트를 넘기면 `apps/front` 코드를 `apps/admin` 테마로 검증해 **실재하는 토큰을 `unknown-token` error로 단정하고 다른 앱의 토큰을 고치라고 제안**했습니다.

지금은 `themeAvailable: false`와 함께 `themeGuardrail.candidateProjectRoots`가 후보마다 `devupJson`·`projectRoot`·`authority`·`appliesTo`를 돌려줍니다. **거기 적힌 `projectRoot` 값을 그대로 넘겨 다시 부르면 됩니다.** 후보가 하나뿐이면 예전처럼 그대로 해석하므로 단일 패키지 레이아웃의 동작은 바뀌지 않습니다.

하드코딩 값의 판정 기준은 **일치하는 토큰이 실제로 있는지**입니다. 있으면 `warning`으로 올리고 토큰 이름을 알려줍니다. 없으면 `info`로 낮추고 **권고 없이 사실만** 적으며 strict 모드에서도 실패시키지 않습니다. 그래서 `length` 토큰이 하나도 없는 테마가 "토큰을 쓰라"는 권고를 받는 일은 없고, 대신 `themeNotes`가 "이 테마에는 length 토큰이 없다"고 한 번 알려줍니다.

`checkedTokens`와 `availableTokenCount`는 **서로 다른 것을 셉니다** — 앞은 이 TSX가 참조한 `$token` 수, 뒤는 `devup.json`이 정의한 토큰 수입니다. 비율이 아닙니다. `tokens`가 그 사실을 이름으로 다시 말해 줍니다.

#### 위반을 Figma 노드에 잇기 — `sourceMap`과 `layoutRisks`

`devup_figma_export`가 돌려준 `sourceMap`을 그대로 `sourceMap`으로 넘기면, 각 위반에 그 속성을 만든 Figma 노드와 필드가 `source[]`(최대 3개: `nodeId`, `property`, `generatedProperty`, `resolution`)로 붙습니다. 항목은 화면 하나면 `tsx`, Section 프레임이면 `entries` 아래에 있고 둘 다 받습니다. `tsx`와 `componentTsx`를 함께 요청했다면 검증하는 코드의 `sourceMap.byOutput.<output>`을 `{"tsx": [...]}`로 넘기세요. 바이트 오프셋 없이 `elementIndex`와 속성 이름으로 잇습니다 — sourceMap 항목도 같은 번호의 `elementIndex`를 갖습니다. `elementIndex`가 없는 예전 sourceMap이면 `sourceMapLink.state`가 `unavailable`입니다. `files` 번들과 함께 넘겨도 `unavailable`입니다 — 번들은 파일마다 요소를 0부터 세므로, 한 TSX의 sourceMap을 어느 파일의 위반에 이을지 정할 수 없습니다.

이어지지 않은 위반은 `unlinkedViolations`로 세고 이유를 붙입니다. sourceMap이 그 속성을 매핑하지 않은 경우이고, export는 그런 속성을 `projectionIssues`(`DEVUP_CODEGEN_PROPERTY_UNMAPPED`)에 같은 `elementIndex`로 보고합니다. WQUW-151 실제 화면에서는 161건 중 158건, 300건 중 296건이 이어졌고, 나머지는 여러 스타일 구간을 가진 텍스트 안쪽 `<Text>`의 `color`였습니다.

`layoutRisks`는 위치 지정된 형제들이 각각 어느 가장자리에 고정됐는지 읽어 세 가지를 보고합니다.

- `anchor-mismatch`: 칠해진 형제 안에 그려졌는데 다른 가장자리에 고정된 상자
- `fixed-length-line-mask`: 늘어나는 상자 안에서 그린 길이를 지키는 mask 직선
- `right-aligned-but-held-left`·`centered-but-held-left`: 폭이 viewport를 따라가는 컨테이너 안에서 왼쪽에 고정됐지만 오른쪽 가장자리나 가운데에 그려진 상자. 손으로 넓힌 실제 공지 화면에서 Chromium이 408px 어긋남을 잰 바로 그 경우입니다. 따라간다고 보는 컨테이너는 보수적으로 고릅니다: px 폭이 없는 루트, 그리고 가로 여백·padding 없이 그 안을 꽉 채우는 in-flow 자식뿐입니다. 실제 화면 17개를 export 그대로 검사했을 때는 하나도 보고되지 않았습니다.

부모가 px 폭을 말하지 않으면 `referenceWidth`로 계산하고, 그것도 없으면 추측하지 않고 `verificationScope.static.groupsWithoutReferenceWidth`로 셉니다.

**새 검사는 `ok`, `okReason`, strict 판정을 바꾸지 않습니다.** 기존 info가 error로 바뀌는 일도 없습니다 — 결과는 `violations` 밖의 별도 키에만 실립니다.

비용: 위반마다 `elementIndex`·`element`·`attribute`가 붙어 기본 응답의 `violations`가 약 19% 커지고(WQUW-151의 300건 화면에서 88.6 → 105.5 KB), 검증 시간은 1.12 → 1.36 ms가 됐습니다. `sourceMap` 연결은 넘길 때만 일어나며, 같은 화면에서 요청 176 KB·응답 155 KB·stdio 왕복 12.6 ms(넘기지 않으면 5.2 ms)였습니다.

### `devup_stack_diff` — 휴리스틱이고, 그렇게 말한다

레이어는 `db-entity`, `entity-route`, `route-openapi`, `openapi-client` 넷이며 생략하면 전부 실행합니다. 컴파일러가 아니라 텍스트/JSON 휴리스틱이므로 모든 발견은 `confidence`를 달고 나오고, 그 값은 `low` 또는 `medium`입니다 — **`high`는 없습니다.**

`_`와 `-`의 차이는 **대조할 때만** 접습니다. Vespera가 `openapi.json`에 kebab-case를 쓰고 코드는 원문을 쓰기 때문입니다. 보고되는 드리프트는 **각 레이어가 실제로 쓴 철자 그대로** 싣고, 정규화로 일치시킨 건수는 `spellingNormalizedMatches`로 따로 공개합니다. 같은 라우트가 언더스코어판과 하이픈판으로 양쪽에 중복 신고되던 문제는 이 방식으로 사라집니다.

### `devup_visual_compare` — 렌더하지 않는다

`actual.png` 하나와 reference PNG 하나를 비교합니다. reference는 경로로 주거나 `artifactId`로 캐시된 것을 가리킵니다. 기본 threshold는 `0.005`(0.5%)이고, 원하면 diff PNG를 `auto | inline | resource`로 받습니다.

**이 도구는 스스로 그리지 않습니다.** 브라우저를 띄우지도, 명령을 실행하지도 않습니다. `actual.png`는 소비자 repository가 자기 font·asset·DevupUI 환경에서 만들어 건네는 것이고, 여기서는 순수 Rust로 픽셀만 비교합니다. 경로는 allowlist 안이어야 합니다.

그래서 **통과 여부보다 판정 근거가 중요합니다.** renderer 환경 manifest가 없거나 불완전하거나 유효하지 않으면, 픽셀이 일치해 `visual.passed`가 `true`여도 최종 판정은 `inconclusive`입니다 — 무엇으로 그린 그림인지 모르는 채 "같다"고 말하는 것은 보증이 아니기 때문입니다.

서버가 스스로 증명할 수 있는 것은 서버가 채웁니다. reference를 `artifactId`로 주고 manifest에 `referenceResource`를 빠뜨리면, 이 서버가 Figma에서 받아 들고 있는 그 PNG의 해시로 채우고 `environment.filledByServer`에 적습니다. 경로로 준 reference는 소비자의 파일이라 채우지 않습니다. 나머지 manifest 항목은 여전히 소비자가 말해야 합니다.

### `devup_feature_trace` — anchor가 없으면 거절한다

화면부터 컬럼까지 한 기능의 슬라이스를 읽어 acceptance matrix로 돌려줍니다. 출발점은 **명시적 anchor**여야 합니다 — `routePath`, `figmaNodeId` 또는 `artifactId`, `operationId` 또는 `apiPath`+`method`, `componentPath`, `tableName`.

**요구사항 산문은 anchor가 아닙니다.** "로그인 화면 만들어줘" 같은 문장만 주면 추측해서 답하지 않고 거절합니다. 근거 없이 이어 붙인 슬라이스는 틀렸을 때 어디서 틀렸는지 알 수 없기 때문입니다.

각 hop은 근거가 있거나 `UNVERIFIED`로 표시되며, 생성 산출물의 소유권(그 파일을 손으로 고치면 안 되는지), 순위가 매겨진 UI 재사용 후보, 디자인의 문자열과 request/response 필드의 대응, 필수 상태 커버리지, 그리고 잘림이 일어났다면 그 상한을 함께 보고합니다. `requirement`와 `acceptanceCriteria`를 넘기면 **해석하지 않고 그대로** 실어 돌려줍니다.

정적 파싱은 런타임 동작을 증명하지 않습니다. 이 도구가 "연결돼 있다"고 말하는 것은 코드가 그렇게 적혀 있다는 뜻이지, 실행했을 때 그렇게 동작한다는 뜻이 아닙니다.

### `devup_runtime_audit` — 계획하고 검증할 뿐, 실행하지 않는다

생성한 화면이 그린 폭이 아닌 폭에서 어떻게 그려지는지는 렌더해 봐야 압니다. 이 도구는 그 실행을 **계획하고 검증**하며, 실행은 소비자 프로젝트가 합니다. 서버는 브라우저를 띄우지도, 명령을 실행하지도, URL을 가져오지도 않습니다. Playwright는 MCP 서버의 의존성이 아니라 소비자가 설치하는 실행기 `harness/runtime-audit`의 의존성입니다.

1. `plan` — viewport, 화면(`routePath`, 또는 role과 접근 가능한 이름·testId·텍스트로 요소를 찾는 `click`·`fill` 단계), 기하 검사(`no-horizontal-overflow`, `contained`, `aligned`, `spans`, `visible`)를 담은 선언형 계획을 검증해 허용된 root 아래 `outputPath`에 씁니다. 모든 객체가 모르는 필드를 거절하므로 명령이나 스크립트를 실을 자리가 없고, URL은 자격증명 없는 http(s)여야 하며, 실행 중 `allowedOrigins` 밖으로 가는 요청은 막힙니다. `planId`는 정규화한 계획의 SHA-256입니다.
2. 실행 — 소비자 프로젝트에서 `node run.mjs --plan plan.json --out out`. viewport마다 프로필·쿠키·저장소 없는 새 브라우저 context를 쓰고 `report.json`과 스크린샷을 씁니다. 시간 상한에 걸리거나 중단되면 끝낸 만큼을 `partial`·`aborted`로 쓰며, 이어서 실행하지는 않습니다.
3. `ingest` — 보고서를 그대로 믿지 않습니다. 계획 id와 계획 파일 해시에 묶이지 않은 보고서나 바뀐 스크린샷은 `rejected`(`plan-edited`, `report-for-another-plan`, `plan-file-differs`, `artifact-changed`)이고, 모든 개수를 항목에서 다시 셉니다. 없는 항목은 `not-run`이지 통과가 아니며, 환경 오류(콘솔·네트워크 오류, 빠진 폰트, 다른 viewport 폭)가 있으면 실패도 `inconclusive`입니다. 응답의 `evidence`가 서버가 직접 확인한 것과 실행기가 신고만 한 것을 나눕니다.

시각 원본은 Figma 프레임을 그린 폭에만 있습니다(`figmaReferences[].visualOriginalAt`). 그 폭의 스크린샷은 `devup_visual_compare`로 비교하고, 나머지 폭에서는 레이아웃 검사만 의미가 있습니다.

`ingest`는 그린 폭에서 찍혀 검증된 스크린샷마다 **바로 부를 수 있는 `devup_visual_compare` 호출**을 `visualComparisons[]`로 돌려줍니다. audit이 아는 것 — 스크린샷 경로(`actual`·`actualPng`), viewport, 실행기가 신고한 브라우저 버전(`renderer`), OS·locale·timezone, 그 run에 환경 오류가 있었는지(`environmentStatus`) — 은 채워져 있고, 소비자만 말할 수 있는 것(reference의 `artifactId`, `tsxResource`, `themePath`, `assetDirectory`, `devupUiVersion`, `fontManifest`)은 `consumerMustAdd`가 이름으로 댑니다. 그대로 불러도 `inconclusive`가 될 사정 — scale 1이 아닌 캡처, viewport보다 긴 페이지의 full-page 캡처, 환경 오류 — 은 `blockers`가 미리 말합니다. 예전에는 audit 스크린샷을 비교기에 넣으면 이 항목들이 비어 언제나 `inconclusive`였습니다.

360·768·1200·1440 폭 × 화면 2개 × 검사 8개 계획에서 `plan`은 4.5 ms(structured content 9.2 KB), 스크린샷 8장을 확인하는 `ingest`는 18.9 ms(12.5 KB)였습니다. 중단된 실행 이어가기(resume), 부수효과가 있는 단계, 데모 녹화·TTS·자막, 인계 패키지는 구현하지 않았습니다.

### `devup_screen_plan` — 화면 계획 먼저, 확인은 한 번, 구현은 그 다음

"이 디자인을 구현해줘"를 받은 에이전트가 곧바로 페이지를 쓰면, 어느 Figma 화면이 어느 URL이 됐는지 사용자는 끝내 모릅니다. 그래서 순서를 고정합니다.

1. `draft` — Section/frame 링크(또는 브리지 선택, 또는 앞선 `devup_figma_explore`의 `screens`)와 `projectRoot`를 받아, 이름이 같은 프레임을 그룹으로 모으고(한 페이지인지 여러 페이지인지는 그룹마다 묻되, 같은 Section 안의 여러 폭이면 "One responsive page", 다른 Section이면 "Separate pages"를 추천), 화면마다 `proposedRoute`·`routeEvidence`·`existingFile`·`sharedParts`·`openDecisions`를 담은 `.devup/screen-plan.json`과 같은 내용의 `.devup/screen-plan.md`를 씁니다. 근거 없는 라우트는 `proposedRoute: null`, `routeEvidence: "UNVERIFIED"`이고 질문이 됩니다. 응답의 `questions`는 질문 도구(OpenCode `question`, Claude Code `AskUserQuestion`)에 그대로 넣는 모양 — `id`, 30자 이하 `header`, `question`, 추천을 맨 앞에 두고 " (Recommended)"를 붙인 `options[{label, description}]`, `multiple` — 이고, 한 번에 최대 4개씩 나눈 `questionRounds`와 `askInstruction`이 함께 옵니다. 라운드는 구현 전에 연달아 모두 묻습니다. `when`이 붙은 질문(예: "Separate pages"를 고른 그룹의 프레임별 라우트, "Review individually"를 고른 이름 추정 항목)은 그 답일 때만 묻습니다. 레이어 이름으로 추정한 라우트는 "Accept all (Recommended)" / "Review individually" 한 질문으로 묶어 확인합니다.
2. `confirm` — 해당하는 질문 id별 답을 **한 번에** 받습니다. 하나라도 빠지면 빠진 id를 이름으로 대며 거절하고, 아무것도 바꾸지 않습니다. 확정 뒤 구현 중에는 사용자에게 아무것도 묻지 않습니다. 새로 생긴 결정은 추천안이나 가장 보수적인 선택을 따르고 `assume`으로 계획의 `assumptions`에 남기며, `status`와 최종 보고에 함께 나옵니다.
3. `status` — 확정된 계획을 `devup_project_context scope:"routes"`의 실제 페이지와, 선택적으로 `devup_runtime_audit`의 plan/report에 대조합니다. URL마다 구현 여부와 폭별 `pass`·`fail`(가로 넘침, 페이지 오류 등 이유)·`not-run`을 내고, 요약 한 줄(`7 URLs: 5 implemented, 3 verified at all widths, /about overflows at 390`)과 `URL | Figma screen | file | status | widths verified | screenshots` 표를 줍니다. audit 항목이 없는 폭은 `not-run`이지 `pass`가 아닙니다.

`devup_figma_export`는 `projectRoot`가 있고 페이지를 쓰는 호출(`pageScaffold` write, `app/` 아래 `outputPaths`, `outputPaths`가 있는 여러 프레임·`allScreens`)인데 그 프레임을 덮는 확정 계획이 없으면 쓰지 않고 `status: "plan_required"`와 `devup_screen_plan draft`로 가는 `nextAction`을 돌려줍니다. 컴포넌트 하나, 쓰지 않는 미리보기는 막지 않습니다. 확정 계획이 있으면 `pageScaffold.route`는 계획에서 가져오고, 다른 라우트를 넘기면 `routeMismatch`로 거절합니다. 전체 흐름은 `devup_skills`로 설치하는 `devup-implementation-plan` 스킬에 있습니다.

디자이너마다 이름 짓는 방식이 달라서, 프로젝트는 선택적으로 `.devup/screen-plan.config.json`에 `modalKeywords`(모달로 볼 레이어 이름 단어, 기본 목록을 대체), `routeAliases`(레이어 이름 → 라우트), `widthGrouping`(한 Section 안의 여러 폭: `responsive` | `separate` | `ask`, 기본 `ask`), `excludeKeywords`(구현 대상이 아닌 영역을 표시하는 단어, 기본 목록을 대체), `includeKeywords`(이 단어가 든 이름은 제외하지 않음)를 둘 수 있습니다. 있는 항목은 근거로 쓰이고 그에 해당하는 질문을 대신합니다.

범위는 링크가 가리킨 노드 아래로만 한정합니다. 파일 전체나 다른 페이지로 넓히지 않고(`outOfScope`에 기록), 이름이 휴지통/trash, 아카이브/archive, 구버전/old, 사용안함/deprecated, 백업/backup, 작업중/draft/WIP, 테스트/test, sandbox, playground, 사본/copy인 페이지·Section·프레임과 숨겨진 프레임은 짓지 않습니다. 제외한 것은 `excluded`에 이유와 함께 남기고 `.md`와 확인 질문("These N were excluded ... Accept the exclusions (Recommended) / Review individually")에 보여 줍니다. 링크 자체가 그런 영역 안을 가리키면 제외하지 않고 한 번 묻습니다.

같은 이름의 프레임이 서로 다른 Section에 있으면(PC/Mobile처럼 기기 이름 Section 포함) 서버가 정하지 않습니다. Section 이름·프레임 이름·폭·nodeId와 관련 있어 보이는 이유를 적은 질문으로 "Separate pages: the sections are different pages", "One responsive page: the sections only split by device"(모든 Section 이름이 기기 이름일 때만 추천), "The Figma structure is wrong: I will fix it" 중에서 묻습니다. 한 화면이 여러 Section에 나뉜 경우, Section 밖에 홀로 있는 프레임, 한 Section 안의 같은 이름·같은 폭 중복도 같은 "고치겠다" 선택지로 묻습니다. 고치겠다고 한 프레임은 짓지 않고 `status`와 최종 보고의 "Design fixes requested"에 옮기거나 이름을 바꿀 프레임과 Section을 정확히 적습니다. 에이전트는 기다리지 않고 나머지를 계속합니다. export gate는 제외되었거나 디자인 수정 대상인 프레임의 페이지 쓰기를 가정(`assume`)이 있어도 거절합니다.

사이트 완성도: Figma가 그린 것만으로 만든 사이트는 hover·focus·전환·metadata·아이콘이 없어 "죽어" 보입니다. 그래서 계획은 둘로 나눕니다. **에이전트가 묻지 않고 채우는 것**(`defaults`에 기록, 최종 보고에 표시): 모든 링크·버튼·카드·탭·입력의 `_hover`·`_focusVisible`·`_active`·`_disabled`·`cursor`(Figma 상태 variant 우선, 없으면 기존 테마 토큰으로만 만든 작은 대체 — 새 색은 만들지 않음), 한 번만 정의한 약 0.2s `transition`, `_motionReduce`, 루트·페이지별 `metadata`(openGraph 포함, devfive-frontend 규칙), `<html lang>`, alt, 이미지 크기, not-found 페이지. **같은 사전 질문 라운드에서 묻는 것**: 파비콘·공유(OG) 이미지(기존 파일, 범위 안의 Figma 로고/og 노드, 직접 제공 중에서 — 직접 그리거나 생성하지 않음), 프로젝트에 없을 때만 사이트 이름·운영 URL, 흔적이 있을 때만 분석/인증 태그, hover 이상의 모션("None" 추천). `.devup/screen-plan.config.json`의 `favicon`·`ogImage`·`siteName`·`siteUrl`·`motion`으로 미리 답할 수 있습니다. `status`는 파비콘, URL별 metadata, OG 이미지, hover/focus 적용 비율, reduced-motion을 filled / asked-and-answered / missing으로 보고하고, `devup_ui_validate`는 상태 없는 상호작용 요소(`interactive-states`), transition 없는 `_hover`(`hover-transition`), metadata 없는 page/layout(`page-metadata`), projectRoot에 아이콘이 없는 앱(`app-icon`)을 알립니다.

상호작용은 역할별 레시피로 채웁니다(버튼·보조 버튼·텍스트 링크·링크 카드·내비/탭·아이콘 버튼·입력·아코디언·모바일 메뉴마다 hover, pressed, focus 링, 현재 페이지(`aria-current`), 펼침(`aria-expanded`), disabled, loading). 절제가 규칙입니다: Figma 상태 variant 우선, 기존 토큰만, 상태당 속성 2개 이하, 150–250ms 한 번 정의, bounce·무한 애니메이션 금지, 이동 4px·scale 0.97–1.05 이내, `_motionReduce`에서 모두 끔, 상호작용 없는 요소는 hover 없음. 페이지 전환(View Transitions)은 항상 켭니다: 의존성 업데이트가 먼저 돌아 항상 최신 Next·React이므로 버전을 보지 않고 `import { ViewTransition } from 'react'`를 각 `page.tsx`에 씁니다(짧은 cross-fade, reduced-motion에서 끔). 설정 파일의 `viewTransitions: false`나, `updateDependencies: false`로 React 19.3 미만에 머문 경우에만 건너뜁니다. 동작은 의심하지 않고 검증합니다: runtime audit의 `view-transition` 검사가 링크를 따라가 `document.startViewTransition` 호출(또는 cross-document `pagereveal`)을 확인하고, 실패는 고칠 버그입니다. 저장소에 앱이 여럿이면 이름 순서가 아니라 의미로 고릅니다: 마케팅 화면은 공개 사이트(`apps/front`), "Admin - 회원관리" 같은 화면은 `apps/admin`, 섞인 파일은 화면마다 앱을 정합니다(route 표의 `app` 열). 기준은 "관리자라는 분명한 근거가 없으면 공개 사이트"라서, 단서 없는 화면도 공개 사이트로 가고 공개 사이트로 보이는 앱이 하나도 없을 때만 묻습니다. 에이전트 자신의 질문은 `extraQuestions`로 같은 사전 라운드에 넣고, 끝은 제출 체크리스트(모든 URL 구현, build·lint·typecheck 통과, validate 오류 없음, 아래 audit의 실패 0, 사이트 완성도 채움, 최종 보고서)입니다.

#### 모든 것을 시각으로 검증하고, 멈추지 않는다

규칙은 셋입니다: **모든 화면·섹션·에셋을 그려진 모든 폭에서 시각으로 검증한다**, **기다리느라 멈추지 않고 작업 순서를 바꾼다**, **완료 = 실패 0, 아니면 증거와 함께 unresolved로 남긴다**.

- `devup_screen_plan` `action: "auditPlan"`(확정 뒤)은 확정된 URL마다 runtime audit 계획을 `.devup/runtime-audit/<slug>/plan.json`에 쓰고 실행기를 `.devup/runtime-audit/runner/`에 한 번 씁니다. `artifacts`에 그 계획 프레임들의 `devup_figma_export` artifactId를 모두 넘깁니다. 폭은 그려진 폭(뷰포트 높이 = 프레임 높이) + 1440/1100/858/390입니다. 모든 폭에서 page health(페이지 오류·콘솔 오류·"This page couldn't load"/"Application error" 텍스트 없음), 가로 넘침, 잘린 텍스트, 내비 잘림을 보고, 그려진 폭에서는 페이지 전체를 referencePng와, 프레임의 최상위 자식(섹션)과 에셋을 각자의 native-node 렌더와 비교하고, 섹션·카드·에셋의 크기와 **위치**(`bounds` 검사; 카드 순서가 틀리면 실패)를 봅니다. 링크·버튼 전체의 hover/focus와 다음 URL로의 view-transition 검사도 들어가며, view-transition은 코드가 맨 뒤로 보내고 실행기가 끝나면 원래 URL로 돌아옵니다. 빠진 referencePng·렌더·프레임은 `missingReferences`에 만드는 export 호출과 함께 나옵니다 — 조용히 건너뛰지 않습니다.
- Figma 노드 속성은 기본으로 끕니다. export 스키마가 지원할 때만 `figmaNodeIds: true`로 켜고, 속성이 없는 검사를 통과로 간주하지 않습니다.
- `status`에 `auditPlanPath`·`auditReportPath`를 주면 모든 실패를 분류합니다: `runtime-error`, `overflow`, `layout-position`, `layout-size`, `asset-mismatch`(멀티컬러 SVG에 mask, 잘못된 파일, crop/objectFit 순으로 원인 제시), `section-visual`, `page-visual`, `interaction`, `view-transition` — 각각 Figma 노드, 코드 파일, 구체적인 수정 힌트를 담습니다. 반환된 `visualComparisons` 호출(`threshold`·`diffPath` 포함)을 돌리고 결과를 `visualResults`로 넘깁니다. 안티앨리어싱은 실패가 아닙니다: 바뀐 픽셀 비율 허용치가 페이지·섹션 3%, 에셋 5%이고, 설정 `visualThresholds`(`page`, `section`, `asset`, 노드별 `nodes`)로 조정합니다.
- 같은 finding은 새 실행마다 한 번만 시도로 셉니다. `maxFixAttempts`(설정, 기본 3)번 고치고도 실패하면 스크린샷·diff 경로와 함께 `unresolved`로 기록하고 작업 큐에서 뺍니다. `workQueue`는 URL마다 build → audit → fix → compare 순이고 막힌 일은 뒤로 갑니다.
- 확정 뒤 생긴 결정은 `action: "defer"`(`decision: {id, about, question, options, recommended, destructive}`)로 남기고 계속 일합니다. 마지막에 `assume`(`about`: 결정 id)으로 추천안을 택하고, 파괴적인 결정은 만들지 않은 채 보고서에 남습니다. 실행기를 설치할 수 없으면 `toolingUnavailable`로 그 URL의 audit를 inconclusive로 두고 계속합니다.
- `status`의 `finalReport`: URL × 폭 표(health, geometry, drift / converter bugs, page, section, asset, interaction, 스크린샷, diff), converter bug와 repro 파일, unresolved finding과 증거, 처리된 보류 결정, 가정, 디자인 수정 요청, 제외, 의존성 줄.

#### 레이아웃은 정확히 맞아야 한다

Figma 프레임은 정적으로 변환되므로, 그려진 폭에서 크기·위치·padding·gap은 "대충 맞는가"가 아니라 맞거나 틀리거나입니다. 그래서 `bounds` 검사에는 설정 가능한 허용치가 없고 반올림 0.5px만 허용합니다(Chromium의 getBoundingClientRect는 1/64px LayoutUnit을 DPR 1에서 픽셀에 맞추지 않고 돌려주고, Figma의 소수 px는 변환기가 반올림해 씁니다). 계획된 폰트가 먼저 로드되므로 텍스트 박스도 정확해야 하며, 폰트가 없으면 레이아웃 실패가 아니라 환경 오류입니다. 이미지·픽셀 비교만 안티앨리어싱 임계값(페이지·섹션 3%, 에셋 5%)을 유지합니다. 그려진 폭 사이에는 디자인이 없으므로 health, 넘침, 포함, 잘린 텍스트, 내비만 봅니다.

불일치는 승인하지 않고 원인으로 분류합니다. `projectRoot`가 있는 export는 노드마다 쓴 내용을 `.devup/exports/<노드>.json`에 기록하고, `status`가 실패한 요소의 코드를 그 기록과 비교합니다.

- `code-drift`: export가 쓴 속성이 빠졌거나 바뀌었거나, export가 쓰지 않은 레이아웃 속성이 더해졌습니다(핸들러·hover 스타일·링크 추가는 drift가 아닙니다). 해법은 export 값 복원이며, 레이아웃을 손으로 조정하지 않습니다.
- `converter-bug`: 코드가 export 그대로인데 브라우저 박스가 Figma와 다릅니다. devup-mcp 결함이므로 재현 정보(file key, node id, Figma 박스, DOM 박스, 생성된 props, sourceMap 항목)를 `.devup/converter-bugs/<노드>.json`에 쓰고 `converterBugs`와 최종 보고서에 남깁니다. 결정적인 결과라 재시도하지 않으며 `maxFixAttempts`도 쓰지 않습니다. 사이트를 마치려고 로컬 override를 둘 수는 있지만 repro 파일을 가리키는 주석이 있어야 합니다.

폭마다 프레임이 따로 있는 페이지를 `responsiveTsx`로 합치면 각 요소가 `data-figma-node-id`(가장 넓은 폭의 노드)와 `data-figma-node-ids="1440:12:34 390:56:78"`(그려진 폭마다 `폭:노드`, 공백 구분, `[data-figma-node-ids~="390:56:78"]`로 선택)를 가집니다. audit 계획은 폭마다 그 id로 섹션·카드·에셋을 찾고, 어떤 폭에서 그리지 않은 요소는 그 폭에서 숨겨져 있는지(`hidden` 검사) 확인합니다.

동적 라우트(`[slug]`, `[id]`, catch-all)는 `notAudited`로 넘기지 않고 실제 URL로 검사합니다: 라우트의 `generateStaticParams`(리터럴, 또는 읽는 로컬 데이터 파일) → 이미 검사한 페이지의 `a[href]`(실행기가 페이지마다 모으고 다음 `auditPlan`이 사용) → 매핑된 Figma 상세 프레임의 제목으로 만든 샘플(가정으로 기록) 순서이며, 10개 이하면 전부 검사합니다. 셋 다 없을 때만 이유와 함께 `notAudited`입니다.

DevupUI가 audit 속성을 기본으로 제거하며 `DEVUP_AUDIT=1`이면 유지합니다. audit를 위해 앱의 빌드 설정을 바꾸거나 별도 strip 플러그인을 등록하지 않습니다. 일반 프로덕션 빌드 산출물에 `data-figma-node-id(s)`가 없는지 확인합니다. 이전 서버가 별도 플러그인 파일을 반환해도 앱 설정에 연결하지 않습니다.

최신 스택이 기본입니다: Next App Router를 vinext(Vite)로 실행하고, bun workspaces(`apps/*`), devup-ui, oxlint(eslint-plugin-devup), 최신 버전. `vinext` 의존성·`vinext` 스크립트·vinext를 import하는 `vite.config`가 있으면 `next` 의존성이 없어도 App Router 앱으로 보고, `devup_project_context`의 ui/routes가 앱별 `frameworks`를 알려 줍니다. 구현 전에는 묻지 않고 저장소 루트에서 `bunx @dependency-check-updates/cli -d -u --rm`(-d: 루트 아래 모든 manifest, -u: 복구 가능한 일괄 적용, --rm: 각 manifest 옆의 lockfile·설치 디렉터리 삭제 — Cargo.lock·target/ 포함) → `bun install` → build·lint·typecheck를 하고, 라이브러리 API는 기억이 아니라 현재 문서를 봅니다. 결과는 `assume`의 `dependencyUpdate`로 남기고 `status`에 dependencies 줄로 나옵니다. 앱이 없으면 `dev-five-git/service-template`에서 시작하고(이름·구성만 질문), `next` CLI 프로젝트에는 "Migrate to vinext (Recommended) / Keep next"를 한 번 묻습니다. 설정 파일의 `framework`·`updateDependencies: false`로 미리 답할 수 있습니다.

명시적 시작점 `/devup [figma url] [notes]`: `devup_skills install`이 `devup` 스킬을 다른 스킬과 함께 쓰고(Claude Code는 프로젝트 스킬을 같은 이름의 슬래시 명령으로 제공하므로 `.claude/skills/devup/SKILL.md`가 곧 `/devup`), OpenCode에는 `.opencode/command/devup.md`도 씁니다. 명령 위치가 검증되지 않은 다른 런타임은 지원하지 않는다고 보고합니다. `devup_skills status`의 `command`가 설치 여부를 알려 줍니다. `/devup` 없이도 Figma로 페이지나 사이트를 만들어 달라는 요청이면 같은 흐름을 시작합니다.

작업 뒤 회고 `/devup-retro [범위 또는 메모]`: devup-mcp로 한 작업이 끝난 뒤 한 번 입력하면, devup-mcp가 처음 호출된 시점부터 지금까지의 대화에서 사용자가 결과를 고치거나 마무리하려고 직접 써야 했던 후속 프롬프트(“애니메이션을 추가해야 함”, “UI가 잘못됐어”, 간격·너비, 한글 줄바꿈, 누락된 상태, 잘못된 에셋, 실행하지 않은 테스트, 틀린 CI 증거 등)를 모읍니다. 세 단계이며 합치지 않습니다.

1. **review**: 항목마다 사용자 프롬프트 원문 인용, 무엇이 잘못됐는지, 증거(파일·노드·도구 출력), 그리고 그것을 막았어야 할 surface 하나(`codegen`, `export-output`, `validation-rule`, `runtime-audit`, `skill-guidance`, `bootstrap-instructions`, `project-plan-intake`, `out-of-scope:devup-ui|app|figma-data`)를 적습니다. 사용자 프롬프트 증거가 없는 항목은 넣지 않고, 설치된 버전에서 이미 고쳐진 항목은 `fixed-in-installed`/`fixed-not-installed`/`already-recorded`로 표시합니다(릴리스 노트를 읽지 못하면 `unverified`).
2. **confirm**: 목록을 표로 보여 주고 질문 도구로 `OK / Edit items / Drop items / Cancel`을 묻습니다. 확인 전에는 아무것도 쓰지 않고 개선 프롬프트도 출력하지 않습니다. 프로젝트에 `.feedback/` 폴더가 있을 때만 기록 저장 여부를 함께 묻습니다.
3. **prompts**: `OK` 뒤에 surface별로 붙여 넣을 수 있는 devup-mcp 개선 프롬프트를 사용자 언어로 출력합니다. 각 프롬프트는 목표, 구체적 필수 동작, 수용 기준·회귀 테스트, 범위 경계를 가집니다. 저장을 선택했다면 `.feedback/`의 기존 형식·번호·index를 그대로 따라 항목별 기록을 추가합니다.

`/devup`과 같은 경로로 배포됩니다: `devup_skills install`이 `devup-retro` 스킬을 쓰고(Claude Code에서는 `.claude/skills/devup-retro/SKILL.md`가 곧 `/devup-retro`, Codex 등은 `.agents/skills`에서 이름으로 로드), OpenCode에는 스킬 본문으로 만든 `.opencode/command/devup-retro.md`도 씁니다. 설치하지 않은 워크스페이스에서는 MCP 프롬프트 `devup-retro`(인자 `scope`, `language`, 둘 다 선택; Claude Code에서는 `/mcp__<서버 이름>__devup-retro`)로 같은 본문을 받습니다. `devup_skills`의 `retro` 액션은 읽기 전용으로 설치된 빌드(`server`), 이 서버 프로세스가 처리한 devup-mcp 호출 기록(`callLog`: 도구·action·outputs·시각·성공 여부, 최대 200개, 인자 내용과 결과는 보관하지 않으며 재연결하면 비워짐), surface 목록, `.feedback/` 상태(`nextNumber`, index, 최근 기록)를 돌려줍니다. 명령 이름은 `crates/devup-mcp/src/server/skills/commands.rs`의 `retro_name!` 한 곳에서 정합니다.

완료 시 회고 제안: devup-mcp를 쓴 작업이 끝나면 에이전트는 최종 완료 보고의 마지막에 사용자 언어로 한 번 묻습니다. 한국어는 “작업이 완료되었습니다. 지금까지 진행한 내용을 개선하기 위해 /devup-retro 를 실행할까요?”, 그 외에는 같은 뜻의 영어 문장입니다. 스킬이 설치돼 있으면 `/devup-retro`, 아니면 MCP 프롬프트 형태 `/mcp__<서버 이름>__devup-retro`를 씁니다. 이 규칙은 계약 식별자 `offer-devup-retro-in-final-report`(developmentContract v5)와 delivery-quality의 “Final report: offer the retrospective”, devfive-frontend·devup·devup-implementation-plan 스킬의 최종 보고 단계, `devup://guide/usage`에 있습니다. 완료를 뜻하는 도구 결과에만 `nextSuggestedAction`(id, invocation, `message.ko`/`message.en`, 규칙)이 붙습니다: `devup_runtime_audit` completion의 `reportAllowed: true`, `devup_screen_plan` status의 `completion.reportAllowed: true`, `devup_stack_diff`의 네 layer 전부 checked + drift 0. export의 `deliverable.isFinal`과 `devup_ui_validate` 통과는 작업 중 여러 번 나오는 중간 결과라 붙지 않습니다. 완료된 작업당 한 번만 제안하고, 중간 호출·실패·미해결 상태에서는 제안하지 않으며, 사용자가 수락하기 전에는 실행하지 않습니다.

질문 도구에 호출당 개수 제한이 없으면(OpenCode `question`) 평평한 `questions` 목록을 한 번에 묻고, 제한이 있으면(Claude Code `AskUserQuestion`: 4) `maxQuestionsPerRound`(기본 4)로 나눈 `questionRounds`를 연달아 묻습니다.

## 읽기 전용·개인정보 보호

- upstream 호출은 `get_metadata`, `get_variable_defs`, `get_design_context`, `get_code_connect_map`, `get_screenshot`과 내장된 read-only `use_figma` script로 닫혀 있습니다.
- 사용자 입력 JavaScript를 받지 않으며 Figma document mutation API를 호출하지 않습니다. `figma.io.write`는 asset export(`devup_figma_export`의 `assetRequests`)에만 read-only로 사용하며 Figma 파일을 변경하지 않습니다. fast snapshot/theme envelope는 항상 텍스트로만 반환되며 바이너리 transport를 쓰지 않습니다.
- stdout에는 MCP frame만 출력하고 trace는 stderr로 보냅니다.
- access token, refresh token, OAuth code, PKCE verifier는 Debug, trace와 MCP error에 포함하지 않습니다.
- Figma snapshot과 screenshot을 기본적으로 디스크에 저장하지 않습니다.
- `devup_runtime_audit`는 브라우저를 띄우거나 명령을 실행하지 않습니다. 계획은 실행되지 않는 데이터이고, 실행기의 스크린샷은 소비자의 보고서 디렉터리에만 남으며 응답에는 해시와 검증 상태만 실립니다.
- screenshot, asset, TSX resource는 bounded memory artifact와 같은 TTL을 가지며 resource manifest에는 이름·MIME·크기·hash만 노출됩니다.
- 호환성 fixture는 고정한 JavaScript 플러그인의 268개 synthetic 입력입니다. 별도의 WQUW-151 회귀 fixture는 공식 MCP에서 read-only로 수집한 디자인 node/텍스트/token 이름만 포함하며 OAuth token, header, callback parameter, 사용자 계정·email은 포함하지 않습니다.

### 플러그인 호환성 corpus

`fixtures/devup-figma-plugin`은 `dev-five-git/devup-figma-plugin`의 고정 commit `243db650f1d635ab5385546a2a297eae4ea93515`에서 수집한 54개 test file과 978개 passing-test inventory를 추적합니다. upstream test 252개가 만든 JSON/golden 268쌍은 Rust serde/codegen 경로에서 byte parity를 전부 실행하고, 666개는 같은 동작 영역의 실제 Rust assertion에 연결했습니다. 나머지는 plugin module/codegen handler/iframe/notify/browser download 수명주기 38개와 read-only MCP가 의도적으로 수행하지 않는 Figma document/style/import write 22개입니다. `not_ported`는 0개이며, 비-parity 항목도 구체적인 MCP 경계 test를 가리킵니다. 즉 정확한 보장은 “268/268 snapshot byte parity, 666개 실행 가능한 대표 Rust assertion 연결, 60개 명시적 runtime/write 경계, 978-entry inventory”이고 JavaScript assertion 978개를 각각 별도 fixture로 복제했다는 뜻은 아닙니다. manifest는 LF로 정규화한 fixture와 snapshot 536개 파일의 SHA-256을 검증하고, coverage registry는 ledger가 실제 Rust test symbol 또는 근거가 있는 비-parity 분류만 참조하도록 강제합니다. 상세 분류와 실행 방법은 [`fixtures/devup-figma-plugin/README.md`](fixtures/devup-figma-plugin/README.md)를 참고하세요.

### 실제 Figma JSON contract gate

`crates/devup-mcp/tests/live_figma_contract.rs`는 기본적으로 ignore됩니다. `DEVUP_MCP_LIVE_FIGMA=1`을 설정하고 공식 MCP의 fast `use_figma` 결과를 stdin에 한 줄로 전달하면 실제 payload를 디스크에 쓰거나 출력하지 않고 envelope 무결성, serde round-trip, 요청 context, node/리소스 수와 DevupUI codegen을 검증하고 안전한 count/hash 요약만 출력합니다. 별도의 비-ignore corruption test는 깨진 fast 응답이 legacy metadata 수집으로 원자적으로 폴백하는지 확인합니다.

`crates/devup-mcp-figma/tests/explore_script_behavior.mjs`는 compile-in `explore.js` 자체를 mock Figma scene graph에서 실행합니다. 두 단계 이상 중첩된 화면의 parent chain, 화면이 없는 1,000-node Section의 `projectionLimit * 8` 방문 상한, 필수 node만 남기는 14,000자 이하 fallback을 검증하며 CI의 Node 내장 test runner로 실행됩니다. 제품 binary와 기본 Cargo test에는 JavaScript runtime 의존성이 추가되지 않습니다.

legacy 경로에서 실제 확인된 공식 metadata는 XML text content envelope이며, local 변수/style은 catalog 후 resource 단위로 수집합니다. style의 `consumers`처럼 단일 field가 공식 MCP의 text 상한(실측 20,480 UTF-8 바이트, 넘는 만큼 잘리고 `// truncated to 20kb`가 붙음)을 넘을 수 있으므로, base field와 320개 단위의 compact consumer relation을 분리해 읽고 Rust에서 원래 exhaustive JSON shape로 재조립합니다. legacy node snapshot도 byte budget과 cursor를 사용해 같은 상한 아래에서 자동 재개합니다. range의 누락·중복이나 수집 중 목록 변경은 성공으로 숨기지 않고 오류로 처리합니다.

### Server module ownership

`server/mod.rs`는 MCP tool router, service construction, handoff 연결과 `ServerHandler`만 소유합니다. `projection.rs`는 TSX/theme/source-map/asset/reference output 생성과 delivery transaction을, `validation.rs`는 output/schema/artifact capability 입력 검증을 담당합니다. `delivery.rs`, `artifacts.rs`, `output.rs`, `resources.rs`, `quality.rs`는 각각 크기 결정, memory artifact, allowlisted filesystem transaction, MCP resource protocol, typed 품질 집계를 담당하며 source-level boundary test가 generator와 filesystem 구현이 router로 되돌아오는 것을 막습니다.

2026-09-01 실제 파일 검증에서는 13개 page 전체 검색으로 `[FR-026] 본연체` Section (`4217:7743`)을 찾고, 그 안의 360×740 화면 10개를 시각 순서대로 인덱싱해 `A : STORY-F-PROOFREAD` (`3879:35518`)를 정확한 대상으로 선택했습니다. Section 전체 fast envelope는 8 MiB 안전 상한을 넘어서므로 성공으로 오인하지 않고, 각 화면을 공식 read-only MCP로 개별 수집했습니다. 열 화면은 각각 15~210개 node를 가지며 모든 child, styled text segment, 변수 3~25개와 text style 2~13개의 참조 완전성을 실제 JSON fixture와 DevupUI TSX snapshot으로 검증합니다. 대표 proofread 화면은 공식 read-only MCP 1회, 3개 PNG envelope 청크에서 144개 node, 변수 20개와 text style 11개를 수집했고 폴백은 없었습니다. instance children, concrete boolean property, mixed typography, nested `[1. 이름]`, token binding과 개별 footer stroke도 Rust snapshot/live contract로 검증했습니다. 같은 파일의 전체 theme export는 legacy 공식 read-only 호출 89개를 통해 collection 1개, variable 49개, style 37개, mode 2개를 수집해 42,794자 `devup.json`을 생성했으며 diagnostics는 0개였습니다. 현재 full-theme fast collector는 같은 collection/variable/style 전체를 단일 read-only `use_figma` 호출로 수집하고, envelope 검증 실패 시에만 이 legacy 경로를 0부터 다시 시작하도록 contract test로 고정했습니다.

## Delivery quality contracts

Tool use carries `developmentContract`; code exports also provide a bounded
`behaviorPlan` with motion, interaction, layout and data-binding candidates.
The binary embeds these rules in `devup://guide/usage` and installs the full
`devfive-frontend/references/delivery-quality.md` reference with the frontend
skill. Guidance therefore remains available without a project's custom rules.

Generated TSX contains executable code without Figma identity attributes or
export metadata comments. Provenance and unapplied instance overrides remain
structured sidecars. Public asset exports use semantic names and a persistent
registry, preserving caller-selected safe paths and existing user content.

Plans distinguish captured evidence from inferred behavior. A static export
does not prove working animation or live DB integration. Source validation and
browser audit support selected computed paint, keyboard/history navigation and
short-page footer checks. See the [22-item feedback coverage report](reports/chondrogen-feedback-coverage.md)
for implementation evidence and conservative limits.

The [14-item follow-up coverage report](reports/chondrogen-followup-14-coverage.md)
records executable motion controllers, measured motion and isolated data tests,
source-bound completion, safe regeneration, asset migration, behavior paging and
production App Router integration. The existing Linux CI verification entry now
installs Chromium and runs the full browser suite through `ci-browser.mjs`.
Rust binaries are built once before browser assertion timers start; the emitted
consumer runner carries only its runtime dependencies.

## Snapshot 의미와 현재 한계

Figma Remote MCP에서는 `JSON_REST_V1` export가 허용되지 않으므로 host object를 그대로 REST JSON으로 만들 수 없습니다. 대신 checked-in property manifest와 runtime prototype/enumerable 탐색을 함께 사용해 모든 발견한 data field의 key와 읽기 결과를 보존합니다. 함수, 순환 node object는 제외하거나 id로 바꾸고, binary asset은 bytes 대신 metadata로 나타내며, 타 plugin private data와 오류를 내는 getter는 읽을 수 없습니다. 단일 값이 byte budget을 넘으면 key를 없애지 않고 `{ "$truncated": ..., "byteLength": ... }`와 `DEVUP_FIELD_VALUE_TRUNCATED`를 남기며, `characters`, styled segment, resource binding처럼 UI 변환에 필요한 값은 우선 보존합니다.

현재 private MVP의 남은 한계는 다음과 같습니다.

- 공식 `get_metadata`의 file-level page 목록은 실제 page 전체보다 적게 반환될 수 있습니다. 이름 검색은 Plugin API page catalog와 per-page projection으로 우회하며 실제 13개 page 파일에서 검증했습니다.
- 매우 큰 computed field(예: vector `fillGeometry`)는 현재 값 전체 대신 명시적인 byte-length marker로 보존됩니다. 모든 대용량 field 값을 lossless하게 export하는 기능은 후속 wire-format 개선 대상입니다.
- exact-node fast envelope가 8 MiB 안전 상한을 넘거나 공식 MCP가 image transport를 바꾸면 자동 legacy fallback이 여러 cursor call을 사용하므로 subtree 크기에 따라 시간이 늘어날 수 있습니다.
- direct OAuth registration은 Figma MCP Catalog 승인이 없는 `client_name`으로는 거절됩니다. 승인된 이름(기본값 `Codex`)으로만 등록이 성립하며, 그 등록은 Figma에게 해당 제품으로 기록됩니다.
- 사용되지 않은 외부 Figma library 변수 전체는 Remote MCP가 제공하지 않을 수 있습니다.
- node/page theme scope는 로컬 변수 API의 file-wide 결과를 기반으로 하며 세밀한 사용 범위 필터는 후속 보강 대상입니다.
- vector, mask, image, absolute layout과 일부 effect는 diagnostics를 포함한 제한적 fallback입니다.
- Figma Remote MCP의 `use_figma` tool contract가 바뀌면 live smoke test와 adapter 갱신이 필요합니다.



### 생성 코드의 배치 계약

absolute 자식이 있는 프레임은 생성 코드가 containing block을 만듭니다. `standalone`에서는 PAGE/SECTION 아래의 루트도 FIXED 축의 원본 크기를 보존합니다. 예를 들어 WQUW-120의 360×740 수직 프레임은 `VStack pos="relative" w="360px" h="740px"`가 되어 모달의 `left="50%"`, `w="100%"`가 이 루트를 기준으로 계산됩니다. absolute 자식이 없는 화면의 기존 유동 크기 정책은 유지됩니다.

`placementContracts`는 `includeDiagnostics` 없이도 반환하며 SECTION 응답에는 프레임별 목록도 있습니다. 각 계약의 `details.output`, `generatedRoot`, `sourceSize`, `containingBlock`, `parentCollected`, `parentIncludedInOutput`, `hostRequirements`를 함께 확인하세요. 캡처 밖 부모가 없으면 그 사실을 명시하며, 일반 루트는 앱의 normal flow에 삽입됩니다. Figma canvas의 x/y가 앱 안의 위치를 뜻하지 않습니다.

`embedded`에서도 absolute 자식의 기준 요소는 유지하지만 루트 크기는 호스트/내용에 의존합니다. 이 의존이나 absolute 루트의 외부 부모 의존은 `hostRequirements`와 `projectionIssues`에 근사로 기록합니다. 이를 충족하거나 containing parent를 `standalone`으로 export한 후 배치를 수용하세요. 이 계약은 CSS 생성 근거이며 브라우저 픽셀 비교나 반응형 동일성 보증이 아닙니다.

### R1 응답 일관성

`projectionIssues`는 `includeDiagnostics` 없이도 근사·손실의 노드, 필드, 사유와 원본/적용 근거를 반환합니다. 분류 근거 없는 `uncoveredLayout`은 `lossy`이며 `exact`나 최종 산출물로 표시하지 않습니다. 숨김 자산 참조를 제거하고, 제외 자산이 여전히 필요한 출력은 실패 사유와 함께 보류합니다.

`quality.assets`는 자산 바이트 수집 품질이며 manifest 생성 성공을 뜻하지 않습니다. `assetSummary.description`과 `excludedCount`가 미수집·부분 수집·숨김 제외를 설명합니다. 바이트 수집을 요청하지 않았다면 `not-collected` 요약과 `quality.assets: not-requested`가 함께 올 수 있습니다.

배치 응답의 `recommendedBatchSize`는 최대 3, `maxFrameCount`는 6, `maxFrameOutputUnits`는 12입니다.


### R8 provenance, scrolling and acquisition

`sourceMap.version=2`는 공개 오프셋을 제거한 계약입니다. `exact`는 원본 필드에 대응하는 생성 속성/태그/텍스트 매핑을 검증했다는 뜻입니다. 줄 위치, 브라우저 픽셀 일치, 반응형 동등성 또는 화면 전체 완성도를 보증하지 않습니다. `generatedProperty`는 `h="740px"`, `flex="1"`, `aspectRatio="320 / 48"`처럼 출력에 있는 속성을 담습니다. `characters`는 `children`, 암묵적 cross-axis stretch는 `implicit:align-self:stretch`로 표시합니다. grow는 실제 `flex` 속성과 `accounted-for-implicit-flex-grow`를 함께 읽습니다. 기존 sizing 검증과 진단은 유지됩니다. 내부 renderer/validator의 위치 정보는 공개 sourceMap에 직렬화하지 않습니다.

`overflowDirection`은 캡처 manifest에 포함됩니다. `NONE`은 명시적 비스크롤, JSON `null`은 수집 시 원본 속성이 없음, 키 부재는 이전 수집기의 미수집, `fieldErrors.overflowDirection`은 읽기 실패입니다. 세로/가로/양방향 스크롤은 각각 `overflowY="auto"`/`overflowX="auto"`/`overflow="auto"`로 생성합니다. `clipsContent=true`는 스크롤을 취소하지 않으며, 한 축 스크롤에서는 다른 축을 clip합니다. ABSOLUTE FIXED 높이는 파생 padding이 있어도 명시적 높이로 보존합니다. FILL/HUG를 px로 고정하지 않습니다.

일반 화면 export도 수집이 길어지면 약 1초의 초기 대기 후 `exportJob`을 반환합니다(`assetJob`은 `exportJob`을 가리키는 호환 참조이며 본문을 반복하지 않습니다). `jobId`로 상태를 조회하고(자산 행은 assetId·status·byteLength·sha256·fileState 위주로 간결하게 반환되며, 전체 행은 조회에 `responseFields:["exportJob.assets"]`를 붙여 선택합니다) paused 상태는 `jobAction:"resume"`으로 재개합니다. `calls`의 frame/root ID·pagination·elapsedMs와 projection 시간을 확인할 수 있습니다. 예산은 frame-output unit당 5–20초의 계획용 추정이며 보장이 아닙니다. 요청 한도 6 frames/12 units와 별개로 upstream 지연은 job으로 처리합니다. 지연 프레임을 분리하려면 한 프레임씩 호출하십시오. 작업은 서버 프로세스 안에서 30분, 완료 응답은 5분 보존되며 재시작을 넘겨 보존되지 않습니다.

artifact의 `artifactState`는 `expired`(확인된 TTL 만료), `evicted`(확인된 캐시 제거), `issued-by-another-process`(다른 devup-mcp 프로세스가 발급한 id — 재시작 전의 서버나 다른 세션의 서버), `unknown`(현재 서버에서 원인 판단 불가)을 구분합니다. artifactId의 앞 6바이트가 발급한 프로세스의 표식이라 디스크에 아무것도 쓰지 않고 구분하며, id는 그대로 43자입니다. 최근 제거 64개 이내의 복구 metadata가 있으면 canonical URL과 선택을 `nextAction.arguments`로 제공합니다. URL 원문의 파일 제목은 저장하지 않아도 같은 대상을 가리키는 canonical URL을 구성합니다. metadata가 없으면 `recoveryState:"unrecoverable"`로 명시하며, 서버 재시작이라고 단정하지 않습니다.

오류의 `details.recovery`는 `mode`(`recollect` | `reproject` | `reread-manifest` | `fix-uri`), `cause`, `reprojectable`, `requiresOriginalUrl`을 줍니다. resource 읽기 실패는 계속 `resource not found`이지만 data에 같은 `recovery`가 실립니다 — artifact가 살아 있는데 output이 없으면 `reproject`, 청크 번호가 범위 밖이면 `chunkCount`·`manifestUri`와 함께 `reread-manifest`입니다. artifact의 capability가 요청한 output을 덮지 못해 거절할 때는 `recovery.missing`이 빠진 것(`referencePng`, `asset-captures` 등)을, `nextAction`이 `artifactId` 대신 원래 url로 다시 부르는 인자를 담습니다. 성공 응답의 `cache.reuse`는 이 artifactId로 Figma 호출 없이 더 투영할 수 있는 output(`withArtifactId`)과 원래 url이 필요한 것(`needsUrl`)을 미리 나열합니다.


### 큰 응답·큰 노드를 다루는 법 (클라이언트 가이드)

- **`responseLimit`/`responseOffset`은 이미 수집된 결과를 자르는 반환 한도**입니다(`compact.rs`가 수집된 노드 목록에 `skip/take`). Figma를 얼마나 읽는지는 바꾸지 않으므로 수집 비용의 상한이 아닙니다. 매우 큰 노드(`outputs:["outline"]`이 오래 걸리는 경우)는 값을 조절하지 말고 `devup_figma_explore`로 내부 프레임을 찾아 그 프레임만 export하거나, 치수만 필요하면 `devup_figma_measure`를 쓰세요. 오래 걸리는 작업은 `jobAction:"cancel"`로 취소할 수 있습니다.
- **짧은 상태 조회:** 폴링에 `responseFields`를 붙이면 필요한 부분만 받습니다. 예: `{"jobId":"<id>","responseFields":["exportJob.state","exportJob.elapsedMs","exportJob.completedCalls","exportJob.nextAction"]}`. 필드 이름은 실제 응답의 키를 따르므로 먼저 한 번 전체 응답으로 확인하세요. `devup_figma_auth`의 `status`는 최상위 `summary` 한 줄이 지금 쓰는 경로(브리지/metered direct)와 비용을 먼저 말합니다.
- **resource 소비:** `delivery:"resource"`(또는 자동 전환)의 결과는 `devup://artifact/{artifactId}/outputs/{outputId}/manifest`를 먼저 읽고, manifest의 `chunkUris`를 순서대로 읽어 이어 붙입니다. 청크 번호가 범위 밖이면 오류의 `recovery`가 manifest를 다시 읽으라고 안내합니다.
- **문자열/객체 반환 차이:** 도구 결과는 `content`의 JSON 텍스트와 `structuredContent`로 같은 내용이 함께 올 수 있고, `read_mcp_resource`의 반환형은 호스트 어댑터마다 `contents[0].text`(문자열)이거나 이미 파싱된 객체일 수 있습니다. `typeof raw === "string" ? JSON.parse(raw) : raw`처럼 정규화해서 읽으세요. 이 차이는 서버가 아니라 호스트 어댑터 몫일 수 있으며, 서버 버그로 확정된 사례는 없습니다.
- **연결 상태 읽기:** `activePath:"direct"`이면서 `paths.bridge.available:false`는 서버 접속 실패가 아니라 "플러그인이 연결되지 않아 metered direct로 읽는 중"이라는 뜻입니다. `summary`와 `paths.bridge.reason`을 보세요.

### R9 sourceMap 필드와 resolution

TSX 항목의 기본 필드는 `nodeId`, `property`, `generatedProperty`, `resolution`입니다. 선택적 `variableId`는 원본 변수 토큰 참조, `styleId`는 typography/style 토큰 참조, `assetId`는 이미지·벡터 자산 참조를 식별할 때 붙습니다. 한 항목에 여러 식별자가 함께 있을 수 있으며 해당 참조가 없으면 생략합니다. `elementIndex`는 그 항목이 매핑한 JSX 여는 태그의 문서 순서 번호(0부터)이고, `devup_ui_validate`가 위반에 붙이는 번호와 같습니다 — 오프셋 없이 둘을 잇는 키입니다. devup.json 매핑은 `jsonPointer`로 테마 위치를 가리키며 TSX 기본 필드가 모두 있는 것은 아닙니다.

| resolution | 의미와 검증 범위 |
| --- | --- |
| `exact` | 원본 필드와 생성 태그·텍스트의 의미 매핑. 화면 전체의 픽셀/반응형 동등성 보증은 아님. |
| `raw-fallback` | 토큰 또는 전용 매핑 라벨이 없는 일반 원본 값·생성 정책 매핑 경로. raw 값의 무변환 복사나 낮은 신뢰도를 뜻하지 않으며, 별도 ABSOLUTE component가 `verified`여도 이 라벨은 유지됩니다. |
| `verified-explicit-dimension` | 읽기 오류 없는 원본 width/height 수치와 생성 w/h/boxSize의 px 값이 정확히 같음을 확인. 반응형 배치까지 검증한 것은 아님. |
| `accounted-for-content-sizing` | textAutoResize에 따른 고정 크기 생략의 의미 매핑. 폰트 메트릭과 브라우저 픽셀은 미측정. |
| `verified-layout-sizing` | 원본 FIXED/FILL/layoutGrow 의도와 생성 h/boxSize/flex 관계를 sizing 검증기로 확인. |
| `accounted-for-implicit-flex-stretch` | 실제 생성 부모의 cross-axis stretch와 크기 기준으로 생략된 크기를 설명. |
| `accounted-for-implicit-flex-grow` | 실제 생성 부모의 main-axis flex-grow와 남은 공간으로 크기를 설명. |
| `restored-hug-after-mask-child-folding` | 접힌 mask 자식의 원본 크기와 독립적인 크기 기준으로 HUG/aspectRatio 복원. `-from-absoluteBoundingBox` 접미사는 bounding box에서 크기를 얻은 경우. |
| `variable-token` / `style-token` | 원본 변수/스타일 ID와 생성 토큰 참조의 매핑. |
| `asset` | 원본 자산 ID와 생성 자산 속성의 매핑. 바이너리 수집 성공 여부는 assetSummary에서 별도 확인. |
| `variant-selector` | 원본 variant 선택을 생성 selector 속성과 연결. |
| `unverified-property-mapping` | 원본에 대응하는 생성 속성을 확인하지 못함. 추가 검증 필요. |
| `variable` / `alias` / `style` | devup.json의 직접 변수 값 / 해석된 변수 alias / 스타일에서 나온 테마 값과 JSON pointer. |

`node`는 내부 노드 범위용이며 공개 v2 property entries에는 포함되지 않습니다.

R16의 `sourceMap.resolutionSemantics`는 이 라벨 사전과 `axis="mapping-method"`를 응답에 포함합니다. Section frame은 `dictionary="/resolutionSemantics"`로 상위 응답의 공통 사전을 참조하며, 이 사전은 resource delivery에도 남습니다. `diagnostics.details.components.*.state`는 별도의 제한된 검증 축입니다. 같은 screen/output 안에서 nodeId와 원본 property(width/height/x/y → width/height/horizontal/vertical)로 연결합니다. 예를 들어 `w="100%"`의 매핑은 `raw-fallback`이지만, 확정된 동일 FIXED 부모 폭에서 해석한 값이 원본 폭과 같으면 ABSOLUTE width는 `verified`일 수 있습니다. 이 두 라벨 모두 화면 전체의 픽셀·반응형 등가성 측정은 아닙니다.

R16은 실패한 치수 증명의 `blockedBy`를 추가합니다. 부모 폭 불명(`parent-width-unknown`), 부모 폭 불일치(`parent-width-unequal`), 읽기 오류(`read-error`), 비FIXED sizing(`non-fixed-sizing`), dimension 충돌(`conflicting-dimension-props`)을 구분합니다. 성공 시 null이며 widthPreservation에도 같은 값이 들어갑니다. 첫 차단 이유만 보고하므로 나머지 조건의 통과나 다른 실패 분기의 실행을 뜻하지 않습니다. 자산은 부모 percentage 증명 대신 실제 선택된 render-boundary 증명의 실패 이유를 보고합니다.

최종 응답과 각 frame의 `verdictScope`는 status/projection을 그대로 표시하고 `statusCauses`와 `projectionCauses`로 원인을 요약합니다. projection 원인은 nodeId/screenId/output/code/property와 미해결 component를 가리키므로, width/height가 verified여도 horizontal/vertical이 approximated인 화면의 전체 판정을 바로 설명합니다. `diagnosticIndex`는 같은 객체의 projectionIssues 인덱스입니다. includeDiagnostics=false 및 resource delivery에도 요약이 유지됩니다.

ABSOLUTE 진단의 `components`는 height/width/horizontal/vertical별 state·fidelityImpact·원본 값·생성 값·검증 이유를 제공합니다. `resolutionConditions`에는 남은 근사 항목의 해소 조건만 들어갑니다. CENTER는 원본 중심 오프셋, left/top 50%, translate 및 실제 생성 부모 좌표 기준까지 확인해야 검증됩니다. MIN은 원본 오프셋과 생성 px를 비교합니다. MAX는 크기 검증을 전제로 parentSize-offset-size와 right/bottom 여백을 비교합니다. 제약 필드 전체가 없는 이전 캡처는 `constraintDeclared=false`로 표시하며 생성된 로컬 오프셋만 비교하고 반응형 제약을 추정하지 않습니다. 증명되지 않은 MAX/STRETCH/SCALE, 누락 geometry 또는 필드 오류는 근사로 남습니다. 명시적 FIXED 높이 보존은 percentage 너비의 동등성을 증명하지 않습니다.

R14는 ABSOLUTE 자식의 FIXED 폭과 생성된 직계 containing block의 확정 px 폭이 같은 경우 `w="100%"`의 대응을 검증합니다. 특정 폭에 한정하지 않으며, 생성 코드는 바꾸지 않습니다. 현재 증명 범위는 읽기 오류가 없는 동일 크기의 FIXED 부모, 명시적 positioning, 부모 padding/border 및 크기 override가 없는 경우입니다. 부모 폭이 유동적이거나 값이 다르면 근사로 남습니다. `appliedValue.widthPreservation`에 `components.width`와 같은 근거, 부모 생성 폭, `resolvedPixels`, `sourceFields`, 계산식이 들어갑니다. `componentSummary.verified/unresolved`는 네 항목 중 검증된 것과 남은 것을 나눕니다.

ABSOLUTE 자산의 `components`는 `boundary`(선택한 export 경계·원본 bounding box와의 차이·sourceFields·계산식), `rounding`(입력·생성값·오차), `constraintInterpretation`(직접 제약·첫 자식 상속·기본값)을 분리합니다. 반올림은 `round(value*100)/100`와 생성값의 일치 및 최대 `0.005px` 오차를 확인하며 부동소수점 비교 여유는 `1e-12px`입니다. 경계 차이를 반올림 오차로 흡수하지 않습니다. 자산 치수의 verified는 수집된 render bounds 투영의 검증이며 원본 layout box와의 동일성이나 SVG/CSS 합성 측정은 아닙니다. GROUP의 null/누락 제약을 첫 자식에서 가져오거나 MIN으로 기본 처리한 경우 그 정책을 `assumed`로 표시합니다. 위치 계산과 반올림이 맞아도 GROUP의 배치 의도와 같다는 증명이 없으면 해당 위치 축은 `approximated`로 유지합니다.

비렌더 진단은 오류 없이 읽은 `visible=false` 또는 명시적 `absoluteRenderBounds=null`을 `accounted-for-non-rendering` / `fidelityImpact=none`으로 기록합니다. `verification`의 field·fieldPresent·value·readError가 근거입니다. 필드 부재나 읽기 실패는 `unverified-non-rendering` / `approximated`로 유지하며 재수집 조건을 안내합니다.

HUG 검증은 원본과 일치하는 생성 auto-layout에서 크기 override 없이 intrinsic sizing 의도를 표현했는지 확인합니다. FIXED percentage 크기는 일치하는 auto-layout과 명시적으로 같은 크기인 FIXED 부모, 테두리·padding·min/max override 부재가 확인된 제한된 경우만 검증합니다. CENTER 검증은 원본의 중심 오프셋 0과 생성 CSS의 중심 관계를 뜻합니다. 부모가 커질 때 원래 x를 고정한다는 뜻이 아니며, 부모의 명시적 px 값이 바뀌면 부모 자신의 dimension coverage 재검증이 실패합니다. 검증된 명시적 크기 매핑은 canvas/derived-padding의 일반 생략 규칙으로 재검증 의무를 면제하지 않습니다.

`projectionEvidence`는 확인된 비렌더와 검증 완료 ABSOLUTE 항목의 근거를 담으며, `includeDiagnostics=false`여도 최상위 및 프레임 응답에 제공합니다. 미해결 근사는 `projectionIssues`에 남으므로 두 배열을 구분해 읽습니다.

### R13 생성 속성 provenance와 출력 전달

최종 TSX의 모든 JSX 속성(표현식·boolean·spread 포함)을 파서로 검사합니다. 기존 `sourceMap`에 없는 속성은 생성 단계의 원본 필드와 계산으로 대조하며, 확인된 항목은 `DEVUP_CODEGEN_PROPERTY_EVIDENCE`로 `projectionEvidence`에 남깁니다. `sourceFields`, `originalValue`, `calculation`, `stage`, `generatedProperty`, `elementIndex`, `assetId` 및 `details.output`을 함께 읽습니다. 자산 경계 보정은 render bounds와 bounding box의 차이, 효과는 원본 `effects`를 근거로 남깁니다. 이 근거는 생성 계산의 대응이며 SVG/CSS 효과의 브라우저 합성 실측이 아닙니다.

설명할 수 없는 속성은 `DEVUP_CODEGEN_PROPERTY_UNMAPPED`, `mappingComplete=false`로 항상 보고합니다. 값은 유지되므로 이 진단의 `fidelityImpact`는 `none`입니다. 다른 손실·근사가 없는 경우 `quality.projection=mapping-incomplete`가 되며 `exact`와 최종 완료 판정을 허용하지 않습니다. 기존 lossy·approximated 판정은 유지합니다. 반응형 병합은 각 폭의 slot에서 병합 모듈을 읽어(배열은 devup-ui가 읽는 대로, 그 폭에서 숨긴 요소는 빼고) 그 폭만 따로 변환한 tsx와 대조합니다. 같은 요소, 같은 값(그 폭의 계약이 검증한 값), 같은 글이고 그 폭에 남는 요소가 없을 때만 `mergedMappingVerified`가 true이고, 아니면 `mergeGaps`가 어느 폭의 어느 노드·속성인지 대며 같은 진단을 제공합니다. 컴포넌트 참조는 이름과 그 폭의 인스턴스가 고른 variant까지 대조하지만, 그리는 것은 이 모듈에 없는 컴포넌트 파일이고 인스턴스는 그 글·크기를 덮어쓸 수 있으므로, 참조를 보여 주는 모듈은 검증되지 않습니다(`component-body-unverified`). 코드를 읽는 대조이지 렌더링이 아닙니다. `strict`는 매핑 누락도 거절합니다. `tsx`와 `componentTsx`를 함께 요청한 경우 `sourceMap.byOutput`이 출력별 map을 구분하며 기존 단일 map 필드는 호환성을 위해 유지합니다.

`outputPaths`의 프레임 출력 키는 `frame:<nodeId>:<output>`입니다. 예: `{"frame:3997:46715:tsx":"C:/allowed/Screen.tsx","frame:3997:46715:sourceMap":"C:/allowed/Screen.map.json"}`. `outputPathResults.supportedKeys`는 이번 투영에서 실제 쓸 수 있는 키를 열거합니다. 프레임 응답에 일반 `tsx`/`sourceMap` 키를 쓰거나 미지원·미생성 출력 키를 쓰면 `outputPathResults.diagnostics`에 명시하며 조용히 무시하지 않습니다. 최상위 단일 출력은 기존 일반 키를 사용합니다. `outputPaths` 응답은 성공적으로 커밋한 파일만 나타냅니다. 자산 binary는 계속 `assetRequests[].outputPath`를 사용합니다.

명시적 `resource`와 자동 resource 전환 모두 `nextAction.tool/arguments`로 동일 artifact의 작은 본문 대조 예시를 제공합니다. 일반 화면은 단일 frame·단일 출력이며 파일을 다시 쓰지 않습니다. `sizeEstimate.outputBytes`는 기존 선택 출력의 UTF-8 바이트 수(PNG는 binary 바이트 수)이고 `minimumWireBytes`는 메타데이터를 제외한 JSON 중복 전송 하한입니다. 재투영 응답의 전체 크기는 실측하지 않았으므로 한도 미만의 경우에도 `inlineFit=unknown`입니다. 확실히 한도를 넘는 경우 resource를 안내하며, inline 크기 초과 시 기존 R12 교정 인자를 유지합니다. 자산 요청·출력 경로가 코드 URL을 결정하는 경우에는 원래 결합된 resource 인자를 유지하여 잘못된 본문 대조를 방지합니다.


## Project intake comes first

`/devup` is the entry point for new projects, existing features, bug fixes,
Figma page implementation and refactors. Figma screen planning is a branch
of the confirmed project plan; complete this section before the screen workflow below.

Read sources before asking: `devup_project_context` for every supported scope,
Atlassian MCP `getJiraIssue` / `searchJiraIssuesUsingJql` for issues, epic children
and dependencies, referenced Confluence/spec documents, and Figma exploration
(screen names, field labels, forms, tables and detail screens). Pass each read as
`evidence: [{source, facts}]` to `devup_project_plan`. Facts use `goal`, `parts`,
`figma` (links), `screens` ([{name, fields}]), and `<featureId>.screens`, `.states`,
`.permissions`, `.forms`, `.notifications`. Backend decisions use `erd`, `tenancy`,
`auth`, `lifecycle`, `indexes`, `storage`; delivery uses `jiraPolicy`, `branchPolicy`,
`prPolicy`. A sourced fact is a default with its provenance, not another question.
Sources are read by the runtime's connectors, never by treating a URL as its contents.

1. `devup_project_plan intake` with projectRoot: always ask the four initial
   questions with the runtime question tool (recommended option first): work type
   (refactor may be a custom answer), optional Figma/Jira/spec sources, one-sentence
   goal, and parts. Existing `apis/` recommends front + admin + API;
   `apps/admin` recommends front + admin. Retain planId on every later call.
2. Read newly named sources. `draft` with all initial answers, source-labelled
   evidence and `features: [{id,scope,screens,acceptance}]` or
   `issues: [{key,scope,dependencies,acceptance}]` (epic children are issues too).
   Each unresolved feature gets concrete screen/role, state, permission,
   validation, notification/integration rounds. Put all remaining unknowns into
   extraQuestions. No implementation starts while a question remains unanswered.
3. API in scope: inspect existing `vespertide.json` and `apis/*/models/*.json`.
   Draft complete `entities` as vespertide model objects and `relations` with
   from/to, cardinality oneToMany|manyToMany, column/joinTable and onDelete.
   Signup/post Figma evidence seeds user/post entities and a user FK, but the
   agent must expand every actual domain from the source evidence. Review the
   ERD round, ownership/tenancy, auth with integer roles (0,10,50,100), status
   enums, soft delete, audit timestamps, nullable fields, unique/composite keys,
   filter/sort indexes, file/image storage and cascade/restrict/set_null actions.
   Read https://github.com/dev-five-git/vespertide/blob/main/SKILL.md and schemas/.
   Use snake_case, `$schema` on every model, inline PK/FK/unique/index constraints,
   and table constraints only for CHECK. A manyToMany relation generates its join
   table. modelsDir is relative to projectRoot; set it explicitly for multiple APIs.
   Re-draft structured entities for requested corrections before confirming.
4. When Figma is present, run the existing screen-plan draft/rounds/confirm
   workflow (routes, groups, exclusions, site facts) before project confirm.
5. Ask all delivery questions now: Jira none/comment/transition, branch, PR.
   `devup_project_plan confirm` requires every applicable answer and writes source
   models plus confirmed state in one transaction. Then in modelsWorkingDirectory
   run the returned commands, in order: `vespertide diff`, `vespertide sql`,
   `vespertide revision -m "confirmed project plan"`, `vespertide export --orm seaorm`.
   The tool returns commands; the runtime executes and checks them. Never hand-write
   migrations/ or src/models/. Build vespera CRUD and feature routes, openapi.json,
   and the devup-api client; `devup_stack_diff` must show zero drift before done.
6. Latest-first updates, vinext, exact layout, all interaction/site defaults,
   runtime/visual audits and the existing never-wait rules below still apply.
   After confirm, use project-plan defer with id/reason/recommended/destructive;
   continue independent work. At the end assume with no decisions resolves all
   pending recommendations; destructive decisions remain unbuilt. Status includes
   ERD Mermaid, decisions and the unit table; retain unresolved evidence in reports.

## Supervisor execution

`devup_project_plan split` splits work, not files. Jira input produces one unit
per issue/sub-task with its explicit dependencies (reject cycles/unknown IDs).
Without Jira, it produces shared layout/theme first, then each feature's
models -> API -> client -> front chain; front-only features depend on shared.
Review cross-feature dependencies before dispatch; the supervisor sequences
shared database work to avoid concurrent schema edits. Each unit has acceptance
criteria and build/lint/typecheck/tests/validate/runtime/visual/stack-diff checks.
`.devup/units/<id>.md` contains scope, decisions, ERD and screen context, and checklist.

Default `unitQuestions: "supervisor"` means workers never ask the user: questions
were settled across all units during intake, and supervisor ownership avoids
repeated questions and keeps decisions consistent. `unitQuestions: "worker"`
is an explicit alternative, still subject to the confirmed never-wait policy.
Load `orca-cli` and `orchestration` skills to create one worktree per unit,
dispatch the DAG in parallel where independent, collect worker_done, and rerun
each unit's checks yourself before merging. New decisions use orchestration
ask/reply to the supervisor: answer from recorded decisions, or defer with a
recommended option while the worker continues other work. Send failed checks
back to the same worker session. Update unit states with status unitUpdates
(pending -> running -> verifying -> merged, or unresolved); merged needs recorded
supervisor verification. Without Orca, execute the same units sequentially in one
session. Only under the recorded Jira/PR policy, comment results and PR link and
transition issues. Final report includes the unit table, DAG, ERD and unresolved
items; never claim completion from split or command generation alone.



Source organization: Rust source under `crates/` is limited to 1000 lines per
file, including tests. The existing size-contract test checks this alongside
all embedded JSON text assets. Source sections use `include!` inside the
original module namespace to retain narrow privacy and existing test names.
Long tool text is in `crates/devup-mcp/src/server/text/`; other crates use
`src/text/`. `include_str!` keeps these assets inside the binary.

App selection keyword overrides in `.devup/screen-plan.config.json`:
```json
{"appSelectionKeywords":{"publicApps":["storefront"],"admin":["controlroom"],"publicScreens":["catalogue"],"adminRoutes":["control"]}}
```
Each supplied category replaces its defaults; omitted categories retain the
vendored defaults. An empty category explicitly disables its keyword matches.

Connected URLs: run `links-resolve` at every width. Each same-origin anchor contributes source URL, accessible label, href, resolved pathname and width to `linkTable` (also Markdown in `finalReport`). GET each distinct target once, including concrete dynamic hrefs, and reject HTTP failures, error pages and `unplanned-target` URLs absent from the confirmed plan and existing routes. Any failing link row blocks done.

Header navigation wider than a narrow viewport emits a `navigation-fit` risk and a validation warning. Exploration carries measured navigation widths into the screen plan; without a mobile-menu frame, draft proposes a drawer behind a menu button below the navigation content-fit breakpoint.
