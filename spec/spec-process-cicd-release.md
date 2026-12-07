---
title: CI/CD Workflow Specification - Release
version: 1.0
date_created: 2026-12-08
last_updated: 2026-12-08
owner: MonoAud Maintainers
tags: [process, cicd, github-actions, automation, release, rust, wasm, chrome-extension]
---

## Workflow Overview

**Purpose**: Validate release tag consistency and full code quality gates, build a reproducible Chrome extension package with integrity checksums, and publish a GitHub Release automatically.
**Trigger Events**: Push of version tags matching the `v*` pattern.
**Target Environments**: Ephemeral Linux CI runners publishing public release assets to GitHub Releases.

## Execution Flow Diagram

```mermaid
graph TD
    A[Tag Push: v*] --> B[verify: Version Alignment & Quality Gates]
    B -->|Pass| C[release: Build, Checksum & Publish Release]
    B -->|Fail| F[Release Aborted]
    C -->|Pre-release Tag| D[Publish Pre-release with Checksum]
    C -->|Stable Tag| E[Publish Release with Checksum]
    C -->|Fail| F

    style A fill:#e1f5fe
    style B fill:#f3e5f5
    style C fill:#f3e5f5
    style D fill:#e8f5e8
    style E fill:#e8f5e8
    style F fill:#ffebee
```

## Jobs & Dependencies

| Job Name | Purpose | Dependencies | Execution Context |
|----------|---------|--------------|-------------------|
| verify | Confirm tag, manifest, and workspace versions match; run format, lint, and test gates | None | Ephemeral Linux runner (read-only) |
| release | Compile WebAssembly extension archive, compute SHA-256 checksum, and create GitHub Release | verify | Ephemeral Linux runner (contents write) |

## Requirements Matrix

### Functional Requirements
| ID | Requirement | Priority | Acceptance Criteria |
|----|-------------|----------|-------------------|
| REQ-001 | Enforce version consistency across Git tag, extension manifest, and workspace manifest | High | Workflow fails before building if base tag version differs from either manifest file |
| REQ-002 | Pass all formatting, native/WebAssembly lint, and unit test gates prior to release | High | Release job cannot execute unless verification job completes cleanly |
| REQ-003 | Produce packaged extension archive for the verified version | High | Output archive exists at the exact expected versioned filename |
| REQ-004 | Generate cryptographic integrity checksum for the release archive | High | SHA-256 checksum file is generated in the artifact directory alongside the archive |
| REQ-005 | Publish GitHub Release with release notes and pre-release classification | High | Release is created for the verified tag with archive, checksum, generated notes, and pre-release flag when tag contains a hyphen |

### Security Requirements
| ID | Requirement | Implementation Constraint |
|----|-------------|---------------------------|
| SEC-001 | Scoped write permissions | Workflow defaults to read-only permissions; write permission on repository contents is granted solely to the `release` job |
| SEC-002 | Tag integrity verification | Release publishing verifies that the target tag exists in the remote repository before creating release assets |
| SEC-003 | Artifact integrity verification | Release assets include a verifiable SHA-256 digest file for downstream verification |
| SEC-004 | Deterministic build tooling | Bindings generator version is resolved strictly from lockfile metadata and installed with locked dependencies |

### Performance Requirements
| ID | Metric | Target | Measurement Method |
|----|--------|--------|-------------------|
| PERF-001 | Dependency & bindings tool caching | Cache compiled crates and bindings CLI binary across releases | Cache hit status on subsequent tag builds |
| PERF-002 | Job execution duration | Verification < 15 min; release build & publish < 20 min | Enforced job timeout thresholds |

## Input/Output Contracts

### Inputs

```yaml
# Environment Variables
CARGO_TERM_COLOR: string  # Purpose: Preserve colored diagnostic output in release logs

# Repository Triggers
tags: ["v*"]              # Version tag push trigger (stable or pre-release)
```

### Outputs

```yaml
# Job Outputs
verify.version: string                # Description: Validated base version shared with release job
release_archive: file                 # Description: Packaged Chrome MV3 extension zip archive
release_checksum: file                # Description: SHA-256 checksum file for the release archive
github_release: release_object        # Description: Published GitHub Release or Pre-release entry
```

### Secrets & Variables

| Type | Name | Purpose | Scope |
|------|------|---------|-------|
| Token | Built-in repository token | Authenticate release creation API calls (`contents: write`) | Release job only |

## Execution Constraints

### Runtime Constraints

- **Timeout**: 15 minutes maximum for `verify`; 20 minutes maximum for `release`
- **Concurrency**: Triggered per distinct pushed release tag; no cross-tag cancellation applied
- **Resource Limits**: Standard hosted Linux runner CPU, memory, and disk quotas

### Environmental Constraints

