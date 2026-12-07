---
title: CI/CD Workflow Specification - Continuous Integration (CI)
version: 1.0
date_created: 2026-12-08
last_updated: 2026-12-08
owner: MonoAud Maintainers
tags: [process, cicd, github-actions, automation, rust, wasm, chrome-extension]
---

## Workflow Overview

**Purpose**: Validate code formatting, static analysis, and unit tests across native and WebAssembly targets, and produce a distributable Chrome extension package artifact on every integration event.
**Trigger Events**: Push to the primary branch, pull request creation or update, and manual workflow dispatch.
**Target Environments**: Ephemeral Linux CI runners with Rust and WebAssembly compilation capabilities.

## Execution Flow Diagram

```mermaid
graph TD
    A[Push / Pull Request / Manual Dispatch] --> B[check: Quality & Test Verification]
    B -->|Pass| C[build: Extension Package Assembly]
    B -->|Fail| F[Workflow Failed]
    C -->|Pass| D[Upload Extension Artifact]
    C -->|Fail| F
    D --> E[CI Complete]

    style A fill:#e1f5fe
    style B fill:#f3e5f5
    style C fill:#f3e5f5
    style D fill:#f3e5f5
    style E fill:#e8f5e8
    style F fill:#ffebee
```

## Jobs & Dependencies

| Job Name | Purpose | Dependencies | Execution Context |
|----------|---------|--------------|-------------------|
| check | Enforce formatting, lint rules (native and WebAssembly), and workspace unit tests | None | Ephemeral Linux runner |
| build | Compile WebAssembly binaries, package the Chrome extension archive, and upload build artifact | check | Ephemeral Linux runner |

## Requirements Matrix

### Functional Requirements
| ID | Requirement | Priority | Acceptance Criteria |
|----|-------------|----------|-------------------|
| REQ-001 | Verify workspace formatting compliance | High | Workflow fails if any workspace source file violates project formatting rules |
| REQ-002 | Enforce zero-warning static analysis on native and WebAssembly targets | High | Both native workspace and WebAssembly crates pass linter checks with warnings treated as errors |
| REQ-003 | Execute all workspace unit tests | High | All non-ignored unit tests across workspace crates pass before packaging starts |
| REQ-004 | Build and package distributable Chrome extension archive | High | Packaging produces a versioned archive containing extension assets and compiled WebAssembly modules |
| REQ-005 | Publish build archive as a workflow artifact | Medium | Artifact upload succeeds and fails immediately if the expected archive is absent |

### Security Requirements
| ID | Requirement | Implementation Constraint |
|----|-------------|---------------------------|
| SEC-001 | Least-privilege token permissions | Workflow grants read-only repository contents permission; no write scopes or secrets are exposed |
| SEC-002 | Deterministic build tooling | Bindings generator version is resolved strictly from lockfile metadata and installed with locked dependencies |
| SEC-003 | Clean workspace execution | Builds run on fresh ephemeral runners with no persistent host state |

### Performance Requirements
| ID | Metric | Target | Measurement Method |
|----|--------|--------|-------------------|
| PERF-001 | Dependency & toolchain caching | Reuse compiled dependencies and bindings generator binary across runs | Cache hit rate on dependency and bindings tool caches |
| PERF-002 | Redundant run cancellation | Cancel superseded non-main branch/PR runs automatically | Concurrency group cancellation events on rapid commits |
| PERF-003 | Job execution duration | Quality check < 15 min; extension build < 20 min | Enforced job timeout thresholds |

## Input/Output Contracts

### Inputs

```yaml
# Environment Variables
CARGO_TERM_COLOR: string  # Purpose: Preserve colored diagnostic output in CI logs

# Repository Triggers
branches: [main]          # Push trigger scope
pull_request: all         # Pull request trigger scope
workflow_dispatch: manual # On-demand trigger
```

### Outputs

```yaml
# Job Outputs
wasm_bindgen_version: string    # Description: Resolved bindings CLI version derived from lockfile
monoaud-extension: file         # Description: Packaged Chrome MV3 extension archive uploaded as workflow artifact
```

### Secrets & Variables

| Type | Name | Purpose | Scope |
|------|------|---------|-------|
| Token | Built-in repository token | Read repository source and upload workflow artifacts | Workflow (automatic, read-only) |

## Execution Constraints

### Runtime Constraints

- **Timeout**: 15 minutes maximum for quality verification; 20 minutes maximum for extension packaging
- **Concurrency**: Single active run per workflow and Git ref; in-progress runs are cancelled automatically except on the primary branch
- **Resource Limits**: Standard hosted Linux runner CPU, memory, and disk quotas

### Environmental Constraints

