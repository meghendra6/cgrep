# 에이전트 워크플로

cgrep으로 AI 코딩 에이전트의 탐색 루프를 짧고 일관되게 유지할 수 있습니다.

## Canonical Agent / MCP fast path

```bash
cgrep map --depth 2
ID=$(cgrep agent locate "where token validation happens" --compact | jq -r '.results[0].id')
cgrep agent expand --id "$ID" -C 8 --compact
cgrep read src/auth.rs
cgrep d handle_auth
cgrep r handle_auth
```

작업이 넓거나 애매하면 `cgrep agent plan "..."`를 optional stage 0로 먼저 사용할 수 있습니다.

## 워크플로 원칙

- hot path를 작게 유지합니다: 비슷한 도구를 여러 개 늘어놓기보다 canonical loop 하나를 우선합니다.
- 범위는 넓히기 전에 먼저 줄입니다: `path` → `glob` → `changed` → `file_type`.
- 무작정 파일을 많이 읽기보다 구조화된 retrieval을 우선합니다: map 후 locate/expand, 그리고 꼭 필요한 read만 수행합니다.
- `agent plan`은 기본 시작점이 아니라 선택적 orchestration 단계로 취급합니다.
- 요청이 noisy/slow/empty/capped 하면 같은 넓은 요청을 반복하지 말고 먼저 re-scope 합니다.

## 1) 사용 중인 호스트에 설치

```bash
cgrep agent install codex
cgrep agent install claude-code
cgrep agent install cursor
cgrep agent install copilot
cgrep agent install opencode
```

## 2) 필수 작업과 선택 작업

- 필수: 설치 후 현재 에이전트 세션을 한 번 재시작
- 일반 사용에서 불필요: 수동 `cgrep index`, 상시 daemon 실행
- 선택: 변경이 매우 잦은 장시간 세션에서 `cgrep daemon start`

## 3) 선택: 저토큰 2단계 조회 (CLI)

```bash
# 1단계: map 또는 후보 찾기
cgrep map --depth 2
ID=$(cgrep agent locate "where token validation happens" --compact | jq -r '.results[0].id')

# 2단계: 선택 후보 확장
cgrep agent expand --id "$ID" -C 8 --compact
```

## 4) 선택: 결정적 조회 계획 (CLI)

```bash
cgrep --format json2 --compact agent plan "trace authentication middleware flow"
```

유용한 옵션:
- `--max-steps <n>`
- `--max-candidates <n>`
- `--budget tight|balanced|full|off`
- `--path`, `--changed`

## 권장 정책

- 기본 흐름: `map -> locate -> expand -> read -> definition/references/callers`
- `agent plan`은 작업이 넓거나 애매할 때만 선택적으로 사용
- `-p`, `--glob`, `--changed`로 범위를 먼저 줄이기
- 에이전트 파싱에는 `--format json2 --compact` 사용

## 제거

```bash
cgrep agent uninstall codex
cgrep agent uninstall claude-code
cgrep agent uninstall cursor
cgrep agent uninstall copilot
cgrep agent uninstall opencode
```

## 1분 검증

```bash
codex mcp list
cgrep --format json2 --compact s "DispatchKeySet" -p c10/core
```
