# Security policy

## Supported versions

The latest stable release receives security fixes. Use the [Releases page](https://github.com/Siddhubn/Vijaya/releases/latest) for the current version.

## Report a vulnerability

Use [GitHub private vulnerability reporting](https://github.com/Siddhubn/Vijaya/security/advisories/new) when available. Include the affected version, platform, impact and a minimal reproduction. Avoid posting secrets, private documents or exploit details in public issues.

If private reporting is unavailable, open a public issue requesting a private contact without including sensitive details.

## Security boundaries

- Inference and embeddings run locally. Catalog and update network access is opt-in.
- The API binds to loopback and uses a generated bearer token.
- Portable data and backups are not encrypted by Vijaya. Protect the drive with appropriate OS controls.
- Model files and project context may contain sensitive data. Use trusted sources and verify checksums.
- Release archives carry GitHub signed provenance. Windows executables do not have Authenticode signatures.