- **Runner Requirements**: Linux environment with standard shell utilities, Rust toolchain, and WebAssembly compilation target
- **Network Access**: Outbound access required for toolchain installation, crate registry resolution, and cache retrieval
- **Permissions**: Read-only access to repository contents

## Error Handling Strategy

| Error Type | Response | Recovery Action |
|------------|----------|-----------------|
| Formatting or Lint Failure | Halt `check` job immediately; skip `build` job | Run formatter or resolve compiler/linter warnings locally and push updated commit |
| Unit Test Failure | Halt `check` job; report failing test details in job log | Fix failing logic or test assertions and re-run trigger |
| Tooling Version Resolution Failure | Abort `build` job before cache or install step | Verify workspace lockfile integrity and bindings dependency presence |
| Missing Build Archive | Fail artifact upload step explicitly | Inspect packaging logs and manifest version parsing |

## Quality Gates

### Gate Definitions

| Gate | Criteria | Bypass Conditions |
|------|----------|-------------------|
| Code Formatting | Workspace matches canonical formatter rules | None |
| Native & WebAssembly Linting | Zero compiler or linter warnings across all targets | None |
| Automated Testing | 100% pass rate on workspace test suite | None |
| Artifact Verification | Output archive exists and matches expected packaging pattern | None |

## Monitoring & Observability

### Key Metrics

- **Success Rate**: 100% pass requirement before merging pull requests into the primary branch
- **Execution Time**: Tracked per job against 15-minute (`check`) and 20-minute (`build`) bounds
- **Artifact Retention**: Generated extension artifacts retained for 14 days for manual inspection

### Alerting

| Condition | Severity | Notification Target |
|-----------|----------|-------------------|
| Primary branch CI failure | High | Repository maintainers via platform commit/check status |
| Pull request check failure | Medium | Pull request author and reviewers via PR status checks |

## Integration Points

### External Systems

| System | Integration Type | Data Exchange | SLA Requirements |
|--------|------------------|---------------|------------------|
| Crate & Toolchain Registries | Package fetch | Dependency source archives and toolchain components | Best-effort; mitigated by workflow caching |
| Artifact Storage Service | Binary upload | Packaged Chrome extension archive (14-day retention) | Synchronous upload confirmation required for job success |

### Dependent Workflows

| Workflow | Relationship | Trigger Mechanism |
|----------|--------------|-------------------|
| [Release Workflow](spec-process-cicd-release.md) | Downstream release pipeline enforcing matching quality gates plus release publishing | Git tag push (`v*`) |

## Compliance & Governance

### Audit Requirements

- **Execution Logs**: Retained according to repository platform log retention policy
- **Approval Gates**: Branch protection rules may require passing `check` and `build` statuses prior to merge
- **Change Control**: Workflow updates follow standard pull request review process

### Security Controls

- **Access Control**: Minimal read-only repository token scope across all jobs
- **Secret Management**: No custom secrets required or stored
- **Vulnerability Scanning**: Strict warning-as-error linting and locked tool installation

## Edge Cases & Exceptions

### Scenario Matrix

| Scenario | Expected Behavior | Validation Method |
|----------|-------------------|-------------------|
| Rapid successive commits to a PR branch | Older in-progress CI run is cancelled; latest commit runs to completion | Push two commits quickly on a PR and verify first run cancels |
| Rapid successive commits to primary branch | Both runs execute without cancelling in-progress primary branch validation | Verify `cancel-in-progress` evaluates false on `main` |
| Bindings generator cache miss | Tool is compiled and installed from locked manifest, then cached for future runs | Clear cache and observe build + cache save |
| Packaging produces no archive | Artifact upload step errors instead of succeeding silently | Validate `if-no-files-found` enforcement |

## Validation Criteria

### Workflow Validation

- **VLD-001**: Workflow YAML parses without syntax or schema errors
- **VLD-002**: `build` job executes strictly after `check` succeeds
- **VLD-003**: Primary branch runs are never auto-cancelled by concurrency rules

### Performance Benchmarks

- **PERF-001**: Warm-cache `check` execution completes within 5 minutes
- **PERF-002**: Warm-cache `build` execution (with cached bindings CLI) completes within 5 minutes

## Change Management

### Update Process

1. **Specification Update**: Modify this document first
2. **Review & Approval**: Maintainer review via pull request
3. **Implementation**: Apply corresponding updates to `.github/workflows/ci.yml`
4. **Testing**: Verify via `workflow_dispatch` or pull request check run
5. **Deployment**: Merge to primary branch

### Version History

| Version | Date | Changes | Author |
|---------|------|---------|--------|
| 1.0 | 2026-12-08 | Initial formal specification covering hardened CI workflow | MonoAud Maintainers |

## Related Specifications

- [CI/CD Workflow Specification - Release](spec-process-cicd-release.md)
