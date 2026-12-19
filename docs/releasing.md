# Releasing

Stable releases use SemVer tags such as `v1.0.0`. The tag must match the workspace version in `Cargo.toml`, the desktop Cargo package, Tauri configuration and npm package.

1. Update versions, `CHANGELOG.md` and the release notes under `docs/releases/`.
2. Run the tests and merge the version changes into `main`.
3. Create and push the annotated version tag on the intended main commit.
4. The [portable release workflow](../.github/workflows/release.yml) builds Windows and Linux ZIPs, signs their provenance with GitHub OIDC and verifies the attestations.
5. The workflow publishes a stable GitHub Release with the ZIPs. Verify the release page and download links.

Use `gh attestation verify FILE --repo Siddhubn/Vijaya` to verify provenance. GitHub provenance signs the archive identity. Windows Authenticode signing requires a separate certificate and is not configured.

For a dry run, dispatch the workflow from a branch. It builds and attests artifacts without creating a release.