- **Runner Requirements**: Linux environment with Rust toolchain, WebAssembly target, JSON parser, checksum utility, and GitHub CLI
- **Network Access**: Outbound access required for crates/toolchain retrieval and GitHub Releases API
- **Permissions**: Read-only at workflow root; `contents: write` scoped exclusively to `release` job

## Error Handling Strategy

| Error Type | Response | Recovery Action |
|------------|----------|-----------------|
| Version Mismatch | Fail `verify` job immediately with diagnostic mismatch message | Align versions in extension manifest and workspace manifest, re-tag, and push corrected tag |
| Quality Gate Failure | Halt `verify` job; prevent `release` job from running | Fix formatting, linter, or test issues before tagging a new release |
| Missing Archive or Checksum Failure | Fail `release` job before publishing any GitHub Release | Inspect packaging logs and confirm manifest version matches `verify.version` |
| Release Creation Failure | Fail `release` job with CLI error | Verify tag does not already own a release and check repository token permissions |

## Quality Gates

### Gate Definitions

| Gate | Criteria | Bypass Conditions |
|------|----------|-------------------|
| Version Alignment | Base tag version (stripped of `v` prefix and pre-release suffix) equals both manifest versions | None |
| Code Quality & Tests | Formatting, native/WebAssembly linting, and unit tests all pass | None |
| Package & Digest Integrity | Exact versioned archive exists and SHA-256 file is generated cleanly | None |

## Monitoring & Observability

### Key Metrics

- **Release Success Rate**: 100% atomic completion (no partial release published if build or checksum fails)
- **Execution Time**: Tracked against 15-minute (`verify`) and 20-minute (`release`) limits

### Alerting

| Condition | Severity | Notification Target |
|-----------|----------|-------------------|
| Release workflow failure | Critical | Repository maintainers via workflow failure notification |

## Integration Points

### External Systems

| System | Integration Type | Data Exchange | SLA Requirements |
|--------|------------------|---------------|------------------|
| GitHub Releases API | CLI publish | Release metadata, auto-generated release notes, zip archive, SHA-256 file | Atomic upload and release creation |
| Crate & Toolchain Registries | Package fetch | Dependencies and bindings CLI | Best-effort; mitigated by caching |

### Dependent Workflows

| Workflow | Relationship | Trigger Mechanism |
|----------|--------------|-------------------|
| [CI Workflow](spec-process-cicd-ci.md) | Upstream integration validation sharing identical quality gate criteria | Push to main, PRs, or manual dispatch |

## Compliance & Governance

### Audit Requirements

- **Execution Logs**: Immutable workflow logs linked to each release tag event
- **Approval Gates**: Tag push privilege restricted to repository maintainers with write/release access
- **Change Control**: Workflow updates follow standard pull request review process

### Security Controls

- **Access Control**: Principle of least privilege; write scope isolated to the release publishing job after verification passes
- **Secret Management**: Relies solely on ephemeral scoped GitHub Actions token
- **Supply Chain Integrity**: Locked dependency resolution, verified tags, and published SHA-256 checksums

## Edge Cases & Exceptions

### Scenario Matrix

| Scenario | Expected Behavior | Validation Method |
|----------|-------------------|-------------------|
| Pre-release tag (e.g., `v0.5.0-rc.1`) | Base version (`0.5.0`) validated against manifests; GitHub Release marked as pre-release | Inspect release flags on tag containing `-` |
| Tag does not match manifest version | `verify` fails with explicit version mismatch error; no release created | Push mismatched tag or test version comparison logic |
| Empty version tag (e.g., `v`) | `verify` rejects empty base version before build | Validate non-empty version guard |
| Existing release for same tag | Release creation step fails safely without overwriting published release | Attempt duplicate release creation on existing tag |

## Validation Criteria

### Workflow Validation

- **VLD-001**: Workflow YAML parses without syntax or schema errors
- **VLD-002**: Workflow-level permissions remain read-only; only `release` job requests `contents: write`
- **VLD-003**: `release` job depends strictly on `verify` and uses exact versioned asset paths

### Performance Benchmarks

- **PERF-001**: Full verified release pipeline completes within 15 minutes on warm cache

## Change Management

### Update Process

1. **Specification Update**: Modify this document first
2. **Review & Approval**: Maintainer review via pull request
3. **Implementation**: Apply corresponding updates to `.github/workflows/release.yml`
4. **Testing**: Validate via dry-run or pre-release tag (`vX.Y.Z-rc.N`)
5. **Deployment**: Merge to primary branch

### Version History

| Version | Date | Changes | Author |
|---------|------|---------|--------|
| 1.0 | 2026-12-08 | Initial formal specification covering hardened two-stage release workflow | MonoAud Maintainers |

## Related Specifications

- [CI/CD Workflow Specification - Continuous Integration (CI)](spec-process-cicd-ci.md)
